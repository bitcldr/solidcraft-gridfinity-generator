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
/// The scoop stops this far below the top of its compartment.
pub const BIN_SCOOP_TOP_MARGIN: f64 = 0.1;
pub const BIN_MAGNET_HOLE_GROOVE_DEPTH: f64 = 0.6;
/// Widens the mouth of magnet sockets, so magnets go in easier.
pub const BIN_MAGNET_SOCKET_CHAMFER: f64 = 0.5;
pub const DIMENSION_SCREW_HOLES_OFFSET: f64 = 8.0;

/// The clearance the lip wall thickness is defined with; the bin's own clearance does not change it.
pub const BIN_XY_CLEARANCE: f64 = 0.25;
pub const BIN_LIP_EXTRA_HEIGHT: f64 = 4.4;
pub const BIN_LIP_WALL_THICKNESS: f64 = BIN_BASE_TOP_SECTION_HEIGHT - BIN_XY_CLEARANCE;
pub const BIN_LIP_TOP_RECESS_HEIGHT: f64 = 0.6;
/// Straight part of the support under a full lip, from its inner tip down.
pub const BIN_LIP_SUPPORT_WALL_HEIGHT: f64 = 1.2;
pub const BIN_WALL_THICKNESS: f64 = 1.2;
pub const BIN_COMPARTMENT_BOTTOM_THICKNESS: f64 = 1.0;
/// Compartment corners shrink with the wall thickness down to this, the inside radius of the lip.
pub const BIN_BODY_CUTOUT_BOTTOM_FILLET_RADIUS: f64 = BIN_CORNER_FILLET_RADIUS - BIN_LIP_WALL_THICKNESS;
/// The lip's sharp top is put on a step of this.
pub const LIP_SHARP_TOP_STEP: f64 = 0.1;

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
