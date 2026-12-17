use super::format_unit::{Unit, format_unit};

const BYTE_UNITS: &[Unit] = &[
    Unit {
        value: 1000.0 * 1000.0 * 1000.0 * 1000.0 * 1000.0,
        notation: "PB",
    },
    Unit {
        value: 1000.0 * 1000.0 * 1000.0 * 1000.0,
        notation: "TB",
    },
    Unit {
        value: 1000.0 * 1000.0 * 1000.0,
        notation: "GB",
    },
    Unit {
        value: 1000.0 * 1000.0,
        notation: "MB",
    },
    Unit {
        value: 1000.0,
        notation: "KB",
    },
    Unit {
        value: 1.0,
        notation: "B",
    },
];

/// Formats a byte count with decimal (SI, base-1000) units and 3 significant
/// digits, e.g. `1.5KB`, `12.3MB`. Returns an empty string for `None`.
pub fn format_bytes(value: Option<f64>) -> String {
    value.map_or_else(String::new, |value| format_unit(value, 3, BYTE_UNITS))
}

#[cfg(test)]
mod tests {
    use super::{BYTE_UNITS, format_bytes};
    use crate::formatters::format_unit::assert_output_matches_input;
    use hegel::TestCase;
    use hegel::generators as gs;

    #[test]
    fn none_is_empty() {
        assert_eq!(format_bytes(None), "");
    }

    #[test]
    fn formats_each_scale() {
        assert_eq!(format_bytes(Some(0.0)), "0B");
        assert_eq!(format_bytes(Some(999.0)), "999B");
        assert_eq!(format_bytes(Some(1000.0)), "1KB");
        assert_eq!(format_bytes(Some(1500.0)), "1.5KB");
        assert_eq!(format_bytes(Some(1_000_000.0)), "1MB");
        assert_eq!(format_bytes(Some(12_345_678.0)), "12.3MB");
        assert_eq!(format_bytes(Some(1_000_000_000.0)), "1GB");
        assert_eq!(format_bytes(Some(1_000_000_000_000.0)), "1TB");
        assert_eq!(format_bytes(Some(1_000_000_000_000_000.0)), "1PB");
        assert_eq!(format_bytes(Some(2_500_000_000_000_000.0)), "2.5PB");
    }

    #[hegel::test]
    fn prop_never_panics(tc: TestCase) {
        let _ = format_bytes(tc.draw(gs::optional(gs::floats::<f64>())));
    }

    #[hegel::test]
    fn prop_output_matches_input_to_three_digits(tc: TestCase) {
        let value = tc.draw(gs::floats::<f64>().min_value(0.0).max_value(1e18));
        assert_output_matches_input(&format_bytes(Some(value)), value, BYTE_UNITS);
    }

    #[test]
    fn rounding_up_rolls_over_to_the_next_unit() {
        assert_eq!(format_bytes(Some(999.9)), "1KB");
    }

    #[test]
    fn ties_still_round_up() {
        assert_eq!(format_bytes(Some(1125.0)), "1.13KB");
    }
}
