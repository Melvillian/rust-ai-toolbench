use crate::js_compat;

/// `f64` carries 15 significant decimal digits reliably; from 16 up, the
/// value is already as precise as requested.
const MAX_ROUNDABLE_DIGITS: u32 = 15;

/// Rounds `value` to `significant_digits` significant digits, taking the
/// magnitude of the input into account (`round_to(1234.5, 3) == 1230.0`,
/// `round_to(0.012345, 2) == 0.012`).
///
/// The result is the `f64` nearest the rounded decimal, so rounding it again
/// changes nothing. Ties round up (away from zero for negative values), as in
/// JavaScript. Zero significant digits behaves like one.
///
/// Returned unchanged: zero and non-finite values; any value when
/// `significant_digits` is 16 or more (`f64` holds no more decimal digits
/// reliably); and any value whose rounding would not be finite in `f64`
/// (for example `round_to(f64::MAX, 3)`). Negative values are rounded by
/// magnitude and keep their sign.
pub fn round_to(value: f64, significant_digits: u32) -> f64 {
    if value == 0.0 || !value.is_finite() {
        return value;
    }
    if value < 0.0 {
        return -round_to(-value, significant_digits);
    }
    let digits = significant_digits.max(1);
    if digits > MAX_ROUNDABLE_DIGITS {
        return value;
    }
    let magnitude_digits = value.log10().floor();
    let scale = 10_f64.powf(f64::from(digits - 1) - magnitude_digits);
    let scaled = value * scale;
    // JS-style half-up rounding where the arithmetic fits in f64; otherwise
    // let the decimal formatting below do the rounding.
    let candidate = if scale.is_finite() && scale > 0.0 && scaled.is_finite() {
        js_compat::round(scaled) / scale
    } else {
        value
    };
    // Snap to the f64 nearest the decimal with `digits` digits. `10^n` from
    // `powf` is inexact, so the division above can be one ulp off; snapping is
    // what makes a second application a no-op.
    let snapped = format!(
        "{candidate:.precision$e}",
        precision = (digits - 1) as usize
    )
    .parse::<f64>()
    .unwrap_or(value);
    if snapped.is_finite() { snapped } else { value }
}

#[cfg(test)]
mod tests {
    // Exact comparisons are intentional: rounding must hit these values exactly.
    #![allow(clippy::float_cmp)]

    use super::round_to;
    use hegel::TestCase;
    use hegel::generators as gs;

    #[hegel::test]
    #[hegel::explicit_test_case(value = 1.0_f64, digits = 310_u32)]
    fn prop_finite_input_gives_finite_output(tc: TestCase) {
        let value = tc.draw(gs::floats::<f64>().allow_nan(false).allow_infinity(false));
        let digits = tc.draw(gs::integers::<u32>());
        assert!(round_to(value, digits).is_finite());
    }

    #[hegel::test]
    fn prop_sign_symmetric(tc: TestCase) {
        let value = tc.draw(gs::floats::<f64>().allow_nan(false).allow_infinity(false));
        let digits = tc.draw(gs::integers::<u32>());
        assert_eq!(
            round_to(-value, digits).to_bits(),
            (-round_to(value, digits)).to_bits()
        );
    }

    #[hegel::test]
    #[hegel::explicit_test_case(value = 9.528804310112839e-269_f64, digits = 1_u32)]
    fn prop_rounding_is_idempotent(tc: TestCase) {
        let value = tc.draw(gs::floats::<f64>().allow_nan(false).allow_infinity(false));
        let digits = tc.draw(gs::integers::<u32>());
        let once = round_to(value, digits);
        assert_eq!(round_to(once, digits), once);
    }

    #[hegel::test]
    fn prop_within_half_unit_of_last_kept_digit(tc: TestCase) {
        let value = tc.draw(gs::floats::<f64>().allow_nan(false).allow_infinity(false));
        let digits = tc.draw(gs::integers::<u32>().min_value(1).max_value(15));
        tc.assume(value != 0.0);
        let unit = 10_f64.powf(value.abs().log10().floor() - f64::from(digits - 1));
        tc.assume(unit.is_finite() && unit > 0.0);
        let error = (round_to(value, digits) - value).abs();
        // Slack: `value * scale` is one floating-point multiplication, whose error
        // reaches half a unit of the 15th digit and shrinks tenfold per digit fewer.
        let slack = 0.5 * 10_f64.powi(i32::try_from(digits).unwrap() - 15);
        assert!(error <= unit * (0.5 + slack) * (1.0 + 1e-9));
    }

    #[hegel::test]
    fn prop_sixteen_or_more_digits_returns_input(tc: TestCase) {
        let value = tc.draw(gs::floats::<f64>().allow_nan(false).allow_infinity(false));
        let digits = tc.draw(gs::integers::<u32>().min_value(16));
        assert_eq!(round_to(value, digits).to_bits(), value.to_bits());
    }

    #[test]
    fn rounding_that_would_overflow_returns_input() {
        assert_eq!(round_to(f64::MAX, 3), f64::MAX);
    }

    #[test]
    fn rounds_large_values_down_to_significant_digits() {
        assert_eq!(round_to(1234.5, 3), 1230.0);
        assert_eq!(round_to(1234.5, 2), 1200.0);
        assert_eq!(round_to(1234.5, 1), 1000.0);
        assert_eq!(round_to(1234.5, 5), 1234.5);
    }

    #[test]
    fn rounds_small_values() {
        assert_eq!(round_to(0.012_345, 2), 0.012);
        assert_eq!(round_to(0.012_345, 3), 0.0123);
        assert_eq!(round_to(1.5, 3), 1.5);
    }

    #[test]
    fn zero_significant_digits_behaves_like_one() {
        assert_eq!(round_to(1234.5, 0), 1000.0);
    }

    #[test]
    fn zero_and_non_finite_pass_through() {
        assert_eq!(round_to(0.0, 3), 0.0);
        assert!(round_to(f64::NAN, 3).is_nan());
        assert_eq!(round_to(f64::INFINITY, 3), f64::INFINITY);
    }

    #[test]
    fn negative_values_keep_sign() {
        assert_eq!(round_to(-1234.5, 3), -1230.0);
        assert_eq!(round_to(-0.012_345, 2), -0.012);
    }
}
