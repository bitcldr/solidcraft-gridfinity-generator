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

/// The size as the dialog shows it: 2 or 2.5.
pub fn format_size(size: f64) -> String {
    super::dim::format_number((size * 2.0).round() / 2.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_show_whole_or_half() {
        assert_eq!(format_size(2.0), "2");
        assert_eq!(format_size(2.5), "2.5");
    }

    #[test]
    fn base_height_is_five_millimetres() {
        assert!((BIN_BASE_HEIGHT - 5.0).abs() < 1e-12);
    }
}
