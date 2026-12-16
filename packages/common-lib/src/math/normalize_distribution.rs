use super::sum::sum;

/// Scales `values` so they sum to 1. An all-zero (or empty) input yields
/// non-finite entries, mirroring the original library's `1 / 0` behaviour.
pub fn normalize_distribution(values: &[f64]) -> Vec<f64> {
    let inverse_sum = 1.0 / sum(values);
    values.iter().map(|value| value * inverse_sum).collect()
}

#[cfg(test)]
mod tests {
    // Exact comparisons are intentional: these inputs normalise exactly.
    #![allow(clippy::float_cmp)]

    use super::normalize_distribution;
    use crate::math::sum::sum;
    use hegel::TestCase;
    use hegel::generators as gs;

    #[test]
    fn scales_to_unit_sum() {
        assert_eq!(
            normalize_distribution(&[1.0, 1.0, 2.0]),
            vec![0.25, 0.25, 0.5]
        );
        assert_eq!(normalize_distribution(&[5.0]), vec![1.0]);
    }

    #[test]
    fn empty_input_is_empty() {
        assert_eq!(normalize_distribution(&[]), Vec::<f64>::new());
    }

    #[test]
    fn zero_sum_yields_non_finite() {
        let out = normalize_distribution(&[0.0, 0.0]);
        assert_eq!(out.len(), 2);
        assert!(out.iter().all(|v| !v.is_finite()));
    }

    #[hegel::test]
    fn prop_normalises_to_unit_sum(tc: TestCase) {
        let positive = gs::floats::<f64>().min_value(1e-6).max_value(1e6);
        let values = tc.draw(gs::vecs(positive).min_size(1).max_size(64));
        let out = normalize_distribution(&values);
        assert_eq!(out.len(), values.len());
        assert!(
            out.iter().all(|entry| (0.0..=1.0).contains(entry)),
            "{out:?}"
        );
        assert!((sum(&out) - 1.0).abs() <= 1e-9, "{out:?}");
    }

    #[hegel::test]
    fn prop_never_panics(tc: TestCase) {
        let values = tc.draw(gs::vecs(gs::floats::<f64>()).max_size(64));
        assert_eq!(normalize_distribution(&values).len(), values.len());
    }
}
