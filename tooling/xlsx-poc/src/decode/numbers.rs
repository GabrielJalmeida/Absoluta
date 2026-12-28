//! Exact decimal-to-Int conversion; never convert a rounded float back to an Int.
struct Decimal<'a> {
    negative: bool,
    whole: &'a str,
    fraction: &'a str,
    shift: i32,
}

fn decimal(raw: &str) -> Option<Decimal<'_>> {
    if raw.is_empty() || raw.len() > 128 {
        return None;
    }
    let (negative, body) = raw.strip_prefix('-').map_or((false, raw), |s| (true, s));
    let (mantissa, exp) = match body.split_once(['e', 'E']) {
        Some((m, e)) => {
            if e.is_empty()
                || !e
                    .strip_prefix(['+', '-'])
                    .unwrap_or(e)
                    .bytes()
                    .all(|b| b.is_ascii_digit())
            {
                return None;
            }
            (m, e.parse::<i32>().ok()?)
        }
        None => (body, 0),
    };
    if !(-10_000..=10_000).contains(&exp) {
        return None;
    }
    let (whole, fraction) = match mantissa.split_once('.') {
        Some((w, f)) if !f.is_empty() => (w, f),
        Some(_) => return None,
        None => (mantissa, ""),
    };
    if whole.is_empty()
        || !whole
            .bytes()
            .chain(fraction.bytes())
            .all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let shift = exp.checked_sub(i32::try_from(fraction.len()).ok()?)?;
    Some(Decimal {
        negative,
        whole,
        fraction,
        shift,
    })
}

// A signed token with at most 15 ASCII digits is in the exact integer
// range of both language Int and IEEE-754 binary64. Longer tokens, decimal
// points, exponents, and malformed syntax go through the original grammar.
fn short_integer(raw: &str) -> Option<i64> {
    let (negative, digits) = raw.strip_prefix('-').map_or((false, raw), |s| (true, s));
    if digits.is_empty() || digits.len() > 15 {
        return None;
    }
    let mut value = 0_i64;
    for byte in digits.bytes() {
        if !byte.is_ascii_digit() {
            return None;
        }
        value = value * 10 + i64::from(byte - b'0');
    }
    Some(if negative { -value } else { value })
}

pub(super) fn integer(raw: &str) -> Option<i64> {
    if let Some(value) = short_integer(raw) {
        return Some(value);
    }
    let n = decimal(raw)?;
    // The decimal grammar already validated both slices as ASCII digits.
    // Drop leading zeros across the decimal point without concatenating.
    let whole = n.whole.trim_start_matches('0');
    let fraction = if whole.is_empty() {
        n.fraction.trim_start_matches('0')
    } else {
        n.fraction
    };
    let len = whole.len() + fraction.len();
    if len == 0 {
        return Some(0);
    }
    let digits = whole.bytes().chain(fraction.bytes());
    let (keep, append) = if n.shift < 0 {
        let remove = usize::try_from(-n.shift).ok()?;
        let keep = len.checked_sub(remove)?;
        if keep == 0 || !digits.clone().skip(keep).all(|b| b == b'0') {
            return None;
        }
        (keep, 0)
    } else {
        (len, usize::try_from(n.shift).ok()?)
    };
    if keep.checked_add(append)? > 15 {
        return None;
    }
    // At most 15 digits, so the accumulator cannot overflow i64.
    let mut value = digits
        .take(keep)
        .fold(0_i64, |n, b| n * 10 + i64::from(b - b'0'));
    for _ in 0..append {
        value = value.checked_mul(10)?;
    }
    Some(if n.negative { -value } else { value })
}

pub(super) fn floating(raw: &str) -> Option<f64> {
    if let Some(value) = short_integer(raw) {
        return Some(value as f64);
    }
    let n = decimal(raw)?;
    if !raw.contains(['.', 'e', 'E']) {
        // Match Core's JSON contract for plain integer tokens.
        let i = raw.parse::<i64>().ok()?;
        let f = i as f64;
        if f as i128 != i128::from(i) {
            return None;
        }
        return Some(if f == 0.0 { 0.0 } else { f });
    }
    let value = raw.parse::<f64>().ok()?;
    if !value.is_finite()
        || value == 0.0 && n.whole.bytes().chain(n.fraction.bytes()).any(|b| b != b'0')
    {
        return None;
    }
    Some(if value == 0.0 { 0.0 } else { value })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn borrowed_decimal_matches_previous_decoder() {
        let check = |raw: &str| {
            assert_eq!(integer(raw), legacy::integer(raw), "integer: {raw}");
            assert_eq!(
                floating(raw).map(f64::to_bits),
                legacy::floating(raw).map(f64::to_bits),
                "float: {raw}"
            );
        };
        for raw in [
            "",
            "-",
            "+1",
            "01",
            "0",
            "-0",
            "-0.000",
            "0.0001e4",
            "000.00000001e8",
            "0001.00e-1",
            "1e+0",
            "1e-0",
            "1e+",
            "1e-",
            "1e",
            "1E",
            "1e--1",
            "1.2.3",
            "1.",
            ".1",
            "1e1e1",
            " 1",
            "1 ",
            "1_000",
            "１２",
            "NaN",
            "inf",
            "9007199254740993",
            "9007199254740992",
            "9223372036854775807",
            "-9223372036854775808",
            "1000000000000000",
            "999999999999999",
            "1e309",
            "5e-324",
            "1e-325",
            "0e-10000",
            "0e10000",
            "0e10001",
            "0e-10001",
            "9999999999999990e-1",
            "9999999999999991e-1",
        ] {
            check(raw);
        }
        for len in [126, 127, 128, 129] {
            check(&"0".repeat(len));
            check(&"9".repeat(len));
        }
        for sign in ["", "-"] {
            for whole in ["0", "000", "01", "123", "10000", "999999999999999"] {
                for fraction in ["", ".0", ".00001", ".5000", ".00000000000000001", ".12345"] {
                    for exponent in [
                        "", "e0", "E+1", "e-1", "e5", "e-5", "e15", "e-15", "e308", "e-324",
                        "e10000", "e-10000",
                    ] {
                        check(&format!("{sign}{whole}{fraction}{exponent}"));
                    }
                }
            }
        }
    }

    #[test]
    fn short_tokens_match_legacy_including_leading_zeros_and_negative_zero() {
        for number in 0..=10_000 {
            for raw in [
                number.to_string(),
                format!("-{number}"),
                format!("{number:015}"),
                format!("-{number:015}"),
            ] {
                assert_eq!(integer(&raw), legacy::integer(&raw));
                assert_eq!(
                    floating(&raw).map(f64::to_bits),
                    legacy::floating(&raw).map(f64::to_bits)
                );
            }
        }
        for raw in [
            "999999999999999",
            "-999999999999999",
            "1000000000000000",
            "0000000000000001",
            "-0000000000000000",
            "0000000000000000",
            "+0",
            "0e0",
            "-0.0",
            "01a",
            "１２３",
            "1 2",
        ] {
            assert_eq!(integer(raw), legacy::integer(raw));
            assert_eq!(
                floating(raw).map(f64::to_bits),
                legacy::floating(raw).map(f64::to_bits)
            );
        }
    }

    // F4d.6b numeric implementation retained only for regression testing.
    mod legacy {
        struct Decimal {
            negative: bool,
            digits: String,
            shift: i32,
        }

        fn decimal(raw: &str) -> Option<Decimal> {
            if raw.is_empty() || raw.len() > 128 {
                return None;
            }
            let (negative, body) = raw.strip_prefix('-').map_or((false, raw), |s| (true, s));
            let (mantissa, exp) = match body.split_once(['e', 'E']) {
                Some((m, e)) => {
                    if e.is_empty()
                        || !e
                            .strip_prefix(['+', '-'])
                            .unwrap_or(e)
                            .bytes()
                            .all(|b| b.is_ascii_digit())
                    {
                        return None;
                    }
                    (m, e.parse::<i32>().ok()?)
                }
                None => (body, 0),
            };
            if !(-10_000..=10_000).contains(&exp) {
                return None;
            }
            let (whole, fraction) = match mantissa.split_once('.') {
                Some((w, f)) if !f.is_empty() => (w, f),
                Some(_) => return None,
                None => (mantissa, ""),
            };
            if whole.is_empty()
                || !whole
                    .bytes()
                    .chain(fraction.bytes())
                    .all(|b| b.is_ascii_digit())
            {
                return None;
            }
            let digits = format!("{whole}{fraction}");
            let shift = exp.checked_sub(i32::try_from(fraction.len()).ok()?)?;
            Some(Decimal {
                negative,
                digits,
                shift,
            })
        }

        pub(super) fn integer(raw: &str) -> Option<i64> {
            let n = decimal(raw)?;
            let digits = n.digits.trim_start_matches('0');
            if digits.is_empty() {
                return Some(0);
            }
            let mut significant = digits;
            let mut append = 0_usize;
            if n.shift < 0 {
                let remove = usize::try_from(-n.shift).ok()?;
                let keep = significant.len().checked_sub(remove)?;
                if keep == 0 || !significant[keep..].bytes().all(|b| b == b'0') {
                    return None;
                }
                significant = &significant[..keep];
            } else {
                append = usize::try_from(n.shift).ok()?;
            }
            if significant.len().checked_add(append)? > 15 {
                return None;
            }
            let mut value = significant.parse::<i64>().ok()?;
            for _ in 0..append {
                value = value.checked_mul(10)?;
            }
            Some(if n.negative { -value } else { value })
        }

        pub(super) fn floating(raw: &str) -> Option<f64> {
            let n = decimal(raw)?;
            if !raw.contains(['.', 'e', 'E']) {
                // Match Core's JSON contract for plain integer tokens.
                let i = raw.parse::<i64>().ok()?;
                let f = i as f64;
                if f as i128 != i128::from(i) {
                    return None;
                }
                return Some(if f == 0.0 { 0.0 } else { f });
            }
            let value = raw.parse::<f64>().ok()?;
            if !value.is_finite() || value == 0.0 && n.digits.bytes().any(|b| b != b'0') {
                return None;
            }
            Some(if value == 0.0 { 0.0 } else { value })
        }
    }

    #[test]
    fn exact_integer_scientific_notation() {
        for (raw, expected) in [
            ("1.000", 1),
            ("1e3", 1000),
            ("-2.50e1", -25),
            ("999999999999999", 999999999999999),
            ("-999999999999999", -999999999999999),
            ("000.000e999", 0),
            ("1234567890123450e-1", 123456789012345),
        ] {
            assert_eq!(integer(raw), Some(expected));
        }
        for raw in [
            "1.0000000000000001",
            "1e-1",
            "1000000000000000",
            "1e1000",
            "0.1",
            "1.2e0",
            "1.",
            " 1",
            "NaN",
            "1e-",
            "inf",
            "1.2.3",
        ] {
            assert_eq!(integer(raw), None);
        }
    }

    #[test]
    fn finite_float_and_no_silent_underflow() {
        assert_eq!(floating("1.5e2"), Some(150.0));
        assert_eq!(floating("-0.0").unwrap().to_bits(), 0.0_f64.to_bits());
        assert_eq!(floating("0e-999"), Some(0.0));
        for raw in [
            "1e309",
            "1e-999",
            "NaN",
            "inf",
            "9007199254740993",
            " 1",
            "1e",
            "1e-",
        ] {
            assert_eq!(floating(raw), None);
        }
    }
}
