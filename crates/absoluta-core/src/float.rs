use std::fmt;

// Every inhabitant is finite, with a single canonical representation of zero.
// Since NaN cannot be constructed, equality is reflexive and Eq is valid.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FiniteFloat(f64);

impl FiniteFloat {
    pub fn new(value: f64) -> Option<Self> {
        if !value.is_finite() {
            return None;
        }
        Some(Self(if value == 0.0 { 0.0 } else { value }))
    }

    pub fn get(self) -> f64 {
        self.0
    }
}

impl Eq for FiniteFloat {}

impl fmt::Display for FiniteFloat {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Rust's shortest round-tripping decimal representation. Retain a
        // fractional marker for integral Float values, including zero.
        let text = self.0.to_string();
        formatter.write_str(&text)?;
        if !text.contains('.') && !text.contains('e') && !text.contains('E') {
            formatter.write_str(".0")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_non_finite_values_and_normalizes_both_zeros() {
        for number in [f64::INFINITY, f64::NEG_INFINITY, f64::NAN] {
            assert!(FiniteFloat::new(number).is_none());
        }
        let positive = FiniteFloat::new(0.0).unwrap();
        let negative = FiniteFloat::new(-0.0).unwrap();
        assert_eq!(positive, negative);
        assert_eq!(negative.get().to_bits(), 0.0_f64.to_bits());
        assert_eq!(negative.to_string(), "0.0");
        assert!(FiniteFloat::new(f64::MAX).is_some());
        assert!(FiniteFloat::new(f64::MIN_POSITIVE).is_some());
    }

    #[test]
    fn renders_float_values_with_a_decimal_marker_and_roundtrips() {
        for (number, expected) in [
            (2.0, "2.0"),
            (2.5, "2.5"),
            (-1.25, "-1.25"),
            (0.1 + 0.2, "0.30000000000000004"),
        ] {
            let value = FiniteFloat::new(number).unwrap();
            assert_eq!(value.to_string(), expected);
        }
        for number in [
            f64::MAX,
            f64::MIN,
            f64::MIN_POSITIVE,
            f64::from_bits(1),
            1.2345678901234567,
        ] {
            let value = FiniteFloat::new(number).unwrap();
            assert_eq!(
                value.to_string().parse::<f64>().unwrap().to_bits(),
                number.to_bits()
            );
        }
    }
}
