use crate::js_compat;
use crate::math::round_to;

/// A unit in a formatting table: the scale (`value`) and the suffix printed
/// after the scaled number (`notation`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Unit {
    pub value: f64,
    pub notation: &'static str,
}

const FALLBACK_UNIT: Unit = Unit {
    value: 1.0,
    notation: "",
};

/// Formats `value` using the first unit in `units` (ordered largest to
/// smallest) whose scale it reaches, falling back to the last unit (or a
/// unit-less scale of 1 when `units` is empty). The scaled number is rounded to
/// `significant_digits` significant digits and printed JS-style
/// (`1.5KB`, `12.3MB`, `1KB`).
///
/// When rounding carries the number up to the next larger unit's scale, the
/// value is printed in that unit instead (`999.9` bytes is `1KB`, not `1000B`).
/// Negative values are formatted by magnitude with a leading `-`
/// (`-5` seconds is `-5s`).
pub fn format_unit(value: f64, significant_digits: u32, units: &[Unit]) -> String {
    if value < 0.0 {
        return format!("-{}", format_unit(-value, significant_digits, units));
    }
    let mut index = units
        .iter()
        .position(|unit| value >= unit.value)
        .unwrap_or(units.len().saturating_sub(1));
    loop {
        let unit = units.get(index).copied().unwrap_or(FALLBACK_UNIT);
        let scaled = round_to(value / unit.value, significant_digits);
        // Rounding can reach the next unit (999.9 → 1000): move up to it.
        match index.checked_sub(1).and_then(|larger| units.get(larger)) {
            Some(larger) if scaled >= larger.value / unit.value => index -= 1,
            _ => return format!("{}{}", js_compat::number_to_string(scaled), unit.notation),
        }
    }
}

/// Test helper for the unit formatters' properties: asserts that `output`
/// (as printed by [`format_unit`] with 3 significant digits) is a decimal
/// number followed by exactly one notation from `units`, that the number times
/// that unit's scale is within 0.5 % of `value`, and that the number is below
/// the ratio to the next larger unit (`999.9` bytes prints `1KB`, not `1000B`).
#[cfg(test)]
pub(crate) fn assert_output_matches_input(output: &str, value: f64, units: &[Unit]) {
    let split = output
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(output.len());
    let (number, notation) = output.split_at(split);
    let number: f64 = number
        .parse()
        .unwrap_or_else(|_| panic!("no leading number in {output:?}"));
    let matching: Vec<usize> = units
        .iter()
        .enumerate()
        .filter(|(_, unit)| unit.notation == notation)
        .map(|(index, _)| index)
        .collect();
    assert_eq!(
        matching.len(),
        1,
        "notation {notation:?} of {output:?} is not exactly one unit"
    );
    let index = matching[0];
    let unit = units[index];
    assert!(
        (number * unit.value - value).abs() <= 0.005 * value,
        "{output:?} is not within 0.5 % of {value}"
    );
    if let Some(larger) = index.checked_sub(1).map(|larger| units[larger]) {
        assert!(
            number < larger.value / unit.value,
            "{output:?} should have rolled over to {}",
            larger.notation
        );
    }
}

#[cfg(test)]
mod tests {
    use super::{Unit, assert_output_matches_input, format_unit};
    use hegel::TestCase;
    use hegel::generators as gs;

    const UNITS: &[Unit] = &[
        Unit {
            value: 1000.0,
            notation: "K",
        },
        Unit {
            value: 1.0,
            notation: "",
        },
    ];

    #[test]
    fn picks_largest_matching_unit() {
        assert_eq!(format_unit(1500.0, 3, UNITS), "1.5K");
        assert_eq!(format_unit(1000.0, 3, UNITS), "1K");
        assert_eq!(format_unit(999.0, 3, UNITS), "999");
    }

    #[test]
    fn rounds_to_significant_digits() {
        assert_eq!(format_unit(1234.0, 3, UNITS), "1.23K");
        assert_eq!(format_unit(1234.0, 2, UNITS), "1.2K");
        assert_eq!(format_unit(1234.0, 1, UNITS), "1K");
    }

    #[test]
    fn falls_back_to_last_unit_below_smallest_scale() {
        assert_eq!(format_unit(0.5, 3, UNITS), "0.5");
        assert_eq!(format_unit(0.0, 3, UNITS), "0");
    }

    #[test]
    fn empty_unit_table_uses_unitless_scale() {
        assert_eq!(format_unit(1500.0, 3, &[]), "1500");
    }

    #[hegel::test]
    fn prop_never_panics(tc: TestCase) {
        let value = tc.draw(gs::floats::<f64>());
        let digits = tc.draw(gs::integers::<u32>());
        let _ = format_unit(value, digits, UNITS);
        let _ = format_unit(value, digits, &[]);
    }

    #[hegel::test]
    fn prop_negative_mirrors_positive(tc: TestCase) {
        let value = tc.draw(gs::floats::<f64>().min_value_exclusive(0.0).max_value(1e18));
        assert_eq!(
            format_unit(-value, 3, UNITS),
            format!("-{}", format_unit(value, 3, UNITS))
        );
    }

    #[hegel::test]
    fn prop_output_matches_input_to_three_digits(tc: TestCase) {
        let value = tc.draw(gs::floats::<f64>().min_value(0.0).max_value(1e18));
        assert_output_matches_input(&format_unit(value, 3, UNITS), value, UNITS);
    }

    #[test]
    fn rounding_up_rolls_over_to_the_next_unit() {
        assert_eq!(format_unit(999.9, 3, UNITS), "1K");
    }

    #[test]
    fn negative_values_format_by_magnitude() {
        assert_eq!(format_unit(-1500.0, 3, UNITS), "-1.5K");
    }
}
