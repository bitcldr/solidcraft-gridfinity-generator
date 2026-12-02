//! A number for the plugin's own math together with the SolidCraft expression it stands for.
//! Port of the Fusion add-in's `dim.py`. Lengths are in millimetres.
//!
//! A dim made from a parameter is an expression dim: SolidCraft gets its formula, so the model
//! follows the parameter. A dim made only from numbers is a value dim: SolidCraft gets the plain
//! length. Combining dims keeps the expression kind if either side has it.

use std::fmt;
use std::ops::{Add, Div, Mul, Sub};

#[derive(Clone, Debug, PartialEq)]
pub struct Dim {
    pub value: f64,
    pub expression: String,
    pub is_expression: bool,
    /// Compound expressions get parentheses when used as an operand.
    compound: bool,
}

/// A number as SolidCraft reads it: at most 6 decimals, no trailing zeros.
pub fn format_number(value: f64) -> String {
    let rounded = (value * 1e6).round() / 1e6;
    let text = format!("{rounded:.6}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" { "0".into() } else { text.into() }
}

/// A pick point, rounded to 1e-6 mm so plans stay readable and comparable.
pub fn pick(point: [f64; 3]) -> serde_json::Value {
    let r = |v: f64| { let r = (v * 1e6).round() / 1e6; if r == 0.0 { 0.0 } else { r } };
    serde_json::json!([r(point[0]), r(point[1]), r(point[2])])
}

impl Dim {
    /// A plain length in millimetres.
    pub fn length(value: f64) -> Dim {
        Dim { value, expression: format!("{} mm", format_number(value)), is_expression: false, compound: false }
    }

    /// A plain number without a unit, for counts and factors.
    pub fn number(value: f64) -> Dim {
        Dim { value, expression: format_number(value), is_expression: false, compound: false }
    }

    /// A user parameter with its current value.
    pub fn parameter(name: &str, value: f64) -> Dim {
        Dim { value, expression: name.into(), is_expression: true, compound: false }
    }

    /// The same dim, given to SolidCraft as its expression to keep the formula in the model.
    pub fn as_expression(&self) -> Dim {
        Dim { is_expression: true, ..self.clone() }
    }

    pub fn abs(&self) -> Dim {
        Dim { value: self.value.abs(), expression: format!("abs({})", self.expression), is_expression: self.is_expression, compound: false }
    }

    /// The smaller of the two, as SolidCraft's `min`, so it changes with the parameters.
    pub fn min(a: &Dim, b: &Dim) -> Dim {
        Dim::function("min", a, b, a.value.min(b.value))
    }

    /// The larger of the two, as SolidCraft's `max`, so it changes with the parameters.
    pub fn max(a: &Dim, b: &Dim) -> Dim {
        Dim::function("max", a, b, a.value.max(b.value))
    }

    fn function(name: &str, a: &Dim, b: &Dim, value: f64) -> Dim {
        // SolidCraft separates function arguments with commas (Fusion uses semicolons).
        Dim {
            value,
            expression: format!("{name}({}, {})", a.expression, b.expression),
            is_expression: a.is_expression || b.is_expression,
            compound: false,
        }
    }

    fn operand(&self) -> String {
        if self.compound { format!("({})", self.expression) } else { self.expression.clone() }
    }

    fn combine(left: &Dim, right: &Dim, operator: &str, value: f64) -> Dim {
        Dim {
            value,
            expression: format!("{} {operator} {}", left.operand(), right.operand()),
            is_expression: left.is_expression || right.is_expression,
            compound: true,
        }
    }

    /// What SolidCraft gets for a length field: the formula of an expression dim, else the value in mm.
    pub fn length_expr(&self) -> String {
        if self.is_expression { self.expression.clone() } else { format!("{} mm", format_number(self.value)) }
    }

    /// What SolidCraft gets for a unitless field: the formula of an expression dim, else the number.
    pub fn number_expr(&self) -> String {
        if self.is_expression { self.expression.clone() } else { format_number(self.value) }
    }
}

impl fmt::Display for Dim {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.expression)
    }
}

macro_rules! dim_op {
    ($trait:ident, $method:ident, $symbol:literal, $op:tt) => {
        impl $trait<&Dim> for &Dim {
            type Output = Dim;
            fn $method(self, other: &Dim) -> Dim {
                Dim::combine(self, other, $symbol, self.value $op other.value)
            }
        }
        impl $trait<Dim> for Dim {
            type Output = Dim;
            fn $method(self, other: Dim) -> Dim { (&self).$method(&other) }
        }
        impl $trait<&Dim> for Dim {
            type Output = Dim;
            fn $method(self, other: &Dim) -> Dim { (&self).$method(other) }
        }
        impl $trait<Dim> for &Dim {
            type Output = Dim;
            fn $method(self, other: Dim) -> Dim { self.$method(&other) }
        }
    };
}

dim_op!(Add, add, "+", +);
dim_op!(Sub, sub, "-", -);
dim_op!(Mul, mul, "*", *);
dim_op!(Div, div, "/", /);

/// Scaling by a plain factor, which has no unit.
impl Mul<f64> for &Dim {
    type Output = Dim;
    fn mul(self, factor: f64) -> Dim { self * &Dim::number(factor) }
}
impl Mul<f64> for Dim {
    type Output = Dim;
    fn mul(self, factor: f64) -> Dim { &self * &Dim::number(factor) }
}
impl Div<f64> for &Dim {
    type Output = Dim;
    fn div(self, factor: f64) -> Dim { self / &Dim::number(factor) }
}
impl Div<f64> for Dim {
    type Output = Dim;
    fn div(self, factor: f64) -> Dim { &self / &Dim::number(factor) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_numbers_without_trailing_zeros() {
        assert_eq!(format_number(42.0), "42");
        assert_eq!(format_number(0.25), "0.25");
        assert_eq!(format_number(1.0 / 3.0), "0.333333");
        assert_eq!(format_number(-0.0000001), "0");
    }

    #[test]
    fn plain_lengths_stay_values() {
        let d = Dim::length(42.0) - Dim::length(0.5);
        assert_eq!(d.value, 41.5);
        assert!(!d.is_expression);
        assert_eq!(d.length_expr(), "41.5 mm");
    }

    #[test]
    fn parameters_make_expressions() {
        let w = Dim::parameter("gf_bin_1_base_width", 42.0);
        let d = &w * 2.0 - Dim::length(0.5);
        assert_eq!(d.value, 83.5);
        assert!(d.is_expression);
        assert_eq!(d.length_expr(), "(gf_bin_1_base_width * 2) - 0.5 mm");
    }

    #[test]
    fn compound_operands_get_parentheses() {
        let w = Dim::parameter("w", 42.0);
        let d = (&w - Dim::length(0.5)) / 2.0;
        assert_eq!(d.expression, "(w - 0.5 mm) / 2");
        assert_eq!(d.value, 20.75);
    }

    #[test]
    fn min_and_max_use_commas() {
        let w = Dim::parameter("w", 42.0);
        let r = Dim::length(25.0);
        let d = Dim::min(&w, &r);
        assert_eq!(d.expression, "min(w, 25 mm)");
        assert_eq!(d.value, 25.0);
        assert!(d.is_expression);
        assert_eq!(Dim::max(&w, &r).value, 42.0);
    }

    #[test]
    fn abs_keeps_the_kind() {
        let d = (Dim::length(1.0) - Dim::length(3.0)).abs();
        assert_eq!(d.value, 2.0);
        assert!(!d.is_expression);
        assert_eq!(d.expression, "abs(1 mm - 3 mm)");
    }

    #[test]
    fn as_expression_keeps_the_formula() {
        let d = (Dim::length(1.0) + Dim::length(2.0)).as_expression();
        assert_eq!(d.length_expr(), "1 mm + 2 mm");
    }
}
