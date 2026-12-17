use crate::js_compat;

/// Formats a percentage value rounded to one decimal place, e.g.
/// `format_percentage(12.34) == "12.3%"`. The input is already a percentage
/// (not a ratio): `0.1234` becomes `"0.1%"`.
pub fn format_percentage(value: f64) -> String {
    let rounded = js_compat::round(value * 10.0) / 10.0;
    format!("{}%", js_compat::number_to_string(rounded))
}

#[cfg(test)]
mod tests {
    use super::format_percentage;
    use hegel::TestCase;
    use hegel::generators as gs;

    #[test]
    fn rounds_to_one_decimal() {
        assert_eq!(format_percentage(0.1234), "0.1%");
        assert_eq!(format_percentage(12.34), "12.3%");
        assert_eq!(format_percentage(12.35), "12.4%");
        assert_eq!(format_percentage(99.96), "100%");
    }

    #[test]
    fn integers_have_no_fraction() {
        assert_eq!(format_percentage(50.0), "50%");
        assert_eq!(format_percentage(0.0), "0%");
    }

    #[test]
    fn negative_values() {
        assert_eq!(format_percentage(-12.34), "-12.3%");
    }

    #[hegel::test]
    fn prop_never_panics(tc: TestCase) {
        let _ = format_percentage(tc.draw(gs::floats::<f64>()));
    }

    #[hegel::test]
    #[hegel::explicit_test_case(value = 549_755_813_888.25_f64)]
    fn prop_output_parses_back(tc: TestCase) {
        let value = tc.draw(gs::floats::<f64>().min_value(-1e12).max_value(1e12));
        let output = format_percentage(value);
        let parsed: f64 = output.strip_suffix('%').unwrap().parse().unwrap();
        // Half of the 0.1 rounding step, plus slack for the printed decimal not
        // being representable: the f64 nearest it can sit up to half an ulp of
        // `value` away, and `value * 10.0` and the division back add an ulp
        // each. That error scales with `value`, not with the 0.05 step: at
        // 549755813888.25 the output 549755813888.3% is correct, yet parses
        // 0.05005 away.
        let slack = 4.0 * value.abs() * f64::EPSILON;
        assert!(
            (parsed - value).abs() <= 0.05 + slack,
            "{output:?} does not parse back to {value}"
        );
    }
}
