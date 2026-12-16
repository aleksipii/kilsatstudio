//! Finnish number formatting for text the user sees: decimal comma and a
//! space before the unit ("12,00 s", "×1,5"). Display only. Project files,
//! YAML and test fingerprints keep their own, locale-free formatting.
use std::fmt;

/// A number shown with a decimal comma. It honours the format precision, so
/// `format!("{:.2}", Num(1.5))` is `1,50`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Num(pub f64);

impl fmt::Display for Num {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match f.precision() {
            Some(precision) => format!("{:.precision$}", self.0),
            None => format!("{}", self.0),
        };
        f.write_str(&text.replace('.', ","))
    }
}

/// `value` with `decimals` decimals and a decimal comma.
pub(crate) fn dec(value: f64, decimals: usize) -> String {
    format!("{value:.decimals$}").replace('.', ",")
}

/// Seconds, e.g. `12,00 s`.
pub(crate) fn sec(value: f64, decimals: usize) -> String {
    format!("{} s", dec(value, decimals))
}

/// A time range, e.g. `1,25–3,50 s`.
pub(crate) fn sec_range(from: f64, to: f64, decimals: usize) -> String {
    format!("{}–{}", dec(from, decimals), sec(to, decimals))
}

/// A magnification, e.g. `×1,5`.
pub(crate) fn scale(value: f64) -> String {
    format!("×{}", dec(value, 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_use_a_decimal_comma_and_a_unit_space() {
        assert_eq!(dec(12.0, 2), "12,00");
        assert_eq!(sec(12.0, 2), "12,00 s");
        assert_eq!(sec(0.0, 1), "0,0 s");
        assert_eq!(sec(-0.25, 3), "-0,250 s");
        assert_eq!(scale(1.0), "×1,0");
        assert_eq!(sec_range(1.25, 3.5, 2), "1,25–3,50 s");
        assert_eq!(dec(3.0, 0), "3");
    }

    #[test]
    fn the_display_wrapper_honours_precision() {
        assert_eq!(format!("{:.3}", Num(0.5)), "0,500");
        assert_eq!(format!("{:.0}", Num(2.4)), "2");
        assert!(!format!("{}", Num(1.25)).contains('.'));
    }
}
