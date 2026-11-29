//! Gridfinity dimensions in millimetres, from the Fusion add-in's `const.py` (which keeps cm).
//! Only the values the plan uses so far are ported; later tasks add the rest.

/// Smallest base unit the dialogs accept.
pub const BASE_UNIT_MIN: f64 = 10.0;
/// Smallest height unit the dialogs accept.
pub const HEIGHT_UNIT_MIN: f64 = 5.0;

pub const BIN_CORNER_FILLET_RADIUS: f64 = 4.0;
pub const BIN_BASE_TOP_SECTION_HEIGHT: f64 = 2.4;
pub const BIN_BASE_MID_SECTION_HEIGHT: f64 = 1.8;
pub const BIN_BASE_BOTTOM_SECTION_HEIGHT: f64 = 0.8;
pub const BIN_BASE_HEIGHT: f64 = BIN_BASE_TOP_SECTION_HEIGHT + BIN_BASE_MID_SECTION_HEIGHT + BIN_BASE_BOTTOM_SECTION_HEIGHT;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_height_is_five_millimetres() {
        assert!((BIN_BASE_HEIGHT - 5.0).abs() < 1e-12);
    }
}
