//! Baseplates (port of `baseplateGenerator.createBaseplateBodies` and `baseplateBuilder.py`).
//!
//! A plate is sized in grid units, or fills an area such as a drawer: then the layout
//! (`layout.rs`) finds the cells, the padding and half cells for the rest of the area, and the
//! pieces that fit the print bed. The plate is built whole and cut into its pieces in place.
//!
//! One cell is a box cut by a socket, the shape of a bin foot grown by the clearance. The cell is
//! patterned over the grid and the copies joined, which is cheaper than cutting a plate with a
//! socket per cell. The plate outline then trims the outer cells and rounds the corners. A full
//! plate is thicker below the sockets and has magnet sockets and countersunk screw holes in it;
//! a skeletonized plate is as thick, but hollowed out under each socket, around pads that keep the
//! holes; a light plate is only the walls between the sockets. Padding widens the plate past the
//! cells on any side, and connection holes along the unpadded edges of a skeletonized plate take
//! screws that hold plates side by side together.

use super::consts::{BIN_BASE_BOTTOM_SECTION_HEIGHT, BIN_BASE_HEIGHT, BIN_BASE_TOP_SECTION_HEIGHT, BIN_CORNER_FILLET_RADIUS, BIN_MAGNET_SOCKET_CHAMFER, DIMENSION_SCREW_HOLES_OFFSET};
use super::dim::{Dim, format_number, pick};
use super::foot::{FootShape, cut_outside_rounded_rectangle_at, flatten_targets, foot_body};
use super::holes::cylinder;
use super::input::{Reader, at_least, parse_object, positive};
use super::layout::{Align, FillInput, FillLayout, compute_fill_layout};
use super::placement::find_placement;
use super::joints::{centers as joint_centers, joint_origins, joint_origins_at};
use super::outline::ShapeOutline;
use super::dovetail::{PieceCells, dovetails, seams};
use super::params::{BASEPLATE_BASE_NAME, BASEPLATE_OWN_NAMES, Paddings, baseplate_parameters, next_free_prefix};
use super::{Plan, PlanError, reply_ref};
use serde_json::{Value, json};

/// How far a countersunk screw head sits below the plate bottom before its cone starts.
const SCREW_HEAD_CUTOUT_OFFSET_HEIGHT: f64 = 0.5;
/// The chamfer around the plate's bottom outline.
const BOTTOM_CHAMFER: f64 = 0.5;
/// How far the pads around the holes of a skeletonized plate reach past the larger hole.
const SKELETON_PAD_MARGIN: f64 = 1.0;
/// Padding strips thinner than this are left out, as in Fusion.
const MIN_STRIP: f64 = 1e-4;
/// Grids of more cells than this are patterned and joined a row at a time.
const LARGE_GRID: u32 = 64;
/// How far a preview spreads the pieces of a fill apart, so they can be told apart.
const PREVIEW_PIECE_GAP: f64 = 5.0;
/// Fusion chamfers the bottom outline edges no further than this from the plate's length along Y.
const BOTTOM_CHAMFER_LENGTH_TOLERANCE: f64 = BIN_CORNER_FILLET_RADIUS * 3.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlateType {
    /// Only the walls between the sockets.
    Light,
    /// Solid below the sockets, with magnet sockets and screw holes.
    Full,
    /// As thick as a full plate, hollowed out under the sockets around pads for the holes.
    Skeletonized,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Sizing {
    /// Cells along X and Y, as given.
    GridUnits,
    /// As many cells as fit an area, cut into pieces that fit the print bed.
    FillArea,
}

/// Print beds by usable size in mm, from the Fusion add-in's `printBeds.py`.
pub const PRINT_BEDS: [(&str, f64, f64); 21] = [
    ("Bambu Lab A1 mini", 180.0, 180.0),
    ("Bambu Lab A1", 256.0, 256.0),
    ("Bambu Lab A2L", 330.0, 320.0),
    ("Bambu Lab P1P, P1S, X1, X1C, X1E", 256.0, 256.0),
    ("Bambu Lab P2S, X2D", 256.0, 256.0),
    ("Bambu Lab H2C", 330.0, 320.0),
    ("Bambu Lab H2D, H2D Pro", 350.0, 320.0),
    ("Bambu Lab H2S", 340.0, 320.0),
    ("Bambu Lab H3C", 330.0, 320.0),
    ("Prusa MINI", 180.0, 180.0),
    ("Prusa MK3, MK4", 250.0, 210.0),
    ("Prusa CORE One", 250.0, 220.0),
    ("Prusa XL", 360.0, 360.0),
    ("Creality Ender-3", 220.0, 220.0),
    ("Creality K1, K1C", 220.0, 220.0),
    ("Creality K1 Max", 300.0, 300.0),
    ("Elegoo Neptune 4", 225.0, 225.0),
    ("Voron 0", 120.0, 120.0),
    ("Voron 250", 250.0, 250.0),
    ("Voron 300", 300.0, 300.0),
    ("Voron 350", 350.0, 350.0),
];
/// The print bed choice that takes the bed width and length fields.
pub const CUSTOM_BED: &str = "Custom";

#[derive(Debug, Clone, PartialEq)]
pub struct BaseplateInput {
    pub sizing: Sizing,
    pub base_width: f64,
    pub base_length: f64,
    pub xy_clearance: f64,
    /// Cells along X and Y.
    pub plate_width: u32,
    pub plate_length: u32,
    pub plate_type: PlateType,
    pub has_magnet_sockets: bool,
    pub magnet_socket_size: f64,
    pub magnet_socket_depth: f64,
    pub has_screw_holes: bool,
    pub screw_hole_size: f64,
    pub screw_head_size: f64,
    /// How much thicker than a light plate a full plate is.
    pub extra_bottom_thickness: f64,
    /// How far the plate top stays below the top of the sockets, so bins sit on their feet.
    pub vertical_clearance: f64,
    /// How far the plate edge stops short of the outer cell border.
    pub plate_edge_clearance: f64,
    /// Holes along the edges, to screw plates side by side together: skeletonized plates only.
    pub has_connection_holes: bool,
    pub connection_hole_size: f64,
    /// Dovetails between the pieces of a fill, and the play of their sockets.
    pub has_dovetails: bool,
    /// A fill also makes a drawing of its pieces from above, each with its name and size.
    pub has_layout_sheet: bool,
    pub dovetail_clearance: f64,
    /// Leaves cells out of a grid units plate (`shape_cells`), an L or T for example.
    pub has_custom_shape: bool,
    pub shape_cells: Vec<super::shape::Cell>,
    pub has_padding: bool,
    /// Extra plate past the cells on each side.
    pub padding: Paddings,
    /// The area a fill covers.
    pub area_width: f64,
    pub area_length: f64,
    /// Where the grid goes in the area; the padding takes the rest.
    pub align_x: Align,
    pub align_y: Align,
    /// Fills a gap wide enough with a row of half cells instead of padding.
    pub use_half_cells: bool,
    /// A printer from [`PRINT_BEDS`], or [`CUSTOM_BED`] for the bed size fields.
    pub print_bed: String,
    pub bed_width: f64,
    pub bed_length: f64,
    /// Kept free on every side of the bed.
    pub bed_margin: f64,
    /// A joint origin at the bottom centre of every whole cell's socket.
    pub has_joint_origins: bool,
    /// Not an input: the XY extents of the baseplates already in the design, which a new one avoids.
    pub occupied: Vec<[f64; 4]>,
    /// Not an input: the grid offset of the plate this run builds again, which keeps its spot.
    pub spot: Option<(i64, i64)>,
    /// Not an input: a fill built on a picked drawer floor, its area's min corner and the floor's
    /// height (see `floor`).
    pub floor: Option<[f64; 3]>,
    /// Not an input: a picked floor that is not a rectangle, which the plate is trimmed to.
    pub floor_outline: Option<FloorOutline>,
    /// Not an input: set when the dialog previews the plate, which then spreads the pieces apart.
    pub is_preview: bool,
}

/// A picked floor that is not a rectangle: an L or a U, a cut or rounded corner, a hole. The fill
/// keeps the cells wholly on the floor, fills the sockets of the others, and is trimmed to the
/// floor's outline, the clearance short of its edges.
#[derive(Debug, Clone, PartialEq)]
pub struct FloorOutline {
    /// The floor's body and a point on the floor face, to extrude it.
    pub body: String,
    pub point: [f64; 3],
    /// The cells wholly on the floor, (column, row) from the front left.
    pub kept: Vec<(u32, u32)>,
}

impl Default for BaseplateInput {
    fn default() -> Self {
        BaseplateInput {
            sizing: Sizing::GridUnits,
            base_width: 42.0,
            base_length: 42.0,
            xy_clearance: 0.25,
            plate_width: 2,
            plate_length: 3,
            plate_type: PlateType::Light,
            has_magnet_sockets: true,
            magnet_socket_size: 6.5,
            magnet_socket_depth: 2.4,
            has_screw_holes: true,
            screw_hole_size: 3.2,
            screw_head_size: 6.0,
            extra_bottom_thickness: 6.4,
            vertical_clearance: 0.5,
            plate_edge_clearance: 0.05,
            has_connection_holes: false,
            connection_hole_size: 3.2,
            has_dovetails: false,
            has_layout_sheet: true,
            dovetail_clearance: 0.15,
            has_custom_shape: false,
            shape_cells: vec![],
            has_padding: false,
            padding: Paddings { left: 0.0, top: 0.0, right: 0.0, bottom: 0.0 },
            area_width: 400.0,
            area_length: 300.0,
            align_x: Align::Center,
            align_y: Align::Center,
            use_half_cells: true,
            print_bed: CUSTOM_BED.into(),
            bed_width: 256.0,
            bed_length: 256.0,
            bed_margin: 5.0,
            has_joint_origins: false,
            occupied: vec![],
            spot: None,
            floor: None,
            floor_outline: None,
            is_preview: false,
        }
    }
}

/// A plate size in cells: a whole number from 1 to 100, as the Fusion dialog takes it.
fn cells(field: &str, value: f64) -> Result<u32, PlanError> {
    if value < 1.0 || value.fract() != 0.0 || value > 100.0 {
        return Err(PlanError::invalid(field, format!("must be a whole number from 1 to 100, got {value}")));
    }
    Ok(value as u32)
}

impl BaseplateInput {
    pub fn parse(params: &Value) -> Result<BaseplateInput, PlanError> {
        use super::consts::BASE_UNIT_MIN;
        let r = Reader { params: parse_object(params)? };
        let d = BaseplateInput::default();
        let mut beds: Vec<(&str, &str)> = PRINT_BEDS.iter().map(|(n, _, _)| (*n, *n)).collect();
        beds.insert(0, (CUSTOM_BED, CUSTOM_BED));
        let input = BaseplateInput {
            sizing: r.choice("sizingMode", d.sizing, &[("Grid units", Sizing::GridUnits), ("Fill area", Sizing::FillArea)])?,
            base_width: at_least("baseWidth", r.number("baseWidth", d.base_width)?, BASE_UNIT_MIN)?,
            base_length: at_least("baseLength", r.number("baseLength", d.base_length)?, BASE_UNIT_MIN)?,
            xy_clearance: at_least("xyClearance", r.number("xyClearance", d.xy_clearance)?, 0.0)?,
            plate_width: cells("plateWidth", r.number("plateWidth", d.plate_width as f64)?)?,
            plate_length: cells("plateLength", r.number("plateLength", d.plate_length as f64)?)?,
            plate_type: r.choice("plateType", d.plate_type, &[("Light", PlateType::Light), ("Full", PlateType::Full), ("Skeletonized", PlateType::Skeletonized)])?,
            has_magnet_sockets: r.boolean("hasMagnetSockets", d.has_magnet_sockets)?,
            magnet_socket_size: positive("magnetSocketSize", r.number("magnetSocketSize", d.magnet_socket_size)?)?,
            magnet_socket_depth: positive("magnetSocketDepth", r.number("magnetSocketDepth", d.magnet_socket_depth)?)?,
            has_screw_holes: r.boolean("hasScrewHoles", d.has_screw_holes)?,
            screw_hole_size: positive("screwHoleSize", r.number("screwHoleSize", d.screw_hole_size)?)?,
            screw_head_size: positive("screwHeadSize", r.number("screwHeadSize", d.screw_head_size)?)?,
            extra_bottom_thickness: positive("extraBottomThickness", r.number("extraBottomThickness", d.extra_bottom_thickness)?)?,
            vertical_clearance: at_least("verticalClearance", r.number("verticalClearance", d.vertical_clearance)?, 0.0)?,
            plate_edge_clearance: at_least("plateEdgeClearance", r.number("plateEdgeClearance", d.plate_edge_clearance)?, 0.0)?,
            has_connection_holes: r.boolean("hasConnectionHoles", d.has_connection_holes)?,
            connection_hole_size: positive("connectionHoleSize", r.number("connectionHoleSize", d.connection_hole_size)?)?,
            has_dovetails: r.boolean("hasDovetails", d.has_dovetails)?,
            has_layout_sheet: r.boolean("hasLayoutSheet", d.has_layout_sheet)?,
            dovetail_clearance: at_least("dovetailClearance", r.number("dovetailClearance", d.dovetail_clearance)?, 0.0)?,
            has_custom_shape: r.boolean("hasCustomShape", d.has_custom_shape)?,
            shape_cells: super::shape::parse(&r.text("shapeCells", "")?).map_err(|e| PlanError::invalid("shapeCells", e))?,
            has_padding: r.boolean("hasPadding", d.has_padding)?,
            padding: Paddings {
                left: at_least("paddingLeft", r.number("paddingLeft", d.padding.left)?, 0.0)?,
                top: at_least("paddingTop", r.number("paddingTop", d.padding.top)?, 0.0)?,
                right: at_least("paddingRight", r.number("paddingRight", d.padding.right)?, 0.0)?,
                bottom: at_least("paddingBottom", r.number("paddingBottom", d.padding.bottom)?, 0.0)?,
            },
            area_width: positive("areaWidth", r.number("areaWidth", d.area_width)?)?,
            area_length: positive("areaLength", r.number("areaLength", d.area_length)?)?,
            align_x: r.choice("alignmentX", d.align_x, &[("Left", Align::Start), ("Center", Align::Center), ("Right", Align::End)])?,
            align_y: r.choice("alignmentY", d.align_y, &[("Front", Align::Start), ("Center", Align::Center), ("Back", Align::End)])?,
            use_half_cells: r.boolean("useHalfCells", d.use_half_cells)?,
            print_bed: r.choice("printBed", d.print_bed.as_str(), &beds)?.to_string(),
            bed_width: positive("bedWidth", r.number("bedWidth", d.bed_width)?)?,
            bed_length: positive("bedLength", r.number("bedLength", d.bed_length)?)?,
            bed_margin: at_least("bedMargin", r.number("bedMargin", d.bed_margin)?, 0.0)?,
            has_joint_origins: r.boolean("hasJointOrigins", d.has_joint_origins)?,
            occupied: vec![],
            spot: None,
            floor: None,
            floor_outline: None,
            is_preview: false,
        };
        if input.xy_clearance * 2.0 >= input.base_width.min(input.base_length) {
            return Err(PlanError::invalid("xyClearance", "leaves no room for the sockets"));
        }
        if input.sizing == Sizing::GridUnits && input.has_custom_shape {
            let cells = super::shape::normalize(&input.shape_cells, input.plate_width as i64, input.plate_length as i64);
            if let Some(error) = super::shape::shape_error(&cells) {
                return Err(PlanError::invalid("shapeCells", error));
            }
            if input.has_padding && !super::shape::is_rectangle(&cells, input.plate_width as i64, input.plate_length as i64) {
                return Err(PlanError::invalid("hasPadding", "a plate with a custom shape takes no padding"));
            }
        }
        if input.has_extended_bottom() && input.has_magnet_sockets && input.magnet_socket_depth >= input.extra_bottom_thickness {
            return Err(PlanError::invalid("magnetSocketDepth", format!("must be less than the extra bottom thickness, {} mm", input.extra_bottom_thickness)));
        }
        if input.has_extended_bottom() && input.has_screw_holes && input.screw_head_size <= input.screw_hole_size {
            return Err(PlanError::invalid("screwHeadSize", "must be more than the screw hole size"));
        }
        if input.has_extended_bottom() && input.has_screw_holes && input.screw_head_height() >= input.extra_bottom_thickness {
            return Err(PlanError::invalid("screwHeadSize", "the countersink is deeper than the extra bottom thickness"));
        }
        if input.plate_type == PlateType::Skeletonized && input.skeleton_pad_reach() >= input.base_width.min(input.base_length) / 2.0 - input.xy_clearance {
            return Err(PlanError::invalid("baseWidth", "the cells are too small for the pads around the holes of a skeletonized plate"));
        }
        input.shape()?;
        Ok(input)
    }

    /// The usable bed size: the printer's, or the bed fields for a custom bed.
    pub fn bed_size(&self) -> (f64, f64) {
        PRINT_BEDS.iter().find(|(n, _, _)| *n == self.print_bed).map_or((self.bed_width, self.bed_length), |(_, w, l)| (*w, *l))
    }

    fn fill_input(&self) -> FillInput {
        let (bed_width, bed_length) = self.bed_size();
        FillInput {
            area_width: self.area_width,
            area_length: self.area_length,
            bed_width,
            bed_length,
            bed_margin: self.bed_margin,
            base_width: self.base_width,
            base_length: self.base_length,
            xy_clearance: self.xy_clearance,
            seam_clearance: self.plate_edge_clearance,
            align_x: self.align_x,
            align_y: self.align_y,
            use_half_cells: self.use_half_cells,
        }
    }

    /// The fill layout of a fill area plate.
    pub fn fill_layout(&self) -> Result<FillLayout, PlanError> {
        compute_fill_layout(&self.fill_input()).map_err(|e| PlanError::invalid(if e.contains("print bed") { "bedWidth" } else { "areaWidth" }, e))
    }

    /// What the plate is made of, in either sizing mode.
    pub fn shape(&self) -> Result<PlateShape, PlanError> {
        let grid_name = |columns: u32, rows: u32| format!("Gridfinity baseplate {rows}x{columns}");
        if self.sizing == Sizing::GridUnits {
            let (columns, rows) = (self.plate_width as i64, self.plate_length as i64);
            let cells = self.has_custom_shape.then(|| super::shape::normalize(&self.shape_cells, columns, rows));
            return Ok(PlateShape {
                cells: cells.filter(|c| !super::shape::is_rectangle(c, columns, rows)),
                name: grid_name(self.plate_width, self.plate_length),
                columns: self.plate_width,
                rows: self.plate_length,
                padding: self.has_padding.then(|| self.padding.clone()),
                half_cells: HalfCells::default(),
                edge_clearance: self.plate_edge_clearance,
                pieces: None,
            });
        }
        let fill = self.fill_layout()?;
        let pieces = fill
            .pieces
            .iter()
            .map(|p| Piece {
                column: p.column,
                row: p.row,
                first_column: p.cell_offset_x,
                columns: p.cells_x,
                first_row: p.cell_offset_y,
                rows: p.cells_y,
                name: format!("{} ({}-{})", grid_name(p.cells_x, p.cells_y), p.column + 1, p.row + 1),
            })
            .collect();
        let mm = |v: f64| format_number((v * 10.0).round() / 10.0);
        Ok(PlateShape {
            name: format!("Gridfinity baseplate fill {}x{} mm", mm(self.area_length), mm(self.area_width)),
            columns: fill.x.cells,
            rows: fill.y.cells,
            padding: Some(Paddings { left: fill.x.padding_start, top: fill.y.padding_end, right: fill.x.padding_end, bottom: fill.y.padding_start }),
            half_cells: HalfCells { left: fill.x.half_cells_start, right: fill.x.half_cells_end, bottom: fill.y.half_cells_start, top: fill.y.half_cells_end },
            // A fill keeps the bin clearance on its outer edges, which face the area's walls.
            edge_clearance: self.xy_clearance,
            pieces: Some(pieces),
            cells: None,
        })
    }

    /// Whether the plate's size follows its `widthU` and `lengthU` parameters at once: a
    /// rectangle in grid units. Connection holes and joint origins are laid out for one size, so
    /// a plate with them keeps its size, and so do a custom shape and a filled area.
    pub fn follows_size(&self) -> bool {
        self.sizing == Sizing::GridUnits && !self.has_custom_shape && !self.has_cut_connection_holes() && !self.has_joint_origins
    }

    /// Whether the connection holes are cut: on a skeletonized plate only, as in Fusion.
    pub fn has_cut_connection_holes(&self) -> bool {
        self.plate_type == PlateType::Skeletonized && self.has_connection_holes
    }

    /// From the cell corner's hole centre to the far side of its pad.
    fn skeleton_pad_radius(&self) -> f64 {
        self.magnet_socket_size.max(self.screw_head_size) / 2.0 + SKELETON_PAD_MARGIN
    }

    /// How far from the cell border the pads reach.
    fn skeleton_pad_reach(&self) -> f64 {
        DIMENSION_SCREW_HOLES_OFFSET + self.skeleton_pad_radius()
    }

    /// A full plate goes on below the sockets.
    pub fn has_extended_bottom(&self) -> bool {
        self.plate_type != PlateType::Light
    }

    /// From the plate bottom to the top of the countersink cone.
    fn screw_head_height(&self) -> f64 {
        SCREW_HEAD_CUTOUT_OFFSET_HEIGHT + (self.screw_head_size - self.screw_hole_size) / 2.0
    }

    /// How deep the cells go, from the socket top.
    pub fn grid_height(&self) -> f64 {
        BIN_BASE_HEIGHT + if self.has_extended_bottom() { self.extra_bottom_thickness } else { 0.0 }
    }
}

/// The body and component name, as Fusion names it: rows first, then columns, or the area of a
/// fill, length first.
pub fn baseplate_name(input: &BaseplateInput) -> String {
    input.shape().map(|s| s.name).unwrap_or_default()
}

/// The component's name: a grid units plate with its outline size in mm, in the order of its
/// name (`Baseplate 2x3 (83.9 x 125.9 mm)`); a fill names its area already.
pub fn component_name(input: &BaseplateInput, shape: &PlateShape) -> String {
    let name = shape.name.replacen("Gridfinity baseplate", "Baseplate", 1);
    if shape.pieces.is_some() {
        return name;
    }
    let mm = |v: f64| format_number((v * 10.0).round() / 10.0);
    let p = shape.padding.clone().unwrap_or(Paddings { left: 0.0, top: 0.0, right: 0.0, bottom: 0.0 });
    let edge = shape.edge_clearance * 2.0;
    let x = input.base_width * shape.columns as f64 - edge + p.left + p.right;
    let y = input.base_length * shape.rows as f64 - edge + p.bottom + p.top;
    format!("{name} ({} x {} mm)", mm(y), mm(x))
}

/// Sides with a row of half cells past the whole ones.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct HalfCells {
    pub left: bool,
    pub right: bool,
    pub bottom: bool,
    pub top: bool,
}

/// One piece of a fill, in whole cells.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    pub column: usize,
    pub row: usize,
    pub first_column: u32,
    pub columns: u32,
    pub first_row: u32,
    pub rows: u32,
    pub name: String,
}

/// What a plate is made of, whichever way it is sized.
#[derive(Debug, Clone, PartialEq)]
pub struct PlateShape {
    /// The component's name, and the body's when the plate is one piece.
    pub name: String,
    /// Whole cells along X and Y.
    pub columns: u32,
    pub rows: u32,
    /// Padding per side, when the plate has any.
    pub padding: Option<Paddings>,
    pub half_cells: HalfCells,
    /// How far the plate edge stops short of the outer cells, before the padding.
    pub edge_clearance: f64,
    /// The pieces of a fill, row by row.
    pub pieces: Option<Vec<Piece>>,
    /// The cells of a plate with cells left out; `None` for a full grid.
    pub cells: Option<Vec<super::shape::Cell>>,
}

pub struct BaseplatePlan {
    pub prefix: String,
    pub plan: Plan,
    /// The grid offset, in cells, the plate was moved by to its spot.
    pub spot: Option<(i64, i64)>,
}

/// The hole cutters in the first corner of the socket, joined into one body: a magnet socket with
/// a chamfered mouth, and a screw hole through the bottom, countersunk from below.
fn hole_cutters(plan: &mut Plan, scope: &str, input: &BaseplateInput) -> Vec<Value> {
    let c = DIMENSION_SCREW_HOLES_OFFSET - input.xy_clearance;
    let center = [c, c];
    let floor = -BIN_BASE_HEIGHT;
    let bottom = -input.grid_height();
    let mut cutters = vec![];
    if input.has_magnet_sockets {
        let r = input.magnet_socket_size / 2.0;
        cutters.push(cylinder(plan, scope, "Plate magnet socket", center, r, floor, -input.magnet_socket_depth));
        // As wide as the chamfered mouth, from above the floor down to the chamfer's depth,
        // chamfered at the bottom in to the socket.
        let m = BIN_MAGNET_SOCKET_CHAMFER;
        let mouth = cylinder(plan, scope, "Plate magnet socket mouth", center, r + m, floor + m, -m * 2.0);
        plan.push(
            "Plate magnet socket chamfer",
            "solid.chamfer",
            json!({"edges": [[c + r + m, c, floor - m]], "body": mouth, "distance": format!("{} mm", format_number(m)), "name": format!("{scope} Plate magnet socket chamfer")}),
        );
        cutters.push(mouth);
    }
    if input.has_screw_holes {
        cutters.push(cylinder(plan, scope, "Plate screw hole", center, input.screw_hole_size / 2.0, floor, bottom - floor));
        let head_r = input.screw_head_size / 2.0;
        let head_h = input.screw_head_height();
        let head = cylinder(plan, scope, "Plate screw head", center, head_r, bottom, head_h);
        plan.push(
            "Plate screw head chamfer",
            "solid.chamfer",
            json!({
                "edges": [[c + head_r, c, bottom + head_h]], "body": head,
                "distance": format!("{} mm", format_number((input.screw_head_size - input.screw_hole_size) / 2.0)), "name": format!("{scope} Plate screw head chamfer"),
            }),
        );
        cutters.push(head);
    }
    cutters
}

/// The edges of the bottom outline Fusion chamfers: the straight ones about as long as the plate is
/// along Y, which a plate much wider than long leaves out along X. Points on them, for picks.
fn bottom_chamfer_edges(min: [f64; 2], max: [f64; 2], radius: f64, z: f64) -> Vec<[f64; 3]> {
    piece_chamfer_edges(min, max, [true; 4], radius, z)
}

/// `bottom_chamfer_edges` for an outline with only the `rounded` corners rounded, in the order of
/// `outer_corners`: a side is shorter by the radius at each rounded end.
fn piece_chamfer_edges(min: [f64; 2], max: [f64; 2], rounded: [bool; 4], radius: f64, z: f64) -> Vec<[f64; 3]> {
    let (width, length) = (max[0] - min[0], max[1] - min[1]);
    let near = |edge: f64| (edge - length).abs() <= BOTTOM_CHAMFER_LENGTH_TOLERANCE;
    let (mid_x, mid_y) = ((min[0] + max[0]) / 2.0, (min[1] + max[1]) / 2.0);
    let side = |full: f64, a: usize, b: usize| full - radius * (rounded[a] as u8 + rounded[b] as u8) as f64;
    let mut edges = vec![];
    for (straight, point) in [
        (side(length, 3, 0), [min[0], mid_y, z]),
        (side(length, 1, 2), [max[0], mid_y, z]),
        (side(width, 0, 1), [mid_x, min[1], z]),
        (side(width, 2, 3), [mid_x, max[1], z]),
    ] {
        if near(straight) {
            edges.push(point);
        }
    }
    edges
}

/// A box from `p0` to `p1` across, from `z_top` down by `depth`, as a new body.
fn block(plan: &mut Plan, scope: &str, name: &str, p0: [&Dim; 2], p1: [&Dim; 2], z_top: f64, depth: f64) -> Value {
    let sketch = format!("{scope} {name} sketch");
    plan.push(format!("{name} sketch"), "sketch.create", json!({"plane": "XY", "offset": format!("{} mm", format_number(z_top)), "name": sketch}));
    plan.push(
        format!("{name} outline"),
        "sketch.rectangle.two_point",
        json!({"p0": [p0[0].length_expr(), p0[1].length_expr()], "p1": [p1[0].length_expr(), p1[1].length_expr()]}),
    );
    plan.push(format!("{name} sketch finish"), "sketch.finish", json!({}));
    plan.push(
        name,
        "solid.extrude",
        json!({"sketch": sketch, "distance": format!("{} mm", format_number(depth)), "direction": "negative", "operation": "new", "name": format!("{scope} {name}"), "body_name": name}),
    );
    reply_ref(name, "/created_bodies/0")
}

/// The hollow under a skeletonized socket (Fusion's skeleton cutout): from the socket floor down
/// through the extra bottom, between the floor's straight edges and the cell centre, less a pad
/// around the holes in each corner. Made in the first corner, then mirrored to the others.
fn skeleton_cutout(plan: &mut Plan, scope: &str, input: &BaseplateInput, center: [&Dim; 2]) -> Value {
    let c = input.xy_clearance;
    // The socket floor's straight edges: the socket starts two clearances before the origin and
    // narrows by both chamfers.
    let edge = BIN_BASE_TOP_SECTION_HEIGHT + BIN_BASE_BOTTOM_SECTION_HEIGHT - c * 2.0;
    let hole = DIMENSION_SCREW_HOLES_OFFSET - c;
    let r = input.skeleton_pad_radius();
    let (floor, depth) = (-BIN_BASE_HEIGHT, input.extra_bottom_thickness);
    let start = Dim::length(edge);
    let cutout = block(plan, scope, "Skeleton cutout", [&start, &start], center, floor, depth);
    // The pad: two boxes and a disc around the hole, a little past the cutout so no face is shared.
    let (outside, past) = (Dim::length(edge - 1.0), 1.0);
    let (near, far) = (Dim::length(hole), Dim::length(hole + r));
    let pad_x = block(plan, scope, "Skeleton pad X", [&outside, &outside], [&far, &near], floor + past, depth + past * 2.0);
    let pad_y = block(plan, scope, "Skeleton pad Y", [&outside, &outside], [&near, &far], floor + past, depth + past * 2.0);
    let disc = cylinder(plan, scope, "Skeleton pad disc", [hole, hole], r, floor + past, -(depth + past * 2.0));
    plan.push("Skeleton cutout pad cut", "solid.combine", json!({"target": cutout, "tools": [pad_x, pad_y, disc], "operation": "cut", "name": format!("{scope} Skeleton cutout pad cut")}));
    plan.push(
        "Skeleton cutouts mirror X",
        "solid.mirror",
        json!({"bodies": [cutout], "plane": {"origin": [center[0].length_expr(), "0 mm", "0 mm"], "normal": [1, 0, 0]}, "name": format!("{scope} Skeleton cutouts mirror X")}),
    );
    let mirrored_x = reply_ref("Skeleton cutouts mirror X", "/created_bodies");
    plan.push(
        "Skeleton cutouts mirror Y",
        "solid.mirror",
        json!({"bodies": flatten_targets(vec![cutout.clone(), mirrored_x.clone()]), "plane": {"origin": ["0 mm", center[1].length_expr(), "0 mm"], "normal": [0, 1, 0]}, "name": format!("{scope} Skeleton cutouts mirror Y")}),
    );
    plan.push(
        "Skeleton cutouts join",
        "solid.combine",
        json!({"target": cutout, "tools": flatten_targets(vec![mirrored_x, reply_ref("Skeleton cutouts mirror Y", "/created_bodies")]), "operation": "join", "name": format!("{scope} Skeleton cutouts join")}),
    );
    cutout
}

/// A row of connection holes: a hole half a cell long at mid height, from a skeleton cutout's
/// straight edge outwards, under every cell along the row.
struct HoleRow<'a> {
    name: String,
    /// `YZ` for holes along X, `XZ` for holes along Y.
    plane: &'static str,
    /// Where the holes start, along their own axis.
    offset: Dim,
    /// The first hole's centre along the row.
    along: &'a Dim,
    count: u32,
    spacing: &'a Dim,
    length: Dim,
    /// Towards the plate's start (left or front) instead of its end.
    towards_start: bool,
}

fn hole_row(plan: &mut Plan, scope: &str, input: &BaseplateInput, row: &HoleRow) -> Vec<Value> {
    let name = row.name.as_str();
    let z = -(BIN_BASE_HEIGHT + input.grid_height()) / 2.0;
    let sketch = format!("{scope} {name} sketch");
    plan.push(format!("{name} sketch"), "sketch.create", json!({"plane": row.plane, "offset": row.offset.length_expr(), "name": sketch}));
    // On the YZ plane the sketch x runs along world Y, its y along world Z and its normal along
    // +X. On the XZ plane the sketch x runs along world X, its y along world -Z and its normal
    // along +Y.
    let sketch_y = Dim::length(if row.plane == "XZ" { -z } else { z });
    plan.push(
        format!("{name} circle"),
        "sketch.circle.center",
        json!({"center": [row.along.length_expr(), sketch_y.length_expr()], "radius": format!("{} mm", format_number(input.connection_hole_size / 2.0))}),
    );
    plan.push(format!("{name} sketch finish"), "sketch.finish", json!({}));
    let mut args = json!({"sketch": sketch, "distance": row.length.length_expr(), "operation": "new", "name": format!("{scope} {name}"), "body_name": name});
    if row.towards_start {
        args["direction"] = json!("negative");
    }
    plan.push(name, "solid.extrude", args);
    let hole = reply_ref(name, "/created_bodies/0");
    let mut holes = vec![hole.clone()];
    if row.count > 1 {
        let pattern = format!("{name}s pattern");
        let dir = if row.plane == "YZ" { [0, 1, 0] } else { [1, 0, 0] };
        plan.push(
            pattern.clone(),
            "solid.pattern.rectangular",
            json!({"bodies": [hole], "dir1": dir, "count1": row.count, "spacing1": row.spacing.length_expr(), "name": format!("{scope} {pattern}")}),
        );
        holes.push(reply_ref(&pattern, "/created_bodies"));
    }
    holes
}

/// The connection holes: along each outer side another plate can meet (one without padding or
/// half cells), and across every seam between pieces, reaching into the cells on both sides.
fn connection_holes(plan: &mut Plan, scope: &str, input: &BaseplateInput, shape: &PlateShape, w: &Dim, l: &Dim, center: [&Dim; 2]) -> Vec<Value> {
    let c = input.xy_clearance;
    let edge = BIN_BASE_TOP_SECTION_HEIGHT + BIN_BASE_BOTTOM_SECTION_HEIGHT - c * 2.0;
    let edge_dim = Dim::length(edge);
    let far = Dim::length(c * 2.0 + edge);
    let pad = shape.padding.clone().unwrap_or(Paddings { left: 0.0, top: 0.0, right: 0.0, bottom: 0.0 });
    let half = shape.half_cells;
    let (half_w, half_l) = (w / 2.0, l / 2.0);
    let along_x = |name: &str, offset: Dim, towards_start: bool| HoleRow { name: name.into(), plane: "YZ", offset, along: center[1], count: shape.rows, spacing: l, length: half_w.clone(), towards_start };
    let along_y = |name: &str, offset: Dim, towards_start: bool| HoleRow { name: name.into(), plane: "XZ", offset, along: center[0], count: shape.columns, spacing: w, length: half_l.clone(), towards_start };
    let mut rows = vec![];
    if !(half.left || pad.left > 0.0) {
        rows.push(along_x("Connection hole left", edge_dim.clone(), true));
    }
    if !(half.right || pad.right > 0.0) {
        rows.push(along_x("Connection hole right", &(w * shape.columns as f64) - &far, false));
    }
    if !(half.bottom || pad.bottom > 0.0) {
        rows.push(along_y("Connection hole bottom", edge_dim.clone(), true));
    }
    if !(half.top || pad.top > 0.0) {
        rows.push(along_y("Connection hole top", &(l * shape.rows as f64) - &far, false));
    }
    if let Some(pieces) = &shape.pieces {
        let mut columns: Vec<u32> = pieces.iter().map(|p| p.first_column).filter(|&f| f > 0).collect();
        let mut seam_rows: Vec<u32> = pieces.iter().map(|p| p.first_row).filter(|&f| f > 0).collect();
        columns.sort_unstable();
        columns.dedup();
        seam_rows.sort_unstable();
        seam_rows.dedup();
        for seam in columns {
            rows.push(along_x(&format!("Connection hole seam X{seam}"), &(w * seam as f64) + &edge_dim, true));
        }
        for seam in seam_rows {
            rows.push(along_y(&format!("Connection hole seam Y{seam}"), &(l * seam as f64) + &edge_dim, true));
        }
    }
    rows.iter().flat_map(|row| hole_row(plan, scope, input, row)).collect()
}

/// A plain socket cell, a box less a socket, `size` big, its cell starting the clearance before
/// `origin`: the half cells, which have no holes.
fn socket_cell(plan: &mut Plan, scope: &str, name: &str, input: &BaseplateInput, origin: [&Dim; 2], size: [&Dim; 2]) -> Value {
    let c = input.xy_clearance;
    let (clearance, grow) = (Dim::length(c), Dim::length(c * 2.0));
    let socket = foot_body(plan, &FootShape {
        scope,
        name: &format!("{name} socket"),
        x: &(origin[0] - &grow),
        y: &(origin[1] - &grow),
        width: &(size[0] + &grow),
        length: &(size[1] + &grow),
        z_top: None,
        radius: BIN_CORNER_FILLET_RADIUS + c,
        bottom_chamfer: true,
    });
    let (x0, y0) = (origin[0] - &clearance, origin[1] - &clearance);
    let grid_top = -input.vertical_clearance.max(0.0);
    let cell = block(plan, scope, &format!("{name} cell"), [&x0, &y0], [&(&x0 + size[0]), &(&y0 + size[1])], grid_top, input.grid_height() + grid_top);
    plan.push(format!("{name} cell cut"), "solid.combine", json!({"target": cell, "tools": [socket], "operation": "cut", "name": format!("{scope} {name} cell cut")}));
    cell
}

/// Rows of half cells along the sides that have them (`createHalfCellStrips`). Cells are halved
/// across the row only, so they line up with the whole cells; only the corners are halved both
/// ways.
fn half_cell_strips(plan: &mut Plan, scope: &str, input: &BaseplateInput, shape: &PlateShape, w: &Dim, l: &Dim) -> Vec<Value> {
    let h = shape.half_cells;
    let (half_w, half_l) = (w / 2.0, l / 2.0);
    let zero = Dim::length(0.0);
    let (left, right) = (Dim::length(0.0) - half_w.clone(), w * shape.columns as f64);
    let (bottom, top) = (Dim::length(0.0) - half_l.clone(), l * shape.rows as f64);
    let strips: [(bool, &str, [&Dim; 2], [&Dim; 2], u32, u32); 8] = [
        (h.left, "Half cells left", [&left, &zero], [&half_w, l], 1, shape.rows),
        (h.right, "Half cells right", [&right, &zero], [&half_w, l], 1, shape.rows),
        (h.bottom, "Half cells bottom", [&zero, &bottom], [w, &half_l], shape.columns, 1),
        (h.top, "Half cells top", [&zero, &top], [w, &half_l], shape.columns, 1),
        (h.left && h.bottom, "Half cell bottom left", [&left, &bottom], [&half_w, &half_l], 1, 1),
        (h.right && h.bottom, "Half cell bottom right", [&right, &bottom], [&half_w, &half_l], 1, 1),
        (h.left && h.top, "Half cell top left", [&left, &top], [&half_w, &half_l], 1, 1),
        (h.right && h.top, "Half cell top right", [&right, &top], [&half_w, &half_l], 1, 1),
    ];
    let mut bodies = vec![];
    for (on, name, origin, size, count_x, count_y) in strips {
        if !on {
            continue;
        }
        let cell = socket_cell(plan, scope, name, input, origin, size);
        bodies.push(cell.clone());
        if count_x * count_y > 1 {
            let pattern = format!("{name} pattern");
            plan.push(
                pattern.clone(),
                "solid.pattern.rectangular",
                json!({"bodies": [cell], "dir1": [1, 0, 0], "count1": count_x, "spacing1": size[0].length_expr(), "dir2": [0, 1, 0], "count2": count_y, "spacing2": size[1].length_expr(), "name": format!("{scope} {pattern}")}),
            );
            bodies.push(reply_ref(&pattern, "/created_bodies"));
        }
    }
    bodies
}

/// The corners of a piece's outline (min x, min y, max x, max y) that are corners of the whole
/// plate, in the order the outline draws them: (min, min), (max, min), (max, max), (min, max).
/// Only those are rounded: the pieces meet square at the seams, so the joined plate has no hole
/// where four pieces meet and no notch where a seam reaches the edge. Fusion rounds every corner
/// of every piece.
fn outer_corners(outline: [f64; 4], plate: [f64; 4]) -> [bool; 4] {
    let on = |i: usize| (outline[i] - plate[i]).abs() < 1e-9;
    [on(0) && on(1), on(2) && on(1), on(2) && on(3), on(0) && on(3)]
}

/// Cuts everything outside the rectangles (min x, min y, max x, max y) off the plate in one cut,
/// which splits it into a body per rectangle. A rectangle's corners on the plate's outline are
/// rounded to `radius`, the ones at the seams stay square.
fn cut_into_pieces(plan: &mut Plan, scope: &str, name: &str, outlines: &[[Dim; 4]], radius: f64, plate: &Value) {
    let sketch = format!("{scope} {name} sketch");
    plan.push(format!("{name} sketch"), "sketch.create", json!({"plane": "XY", "name": sketch}));
    let min = |i: usize| outlines.iter().map(|o| o[i].value).fold(f64::INFINITY, f64::min);
    let max = |i: usize| outlines.iter().map(|o| o[i].value).fold(f64::NEG_INFINITY, f64::max);
    let (x0, y0, x1, y1) = (min(0), min(1), max(2), max(3));
    let mut corners = vec![];
    for (i, [px0, py0, px1, py1]) in outlines.iter().enumerate() {
        let lines = format!("{name} outline {}", i + 1);
        let points = [[px0, py0], [px1, py0], [px1, py1], [px0, py1]].map(|[x, y]| json!([x.length_expr(), y.length_expr()]));
        plan.push(lines.clone(), "sketch.line", json!({"points": points, "closed": true}));
        // Corner k joins line k - 1 (into it) and line k (out of it).
        let outer = outer_corners([px0.value, py0.value, px1.value, py1.value], [x0, y0, x1, y1]);
        for k in (0..4).filter(|&k| outer[k]) {
            corners.push(json!({"a": reply_ref(&lines, &format!("/created/curves/{}", (k + 3) % 4)), "b": reply_ref(&lines, &format!("/created/curves/{k}"))}));
        }
    }
    if !corners.is_empty() {
        plan.push(format!("{name} outer corners"), "sketch.fillet", json!({"points": corners, "radius": format!("{} mm", format_number(radius))}));
    }
    let margin = (x1 - x0).max(y1 - y0);
    plan.push(
        format!("{name} frame"),
        "sketch.rectangle.two_point",
        json!({"p0": [Dim::length(x0 - margin).length_expr(), Dim::length(y0 - margin).length_expr()], "p1": [Dim::length(x1 + margin).length_expr(), Dim::length(y1 + margin).length_expr()]}),
    );
    plan.push(format!("{name} sketch finish"), "sketch.finish", json!({}));
    plan.push(
        name,
        "solid.extrude",
        json!({
            "sketch": sketch, "profiles": [{"point": [x0 - margin / 2.0, (y0 + y1) / 2.0]}],
            "distance": "1000 mm", "direction": "symmetric", "operation": "cut", "targets": [plate], "name": format!("{scope} {name}"),
        }),
    );
}

/// Trims the plate to a floor that is not a rectangle: the floor face extruded into a prism, moved
/// from the floor to the plate (by `offset`, the plate's move onto the floor), taken out of a box
/// round the plate, and that box cut from the plate grown by the clearance, so the plate stops the
/// clearance short of the floor's edges.
#[allow(clippy::too_many_arguments)]
fn trim_to_floor(plan: &mut Plan, scope: &str, plate: &Value, floor: &FloorOutline, offset: [f64; 3], extent: [f64; 4], grid_top: f64, grid_height: f64, c: f64) {
    let mm = |v: f64| format!("{} mm", format_number((v * 1e6).round() / 1e6));
    plan.push(
        "Floor prism",
        "solid.extrude",
        json!({"face": floor.point, "face_body": floor.body, "distance": mm(grid_height + 12.0), "direction": "positive", "operation": "new", "name": format!("{scope} Floor prism"), "body_name": "Floor prism"}),
    );
    let prism = reply_ref("Floor prism", "/created_bodies/0");
    plan.push("Floor prism move", "solid.move", json!({"bodies": [prism.clone()], "translate": [mm(-offset[0]), mm(-offset[1]), mm(-offset[2] - 1.0)], "name": format!("{scope} Floor prism move")}));
    let margin = 10.0;
    let p0 = [&Dim::length(extent[0] - margin), &Dim::length(extent[1] - margin)];
    let p1 = [&Dim::length(extent[2] + margin), &Dim::length(extent[3] + margin)];
    let around = block(plan, scope, "Off floor", p0, p1, grid_top + 0.5, grid_height + grid_top + 1.0);
    plan.push("Off floor cut", "solid.combine", json!({"target": around, "tools": [prism], "operation": "cut", "name": format!("{scope} Off floor cut")}));
    // A hair over the clearance: on the floor's straight sides the cut then misses the plate's
    // edge, the clearance short of the floor already, instead of meeting it face to face.
    plan.push("Floor trim", "solid.combine", json!({"target": plate, "tools": [around], "operation": "cut", "offset": mm(c + 0.001), "name": format!("{scope} Floor trim")}));
}

/// A fill plate's outline before it is moved and cut: min x, min y, max x, max y, and each cell's
/// rectangle by (column, row). The plan builds the same.
pub fn fill_cells(input: &BaseplateInput) -> Result<([f64; 4], Vec<((u32, u32), [f64; 4])>), PlanError> {
    let shape = input.shape()?;
    let (w, l, c) = (input.base_width, input.base_length, input.xy_clearance);
    let p = shape.padding.clone().unwrap_or(Paddings { left: 0.0, top: 0.0, right: 0.0, bottom: 0.0 });
    let h = shape.half_cells;
    let edge = shape.edge_clearance;
    let min_x = if h.left { -c - w / 2.0 + edge } else { edge - c } - p.left;
    let min_y = if h.bottom { -c - l / 2.0 + edge } else { edge - c } - p.bottom;
    let max_x = w * shape.columns as f64 - c + if h.right { w / 2.0 } else { 0.0 } - edge + p.right;
    let max_y = l * shape.rows as f64 - c + if h.top { l / 2.0 } else { 0.0 } - edge + p.top;
    let cells = (0..shape.rows)
        .flat_map(|r| (0..shape.columns).map(move |col| ((col, r), [w * col as f64 - c, l * r as f64 - c, w * (col + 1) as f64 - c, l * (r + 1) as f64 - c])))
        .collect();
    Ok(([min_x, min_y, max_x, max_y], cells))
}

/// The rename of the piece around `at` (`args`: `bodies`, the bodies `inspect.measure` lists,
/// `at` and `name`): the cut leaves its bodies in any order, so each piece is the body whose
/// bounding box holds its outline's centre.
pub fn rename_piece_at(args: &Value) -> Result<Value, String> {
    let at = args["at"].as_array().ok_or("no point")?;
    let (x, y) = (at[0].as_f64().ok_or("no x")?, at[1].as_f64().ok_or("no y")?);
    let bodies = args["bodies"].as_array().ok_or("no bodies")?;
    let inside = |b: &&Value| {
        let (min, max) = (&b["bbox"]["min"], &b["bbox"]["max"]);
        let between = |v: f64, i: usize| min[i].as_f64().is_some_and(|lo| lo < v) && max[i].as_f64().is_some_and(|hi| v < hi);
        between(x, 0) && between(y, 1)
    };
    let found: Vec<&Value> = bodies.iter().filter(inside).collect();
    match found.as_slice() {
        [body] => Ok(json!({"bodies": [body["name"].clone()], "name": args["name"].clone()})),
        _ => Err(format!("expected one piece around ({x:.2}, {y:.2}), found {}", found.len())),
    }
}

pub fn plan_baseplate(input: &BaseplateInput, existing: &[String]) -> BaseplatePlan {
    let shape = input.shape().expect("the input was checked when parsed");
    let prefix = next_free_prefix(BASEPLATE_BASE_NAME, &BASEPLATE_OWN_NAMES, existing);
    let scope = prefix.as_str();
    // A rectangle in grid units records its size; a custom shape's size comes with its shape text.
    let cells = (input.sizing == Sizing::GridUnits && !input.has_custom_shape).then_some((input.plate_width, input.plate_length));
    let (parameters, dims) = baseplate_parameters(&prefix, input.base_width, input.base_length, cells, shape.padding.as_ref());
    let mut plan = Plan::default();
    parameters.add_to(&mut plan);
    plan.anchor = Some(dims.base_width.expression.clone());
    let name = shape.name.clone();
    // The component is named for the plate's size; its bodies keep Fusion's names.
    plan.push("component", "component.create", json!({"name": component_name(input, &shape), "parent": 0}));

    let (w, l) = (&dims.base_width, &dims.base_length);
    let c = input.xy_clearance;
    let clearance = Dim::length(c);
    // The cell centre of the first cell, where the corners of the skeleton cutout meet.
    let center_x = &(w / 2.0) - &clearance;
    let center_y = &(l / 2.0) - &clearance;

    // The socket: a bin foot grown by the clearance all round, its top on the XY plane.
    let grow = Dim::length(c * 2.0);
    let socket_start = Dim::length(-c * 2.0);
    let socket = foot_body(&mut plan, &FootShape {
        scope,
        name: "Socket",
        x: &socket_start,
        y: &socket_start,
        width: &(w + &grow),
        length: &(l + &grow),
        z_top: None,
        radius: BIN_CORNER_FILLET_RADIUS + c,
        bottom_chamfer: true,
    });
    let mut socket_tools = vec![];
    if input.plate_type == PlateType::Skeletonized {
        socket_tools.push(skeleton_cutout(&mut plan, scope, input, [&center_x, &center_y]));
    }
    if input.has_extended_bottom() {
        let cutters = hole_cutters(&mut plan, scope, input);
        if !cutters.is_empty() {
            let offset = Dim::length(DIMENSION_SCREW_HOLES_OFFSET * 2.0);
            plan.push(
                "Plate holes pattern",
                "solid.pattern.rectangular",
                json!({
                    "bodies": cutters, "dir1": [1, 0, 0], "count1": 2, "spacing1": (w - &offset).length_expr(),
                    "dir2": [0, 1, 0], "count2": 2, "spacing2": (l - &offset).length_expr(), "name": format!("{scope} Plate holes pattern"),
                }),
            );
            socket_tools.extend(cutters);
            socket_tools.push(reply_ref("Plate holes pattern", "/created_bodies"));
        }
    }
    if !socket_tools.is_empty() {
        plan.push(
            "Socket bottom cutouts join",
            "solid.combine",
            json!({"target": socket, "tools": flatten_targets(socket_tools), "operation": "join", "name": format!("{scope} Socket bottom cutouts join")}),
        );
    }

    // One cell, from the top clearance down to the plate bottom, cut by the socket.
    let grid_height = input.grid_height();
    let grid_top = -input.vertical_clearance.max(0.0);
    let cell_start = Dim::length(-c);
    let plate = block(&mut plan, scope, "Socket cell", [&cell_start, &cell_start], [&(w - &clearance), &(l - &clearance)], grid_top, grid_height + grid_top);
    plan.push("Socket cell cut", "solid.combine", json!({"target": plate, "tools": [socket], "operation": "cut", "name": format!("{scope} Socket cell cut")}));
    // A plate that follows its size parameters: one pattern of the cell, joined, counted by them.
    // Neighbouring cells share a face, so the pattern joins them into one body at any count.
    let follows = match (&dims.width_u, &dims.length_u) {
        (Some(x), Some(y)) if input.follows_size() && shape.pieces.is_none() && shape.cells.is_none() && shape.half_cells == HalfCells::default() => Some((x.clone(), y.clone())),
        _ => None,
    };
    if let Some((count_x, count_y)) = &follows {
        plan.push(
            "Socket cell grid",
            "solid.pattern.rectangular",
            json!({
                "bodies": [plate], "dir1": [1, 0, 0], "count1": count_x.number_expr(), "spacing1": w.length_expr(),
                "dir2": [0, 1, 0], "count2": count_y.number_expr(), "spacing2": l.length_expr(), "join": true, "name": format!("{scope} Socket cell grid"),
            }),
        );
    } else if shape.columns > 1 && shape.rows > 1 && shape.columns * shape.rows > LARGE_GRID {
        // A large grid joins faster a row at a time: one row of cells, then the rows.
        plan.push(
            "Socket cell row",
            "solid.pattern.rectangular",
            json!({"bodies": [plate], "dir1": [1, 0, 0], "count1": shape.columns, "spacing1": w.length_expr(), "name": format!("{scope} Socket cell row")}),
        );
        plan.push(
            "Socket cell row join",
            "solid.combine",
            json!({"target": plate, "tools": flatten_targets(vec![reply_ref("Socket cell row", "/created_bodies")]), "operation": "join", "name": format!("{scope} Socket cell row join")}),
        );
        plan.push(
            "Socket cell rows",
            "solid.pattern.rectangular",
            json!({"bodies": [plate], "dir1": [0, 1, 0], "count1": shape.rows, "spacing1": l.length_expr(), "name": format!("{scope} Socket cell rows")}),
        );
        plan.push(
            "Socket cells join",
            "solid.combine",
            json!({"target": plate, "tools": flatten_targets(vec![reply_ref("Socket cell rows", "/created_bodies")]), "operation": "join", "name": format!("{scope} Socket cells join")}),
        );
    } else if shape.columns * shape.rows > 1 {
        plan.push(
            "Socket cell grid",
            "solid.pattern.rectangular",
            json!({
                "bodies": [plate], "dir1": [1, 0, 0], "count1": shape.columns, "spacing1": w.length_expr(),
                "dir2": [0, 1, 0], "count2": shape.rows, "spacing2": l.length_expr(), "name": format!("{scope} Socket cell grid"),
            }),
        );
        plan.push(
            "Socket cells join",
            "solid.combine",
            json!({"target": plate, "tools": flatten_targets(vec![reply_ref("Socket cell grid", "/created_bodies")]), "operation": "join", "name": format!("{scope} Socket cells join")}),
        );
    }
    let halves = half_cell_strips(&mut plan, scope, input, &shape, w, l);
    if !halves.is_empty() {
        plan.push("Half cells join", "solid.combine", json!({"target": plate, "tools": flatten_targets(halves), "operation": "join", "name": format!("{scope} Half cells join")}));
    }

    // Padding past the cells; the plate edge is the edge clearance short of the outer cell borders
    // (half cells included) before it.
    let h = shape.half_cells;
    let edge = Dim::length(shape.edge_clearance);
    let cells_min_x = if h.left { &Dim::length(-c) - &(w / 2.0) } else { Dim::length(-c) };
    let cells_min_y = if h.bottom { &Dim::length(-c) - &(l / 2.0) } else { Dim::length(-c) };
    let span = |unit: &Dim, cells: u32, count: Option<&Dim>| match count {
        Some(count) => unit * count,
        None => unit * cells as f64,
    };
    let cells_max_x = &span(w, shape.columns, follows.as_ref().map(|f| &f.0)) - &clearance;
    let cells_max_x = if h.right { &cells_max_x + &(w / 2.0) } else { cells_max_x };
    let cells_max_y = &span(l, shape.rows, follows.as_ref().map(|f| &f.1)) - &clearance;
    let cells_max_y = if h.top { &cells_max_y + &(l / 2.0) } else { cells_max_y };
    // A side without padding has a plain 0, never a parameter, and is left out of the expression.
    let low = |at: &Dim, padding: &Dim| {
        let at = if at.value == -c { Dim::length(shape.edge_clearance - c) } else { at + &edge };
        if padding.value == 0.0 { at } else { &at - padding }
    };
    let high = |at: Dim, padding: &Dim| if padding.value == 0.0 { at } else { &at + padding };
    let (min_x, min_y) = (low(&cells_min_x, &dims.padding_left), low(&cells_min_y, &dims.padding_bottom));
    let max_x = high(&cells_max_x - &edge, &dims.padding_right);
    let max_y = high(&cells_max_y - &edge, &dims.padding_top);
    let strips = [
        ("Padding left", [&min_x, &min_y], [&cells_min_x, &max_y]),
        ("Padding right", [&cells_max_x, &min_y], [&max_x, &max_y]),
        ("Padding bottom", [&cells_min_x, &min_y], [&cells_max_x, &cells_min_y]),
        ("Padding top", [&cells_min_x, &cells_max_y], [&cells_max_x, &max_y]),
    ];
    let mut padding = vec![];
    for (strip, p0, p1) in strips {
        if p1[0].value - p0[0].value > MIN_STRIP && p1[1].value - p0[1].value > MIN_STRIP {
            padding.push(block(&mut plan, scope, strip, p0, p1, grid_top, grid_height + grid_top));
        }
    }
    if !padding.is_empty() {
        plan.push("Padding join", "solid.combine", json!({"target": plate, "tools": padding, "operation": "join", "name": format!("{scope} Padding join")}));
    }

    // On a floor that is not a rectangle, the sockets of the cells off the floor are filled.
    let outline = input.floor_outline.as_ref().filter(|_| shape.pieces.is_some());
    if let Some(floor) = outline {
        let mut fills = vec![];
        for row in 0..shape.rows {
            for column in 0..shape.columns {
                if floor.kept.contains(&(column, row)) {
                    continue;
                }
                let p0 = [&(&(w * column as f64) - &clearance), &(&(l * row as f64) - &clearance)];
                let p1 = [&(&(w * (column + 1) as f64) - &clearance), &(&(l * (row + 1) as f64) - &clearance)];
                fills.push(block(&mut plan, scope, &format!("Off floor cell {}-{}", column + 1, row + 1), p0, p1, grid_top, grid_height + grid_top));
            }
        }
        if !fills.is_empty() {
            plan.push("Off floor cells join", "solid.combine", json!({"target": plate, "tools": fills, "operation": "join", "name": format!("{scope} Off floor cells join")}));
        }
    }

    // Holes go in before the plate is cut into pieces: a combine cuts one body only.
    if input.has_cut_connection_holes() {
        let holes = connection_holes(&mut plan, scope, input, &shape, w, l, [&center_x, &center_y]);
        if !holes.is_empty() {
            plan.push("Connection holes cut", "solid.combine", json!({"target": plate, "tools": flatten_targets(holes), "operation": "cut", "name": format!("{scope} Connection holes cut")}));
        }
    }

    let radius = BIN_CORNER_FILLET_RADIUS - c;
    let Some(pieces) = &shape.pieces else {
        let edges = match &shape.cells {
            None => {
                cut_outside_rounded_rectangle_at(&mut plan, scope, "Plate outline trim", [&min_x, &min_y, &max_x, &max_y], radius, vec![plate.clone()]);
                bottom_chamfer_edges([min_x.value, min_y.value], [max_x.value, max_y.value], radius, -grid_height)
            }
            Some(cells) => {
                // Outer corners as round as a plain plate's; inner ones keep the edge clearance
                // twice over to a plate filling the notch.
                let outline = ShapeOutline::new(cells.clone(), w.clone(), l.clone(), c, Default::default());
                let inner = radius + 2.0 * shape.edge_clearance;
                outline.trim_with(&mut plan, scope, "Plate outline trim", json!([plate.clone()]), shape.edge_clearance, radius, inner);
                outline.side_points(shape.edge_clearance).into_iter().map(|[x, y]| [x, y, -grid_height]).collect()
            }
        };
        if !edges.is_empty() {
            let picks: Vec<Value> = edges.into_iter().map(pick).collect();
            plan.push(
                "Plate bottom chamfer",
                "solid.chamfer",
                json!({"edges": picks, "body": plate, "distance": format!("{} mm", format_number(BOTTOM_CHAMFER)), "name": format!("{scope} Plate bottom chamfer")}),
            );
        }
        plan.push("body rename", "body.rename", json!({"bodies": [plate], "name": name}));
        let spot = place(&mut plan, scope, input, &shape, [min_x.value, min_y.value, max_x.value, max_y.value], w, l, vec![reply_ref("body rename", "/name")]);
        return BaseplatePlan { prefix, plan, spot };
    };

    // A fill: cut into its pieces in place, each the seam clearance short of the cell borders on
    // the seams between them.
    let seam = Dim::length(input.plate_edge_clearance);
    let range = |first: u32, count: u32, total: u32, unit: &Dim, low: &Dim, high: &Dim| -> (Dim, Dim) {
        let start = if first == 0 { low.clone() } else { &(&(unit * first as f64) - &clearance) + &seam };
        let end = if first + count == total { high.clone() } else { &(&(unit * (first + count) as f64) - &clearance) - &seam };
        (start, end)
    };
    let outlines: Vec<[Dim; 4]> = pieces
        .iter()
        .map(|p| {
            let (x0, x1) = range(p.first_column, p.columns, shape.columns, w, &min_x, &max_x);
            let (y0, y1) = range(p.first_row, p.rows, shape.rows, l, &min_y, &max_y);
            [x0, y0, x1, y1]
        })
        .collect();
    if let (Some(floor), Some([fx, fy, fz])) = (outline, input.floor) {
        trim_to_floor(&mut plan, scope, &plate, floor, [fx - min_x.value, fy - min_y.value, fz + grid_height], [min_x.value, min_y.value, max_x.value, max_y.value], grid_top, grid_height, c);
    }
    // On such a floor, a piece with no cell on it is not made, and the others are found by a cell
    // that is.
    let kept_cell = |p: &Piece| -> Option<(u32, u32)> {
        let cells = (p.first_row..p.first_row + p.rows).flat_map(|r| (p.first_column..p.first_column + p.columns).map(move |c| (c, r)));
        match outline {
            Some(floor) => cells.into_iter().find(|cell| floor.kept.contains(cell)),
            None => cells.into_iter().next(),
        }
    };
    let (pieces, outlines): (Vec<Piece>, Vec<[Dim; 4]>) = pieces.iter().cloned().zip(outlines).filter(|(p, _)| kept_cell(p).is_some()).unzip();
    let pieces = &pieces;
    // The cut names its new bodies after the plate. Named "Socket cell", they would take the names
    // of the cells the join used up, and renaming them would rename those references too.
    plan.push("plate rename", "body.rename", json!({"bodies": [plate], "name": name}));
    cut_into_pieces(&mut plan, scope, "Plate pieces cut", &outlines, radius, &reply_ref("plate rename", "/name"));
    let plate_extent = [min_x.value, min_y.value, max_x.value, max_y.value];
    let picks: Vec<Value> = outlines
        .iter()
        .flat_map(|[x0, y0, x1, y1]| {
            let rounded = outer_corners([x0.value, y0.value, x1.value, y1.value], plate_extent);
            piece_chamfer_edges([x0.value, y0.value], [x1.value, y1.value], rounded, radius, -grid_height)
        })
        .map(pick)
        .collect();
    // A plate trimmed to a floor keeps a square bottom edge: its outline follows the floor.
    if !picks.is_empty() && outline.is_none() {
        plan.push("Plate bottom chamfer", "solid.chamfer", json!({"edges": picks, "distance": format!("{} mm", format_number(BOTTOM_CHAMFER)), "name": format!("{scope} Plate bottom chamfer")}));
    }
    // The pieces are the bodies the cut changed and made: its `bodies` lists every body of the
    // design, a drawer under the plate included.
    let pieces_cut = json!([{"$splice": reply_ref("Plate pieces cut", "/changed_bodies")}, {"$splice": reply_ref("Plate pieces cut", "/created_bodies")}]);
    plan.push("pieces measure", "inspect.measure", json!({"bodies": pieces_cut}));
    let mut renamed = vec![];
    for (piece, [x0, y0, x1, y1]) in pieces.iter().zip(&outlines) {
        let at = match (outline, kept_cell(piece)) {
            (Some(_), Some((column, row))) => [w.value * (column as f64 + 0.5) - c, l.value * (row as f64 + 0.5) - c],
            _ => [(x0.value + x1.value) / 2.0, (y0.value + y1.value) / 2.0],
        };
        let step = format!("piece {}-{} rename", piece.column + 1, piece.row + 1);
        plan.push_computed(step.clone(), "body.rename", json!({"bodies": reply_ref("pieces measure", "/bodies"), "at": at, "name": piece.name}), rename_piece_at);
        renamed.push(reply_ref(&step, "/name"));
    }
    if input.has_dovetails {
        let cells: Vec<PieceCells> = pieces.iter().map(|p| (p.column, p.row, p.first_column, p.columns, p.first_row, p.rows)).collect();
        let seams = match outline {
            Some(floor) => super::dovetail::split_seams(&seams(&cells), &floor.kept),
            None => seams(&cells),
        };
        dovetails(&mut plan, scope, &seams, &renamed, w, l, c, input.dovetail_clearance, -grid_height);
    }
    for (piece, step) in pieces.iter().zip(&renamed) {
        let step = step["$reply"].as_str().unwrap_or_default().to_string();
        // A preview spreads the pieces apart, so they can be told apart.
        if input.is_preview && (piece.column > 0 || piece.row > 0) {
            let gap = |n: usize| format!("{} mm", format_number(PREVIEW_PIECE_GAP * n as f64));
            plan.push(
                format!("piece {}-{} spread", piece.column + 1, piece.row + 1),
                "solid.move",
                json!({"bodies": [reply_ref(&step, "/name")], "translate": [gap(piece.column), gap(piece.row), "0 mm"], "name": format!("{scope} Piece {}-{} spread", piece.column + 1, piece.row + 1)}),
            );
        }
    }
    let extent = [min_x.value, min_y.value, max_x.value, max_y.value];
    let spot = place(&mut plan, scope, input, &shape, extent, w, l, renamed);
    if input.has_layout_sheet && !input.is_preview {
        // Where place() moved the plate to.
        let offset = match (input.floor, spot) {
            (Some([x, y, _]), _) => [x - extent[0], y - extent[1]],
            (None, Some((x, y))) => [input.base_width * x as f64, input.base_length * y as f64],
            (None, None) => [0.0, 0.0],
        };
        let labels: Vec<SheetLabel> = pieces
            .iter()
            .zip(&outlines)
            .map(|(piece, [x0, y0, x1, y1])| SheetLabel {
                at: [(x0.value + x1.value) / 2.0 + offset[0], (y0.value + y1.value) / 2.0 + offset[1]],
                name: format!("{}-{}", piece.column + 1, piece.row + 1),
                size: format!("{} x {}", format_number(((x1.value - x0.value) * 10.0).round() / 10.0), format_number(((y1.value - y0.value) * 10.0).round() / 10.0)),
            })
            .collect();
        layout_sheet(&mut plan, &component_name(input, &shape), &labels, input.base_width.min(input.base_length));
    }
    BaseplatePlan { prefix, plan, spot }
}

/// A piece's label on the layout sheet: where its middle is in the model, its name and size.
struct SheetLabel {
    at: [f64; 2],
    name: String,
    size: String,
}

/// Adds the layout sheet: an A3 drawing of the design from above, with each piece's name (its
/// column and row, as in its body's name) and size in mm on it, so the pieces can be laid in the
/// drawer in order. The view's scale and middle come from its replies.
fn layout_sheet(plan: &mut Plan, component: &str, labels: &[SheetLabel], cell: f64) {
    plan.push(
        "layout sheet",
        "drawing.create",
        json!({"name": format!("{component} layout"), "template": "iso-a3-part", "first_sheet_paper": {"size": {"standard": "a3"}, "orientation": "landscape"}}),
    );
    let sheet = reply_ref("layout sheet", "/sheets/0/id");
    plan.push("layout view", "drawing.view.base", json!({"sheet": sheet, "view": "top", "visual_style": "shaded"}));
    plan.push("layout view extents", "drawing.view.inspect", json!({"view": reply_ref("layout view", "/view")}));
    let view = |plan: &mut Plan, step: String, at: [f64; 2], content: &str, size: f64, lift: f64| {
        plan.push_computed(
            step,
            "drawing.note.add",
            json!({
                "view": reply_ref("layout view", "/view"),
                "scale": reply_ref("layout view", "/scale/factor"),
                "extents": reply_ref("layout view extents", "/extents"),
                "at": at, "content": content, "size": size, "lift": lift, "cell": cell,
            }),
            layout_note,
        );
    };
    for l in labels {
        view(plan, format!("layout name {}", l.name), l.at, &l.name, 0.35, 0.12);
        view(plan, format!("layout size {}", l.name), l.at, &l.size, 0.13, -0.25);
    }
    plan.push_computed(
        "layout title",
        "drawing.note.add",
        json!({
            "sheet": sheet,
            "boundary": reply_ref("layout view", "/boundary_mm"),
            "content": format!("{component}: {} pieces. Each piece shows its column and row, as in its name, and its size in mm, without the dovetails.", labels.len()),
        }),
        layout_title,
    );
    plan.push("layout close", "drawing.close", json!({}));
}

fn number(v: &Value) -> Result<f64, String> {
    v.as_f64().ok_or_else(|| format!("expected a number, got {v}"))
}

/// A piece label's note: its model point moved to paper, from the view's middle, and its text
/// as tall as a share (`size`) of a cell on paper, `lift` cells above the point.
pub fn layout_note(args: &Value) -> Result<Value, String> {
    let scale = number(&args["scale"])?;
    let e = &args["extents"];
    let middle = [(number(&e["min"][0])? + number(&e["max"][0])?) / 2.0, (number(&e["min"][1])? + number(&e["max"][1])?) / 2.0];
    let cell = number(&args["cell"])? * scale;
    let at = [(number(&args["at"][0])? - middle[0]) * scale, (number(&args["at"][1])? - middle[1]) * scale + cell * number(&args["lift"])?];
    let content = args["content"].as_str().unwrap_or_default();
    // A size text keeps to the cell's width.
    let mut cap = cell * number(&args["size"])?;
    if number(&args["lift"])? < 0.0 {
        cap = cap.min(cell * 0.65 / (0.6 * content.chars().count().max(1) as f64));
    }
    let round = |v: f64| (v * 1e4).round() / 1e4;
    Ok(json!({"anchor": {"view": args["view"]}, "at": [round(at[0]), round(at[1])], "content": content, "cap_mm": round(cap.clamp(1.8, 10.0)), "align": "centre"}))
}

/// The sheet's caption, centred under the view.
pub fn layout_title(args: &Value) -> Result<Value, String> {
    let b = &args["boundary"];
    let x = (number(&b["min"][0])? + number(&b["max"][0])?) / 2.0;
    let y = (number(&b["min"][1])? - 8.0).max(6.0);
    Ok(json!({"anchor": {"sheet": args["sheet"]}, "at": [x, y], "content": args["content"], "cap_mm": 3.5, "align": "centre"}))
}

/// Moves the plate's bodies to the free grid spot nearest the origin, clear of the other
/// baseplates (or to the spot of the plate it builds again), adds the joint origins, then ends
/// the plan. Returns the grid offset.
#[allow(clippy::too_many_arguments)]
fn place(plan: &mut Plan, scope: &str, input: &BaseplateInput, shape: &PlateShape, extent: [f64; 4], w: &Dim, l: &Dim, bodies: Vec<Value>) -> Option<(i64, i64)> {
    // On a drawer floor: the area's corner on the floor's, the plate bottom on the floor.
    if let Some([x, y, z]) = input.floor {
        let lift = z + input.grid_height();
        let offset = [Dim::length(x - extent[0]), Dim::length(y - extent[1])];
        plan.push(
            "placement",
            "solid.move",
            json!({"bodies": bodies, "translate": [offset[0].length_expr(), offset[1].length_expr(), format!("{} mm", format_number(lift))], "name": format!("{scope} Baseplate on the floor")}),
        );
        if input.has_joint_origins && !input.is_preview {
            let spans = |n: u32| (0..n).map(|i| (i as f64, 1.0)).collect::<Vec<_>>();
            let mut centers = joint_centers(&spans(shape.columns), &spans(shape.rows), w, l, input.xy_clearance, Some(&offset));
            if let Some(floor) = &input.floor_outline {
                centers.retain(|(c, r, _, _)| floor.kept.contains(&(*c as u32, *r as u32)));
            }
            joint_origins_at(plan, scope, "Socket joint origin", &centers, lift);
        }
        finish(plan, input, shape);
        return None;
    }
    let (x, y) = input.spot.unwrap_or_else(|| find_placement(extent, &input.occupied, input.base_width, input.base_length));
    let offset = ((x, y) != (0, 0)).then(|| [w * x as f64, l * y as f64]);
    if let Some([dx, dy]) = &offset {
        plan.push(
            "placement",
            "solid.move",
            json!({"bodies": bodies, "translate": [dx.length_expr(), dy.length_expr(), "0 mm"], "name": format!("{scope} Baseplate placement")}),
        );
    }
    // Whole cells only: half cells take no bin foot of their own. A preview goes without them.
    if input.has_joint_origins && !input.is_preview {
        let spans = |n: u32| (0..n).map(|i| (i as f64, 1.0)).collect::<Vec<_>>();
        let mut centers = joint_centers(&spans(shape.columns), &spans(shape.rows), w, l, input.xy_clearance, offset.as_ref());
        if let Some(cells) = &shape.cells {
            centers.retain(|(c, r, _, _)| cells.contains(&(*c as i64, *r as i64)));
        }
        joint_origins(plan, scope, "Socket joint origin", &centers);
    }
    finish(plan, input, shape);
    Some((x, y))
}

/// Ends a plate's plan: its features in one folder of the history, named like the component.
fn finish(plan: &mut Plan, input: &BaseplateInput, shape: &PlateShape) {
    plan.group_features(&component_name(input, shape));
    plan.push("activate root", "component.activate", json!({"component": 0}));
    plan.push("view fit", "view.fit", json!({}));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field_of(err: PlanError) -> String {
        match err {
            PlanError::InvalidInput { field, .. } => field,
            other => panic!("expected invalid input, got {other:?}"),
        }
    }

    fn plan_for(params: Value) -> Plan {
        plan_baseplate(&BaseplateInput::parse(&params).unwrap(), &[]).plan
    }

    fn step<'a>(plan: &'a Plan, name: &str) -> &'a super::super::Step {
        plan.steps.iter().find(|s| s.name == name).unwrap_or_else(|| panic!("no step {name}"))
    }

    #[test]
    fn a_fill_comes_with_a_layout_sheet_of_its_pieces() {
        let fill = plan_for(json!({"sizingMode": "Fill area", "areaWidth": 400, "areaLength": 300, "bedWidth": 256, "bedLength": 256}));
        let names: Vec<&str> = fill.steps.iter().filter(|s| s.command.starts_with("drawing.")).map(|s| s.name.as_str()).collect();
        // Four pieces: a name and a size each, then the caption.
        assert_eq!(names.first(), Some(&"layout sheet"));
        assert_eq!(names.last(), Some(&"layout close"));
        assert_eq!(names.iter().filter(|n| n.starts_with("layout name")).count(), 4);
        assert!(names.contains(&"layout name 2-2") && names.contains(&"layout title"));
        let off = plan_for(json!({"sizingMode": "Fill area", "hasLayoutSheet": false}));
        assert!(!off.commands().contains(&"drawing.create"));
        assert!(!plan_for(json!({})).commands().contains(&"drawing.create"));
        let preview = plan_baseplate(&BaseplateInput { is_preview: true, ..BaseplateInput::parse(&json!({"sizingMode": "Fill area"})).unwrap() }, &[]).plan;
        assert!(!preview.commands().contains(&"drawing.create"));
    }

    #[test]
    fn a_plate_on_a_floor_that_is_no_rectangle_is_trimmed_and_drops_empty_pieces() {
        let parsed = BaseplateInput::parse(&json!({"sizingMode": "Fill area", "areaWidth": 293.5, "areaLength": 193.5, "bedWidth": 180, "bedLength": 180, "useHalfCells": false})).unwrap();
        let shape = parsed.shape().unwrap();
        // Every cell but those of the back right piece.
        let pieces = shape.pieces.clone().unwrap();
        let last = pieces.iter().find(|p| p.column == 1 && p.row == 1).unwrap();
        let kept: Vec<(u32, u32)> = (0..shape.rows).flat_map(|r| (0..shape.columns).map(move |c| (c, r))).filter(|&(c, r)| c < last.first_column || r < last.first_row).collect();
        let input = BaseplateInput { floor: Some([3.25, 3.25, 3.0]), floor_outline: Some(FloorOutline { body: "Body1".into(), point: [60.0, 100.0, 3.0], kept }), ..parsed };
        let plan = plan_baseplate(&input, &[]).plan;
        let names: Vec<&str> = plan.steps.iter().map(|s| s.name.as_str()).collect();
        assert!(names.contains(&"Off floor cells join") && names.contains(&"Floor trim"));
        assert!(names.contains(&"piece 1-2 rename") && !names.contains(&"piece 2-2 rename"));
        assert!(!names.contains(&"Plate bottom chamfer"));
        assert_eq!(step(&plan, "Floor trim").args["offset"], "0.251 mm");
        // The prism goes from the floor to the plate: back by the plate's move onto the floor.
        let (extent, cells) = fill_cells(&input).unwrap();
        assert_eq!(cells.len() as u32, shape.columns * shape.rows);
        let moved = &step(&plan, "Floor prism move").args["translate"];
        assert_eq!(moved[0], format!("{} mm", format_number(((extent[0] - 3.25) * 1e6).round() / 1e6)));
    }

    #[test]
    fn a_layout_note_goes_where_its_piece_is_on_paper() {
        // A 1:5 view of a part whose middle is at (100, 50): a piece at (142, 50) is 8.4 mm right.
        let args = json!({"view": 3, "scale": 0.2, "extents": {"min": [0, 0], "max": [200, 100]}, "at": [142, 50], "content": "1-2", "size": 0.35, "lift": 0.12, "cell": 42});
        let note = layout_note(&args).unwrap();
        assert_eq!(note["at"], json!([8.4, 1.008]));
        assert_eq!(note["cap_mm"], json!(2.94));
        assert_eq!(note["anchor"], json!({"view": 3}));
        // A long size text stays inside its cell.
        let size = layout_note(&json!({"view": 3, "scale": 0.2, "extents": {"min": [0, 0], "max": [200, 100]}, "at": [0, 0], "content": "125.9 x 83.9", "size": 0.13, "lift": -0.25, "cell": 42})).unwrap();
        assert_eq!(size["cap_mm"], json!(1.8));
        let title = layout_title(&json!({"sheet": 1, "boundary": {"min": [50, 40], "max": [350, 260]}, "content": "x"})).unwrap();
        assert_eq!(title["at"], json!([200.0, 32.0]));
    }

    #[test]
    fn schema_defaults_equal_the_rust_defaults() {
        let defaults = super::super::input::schema_tests::schema_defaults("baseplate");
        assert_eq!(BaseplateInput::parse(&Value::Object(defaults.clone())).unwrap(), BaseplateInput::default());
        // Each schema default is read: changing it changes the input.
        for key in defaults.keys() {
            let mut changed = defaults.clone();
            changed[key] = match &defaults[key] {
                Value::Bool(b) => json!(!b),
                Value::Number(n) => json!(n.as_f64().unwrap() + 1.0),
                Value::String(s) if s == "Light" => json!("Full"),
                Value::String(s) if s == "Grid units" => json!("Fill area"),
                Value::String(s) if s == "Custom" => json!("Prusa XL"),
                Value::String(s) if s == "Center" && key == "alignmentX" => json!("Left"),
                Value::String(s) if s == "Center" => json!("Back"),
                Value::String(s) if s.is_empty() => json!("#./##"),
                other => panic!("no change for {key}: {other}"),
            };
            // A custom shape needs its cells.
            if key == "hasCustomShape" {
                changed["shapeCells"] = json!("##/##/#.");
            }
            assert_ne!(BaseplateInput::parse(&Value::Object(changed)).unwrap(), BaseplateInput::default(), "{key} is ignored");
        }
    }

    #[test]
    fn a_custom_shape_leaves_cells_out_of_a_grid_units_plate() {
        let shape = |params: Value| BaseplateInput::parse(&params).unwrap().shape().unwrap().cells;
        // An L on a 2 by 2 plate: the back right cell left out.
        assert_eq!(shape(json!({"plateWidth": 2, "plateLength": 2, "hasCustomShape": true, "shapeCells": "#./##"})), Some(vec![(0, 0), (0, 1), (1, 0)]));
        // Every cell, or the option off: a plain plate.
        assert_eq!(shape(json!({"plateWidth": 2, "plateLength": 2, "hasCustomShape": true, "shapeCells": "##/##"})), None);
        assert_eq!(shape(json!({"plateWidth": 2, "plateLength": 2, "shapeCells": "#./##"})), None);
        // A fill takes no shape.
        assert_eq!(shape(fill(json!({"hasCustomShape": true, "shapeCells": "#./##"}))), None);
        let refused = |params: Value| field_of(BaseplateInput::parse(&params).unwrap_err());
        assert_eq!(refused(json!({"plateWidth": 2, "plateLength": 2, "hasCustomShape": true, "shapeCells": "#./.#"})), "shapeCells");
        assert_eq!(refused(json!({"plateWidth": 2, "plateLength": 2, "hasCustomShape": true, "shapeCells": "#./##", "hasPadding": true})), "hasPadding");
    }

    #[test]
    fn a_shaped_plate_is_trimmed_along_its_outline_with_its_joint_origins_on_its_cells() {
        let input = BaseplateInput::parse(&json!({"plateWidth": 2, "plateLength": 2, "hasCustomShape": true, "shapeCells": "#./##", "hasJointOrigins": true})).unwrap();
        let plan = plan_baseplate(&input, &[]).plan;
        let commands: Vec<&str> = plan.steps.iter().map(|s| s.name.as_str()).collect();
        assert!(commands.contains(&"Plate outline trim outline"));
        // Six sides, six chamfer picks; the outer corners as round as a plain plate's.
        let chamfer = plan.steps.iter().find(|s| s.name == "Plate bottom chamfer").unwrap();
        assert_eq!(chamfer.args["edges"].as_array().unwrap().len(), 6);
        let outer = plan.steps.iter().find(|s| s.name == "Plate outline trim outer corners").unwrap();
        assert_eq!(outer.args["radius"], "3.75 mm");
        let inner = plan.steps.iter().find(|s| s.name == "Plate outline trim inner corners").unwrap();
        assert_eq!(inner.args["radius"], "3.85 mm");
        assert_eq!(plan.steps.iter().filter(|s| s.command == "joint.origin").count(), 3);
    }

    #[test]
    fn plate_sizes_are_whole_cells() {
        assert_eq!(field_of(BaseplateInput::parse(&json!({"plateWidth": 1.5})).unwrap_err()), "plateWidth");
        assert_eq!(field_of(BaseplateInput::parse(&json!({"plateLength": 0})).unwrap_err()), "plateLength");
        assert_eq!(BaseplateInput::parse(&json!({"plateWidth": 3})).unwrap().plate_width, 3);
    }

    #[test]
    fn holes_must_fit_a_full_plate() {
        let full = |extra: Value| {
            let mut params = json!({"plateType": "Full"});
            params.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
            BaseplateInput::parse(&params)
        };
        assert_eq!(field_of(full(json!({"magnetSocketDepth": 7})).unwrap_err()), "magnetSocketDepth");
        assert_eq!(field_of(full(json!({"screwHeadSize": 3})).unwrap_err()), "screwHeadSize");
        // A light plate has no holes, so their sizes do not matter.
        assert!(BaseplateInput::parse(&json!({"magnetSocketDepth": 7})).is_ok());
    }

    #[test]
    fn names_put_rows_first_like_fusion() {
        let input = BaseplateInput::parse(&json!({"plateWidth": 3, "plateLength": 2})).unwrap();
        assert_eq!(baseplate_name(&input), "Gridfinity baseplate 2x3");
    }

    #[test]
    fn a_plate_in_grid_units_follows_its_size_parameters() {
        let grid = |plan: &Plan| plan.steps.iter().find(|s| s.name == "Socket cell grid").map(|s| s.args.clone());
        let plan = plan_for(json!({"plateWidth": 3, "plateLength": 2, "hasPadding": true, "paddingRight": 4}));
        let args = grid(&plan).unwrap();
        assert_eq!((args["count1"].clone(), args["count2"].clone(), args["join"].clone()), (json!("gf_plate_1_width_u"), json!("gf_plate_1_length_u"), json!(true)));
        assert!(!plan.steps.iter().any(|s| s.name == "Socket cells join"));
        assert_eq!(step(&plan, "Padding right outline").args["p0"][0], "(gf_plate_1_base_width * gf_plate_1_width_u) - 0.25 mm");
        // A 1x1 plate follows too, with a pattern of one.
        assert_eq!(grid(&plan_for(json!({"plateWidth": 1, "plateLength": 1}))).unwrap()["count1"], "gf_plate_1_width_u");
        // Laid out for one size: fixed counts and a join, as before.
        for extra in [json!({"hasCustomShape": true, "shapeCells": "#./##"}), json!({"plateType": "Skeletonized", "hasConnectionHoles": true}), json!({"hasJointOrigins": true})] {
            let mut params = json!({"plateWidth": 2, "plateLength": 2});
            params.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
            let plan = plan_for(params);
            assert!(grid(&plan).is_none_or(|a| a["count1"] == 2), "{extra} follows");
        }
    }

    #[test]
    fn a_plate_takes_the_next_plate_prefix() {
        let bin = plan_baseplate(&BaseplateInput::default(), &["gf_plate_1_base_width".to_string(), "gf_bin_2_base_width".to_string()]);
        assert_eq!(bin.prefix, "gf_plate_2");
        assert_eq!(bin.plan.commands()[..5], ["parameters.add", "parameters.add", "parameters.add", "parameters.add", "component.create"]);
        assert_eq!(bin.plan.steps[2].args["name"], "gf_plate_2_width_u");
    }

    #[test]
    fn a_light_plate_is_one_cell_deep_without_holes() {
        let plan = plan_for(json!({"plateWidth": 2, "plateLength": 2}));
        assert!(!plan.steps.iter().any(|s| s.name.starts_with("Plate magnet") || s.name.starts_with("Plate screw")));
        let cell = step(&plan, "Socket cell");
        assert_eq!(cell.args["distance"], "4.5 mm");
        assert_eq!(step(&plan, "Socket cell sketch").args["offset"], "-0.5 mm");
        let grid = step(&plan, "Socket cell grid");
        assert_eq!((grid.args["count1"].clone(), grid.args["count2"].clone()), (json!("gf_plate_1_width_u"), json!("gf_plate_1_length_u")));
    }

    #[test]
    fn a_full_plate_has_holes_in_every_socket_corner() {
        let plan = plan_for(json!({"plateType": "Full", "plateWidth": 3, "plateLength": 2}));
        assert_eq!(step(&plan, "Socket cell").args["distance"], "10.9 mm");
        let holes = step(&plan, "Plate holes pattern");
        assert_eq!(holes.args["bodies"].as_array().unwrap().len(), 4);
        assert_eq!(holes.args["spacing1"], "gf_plate_1_base_width - 16 mm");
        assert_eq!(step(&plan, "Plate screw head").args["distance"], "1.9 mm");
        assert_eq!(step(&plan, "Plate screw head chamfer").args["distance"], "1.4 mm");
        assert!(plan.steps.iter().position(|s| s.name == "Socket bottom cutouts join") < plan.steps.iter().position(|s| s.name == "Socket cell cut"));
    }

    #[test]
    fn the_outline_stops_the_edge_clearance_short_of_the_cells() {
        let plan = plan_for(json!({"plateWidth": 2, "plateLength": 2}));
        let outline = step(&plan, "Plate outline trim outline");
        assert_eq!(outline.args["p1"], json!(["((gf_plate_1_base_width * gf_plate_1_width_u) - 0.25 mm) - 0.05 mm", "((gf_plate_1_base_length * gf_plate_1_length_u) - 0.25 mm) - 0.05 mm"]));
        assert_eq!(outline.args["radius"], "3.75 mm");
    }

    #[test]
    fn the_bottom_chamfer_leaves_out_edges_far_longer_than_the_plate_along_y() {
        // Square: all four sides.
        assert_eq!(bottom_chamfer_edges([0.0, 0.0], [84.0, 84.0], 3.75, -5.0).len(), 4);
        // 3 by 2 cells: only the sides along Y.
        let edges = bottom_chamfer_edges([-0.2, -0.2], [125.7, 83.7], 3.75, -11.4);
        assert_eq!(edges, vec![[-0.2, 41.75, -11.4], [125.7, 41.75, -11.4]]);
    }

    fn names(plan: &Plan) -> Vec<&str> {
        plan.steps.iter().map(|s| s.name.as_str()).collect()
    }

    #[test]
    fn padding_adds_a_strip_and_a_parameter_per_padded_side_only() {
        let plan = plan_for(json!({"plateLength": 2, "hasPadding": true, "paddingLeft": 5, "paddingBottom": 3}));
        let added: Vec<&str> = plan.steps.iter().filter(|s| s.command == "parameters.add").map(|s| s.args["name"].as_str().unwrap()).collect();
        assert_eq!(added, ["gf_plate_1_base_width", "gf_plate_1_base_length", "gf_plate_1_width_u", "gf_plate_1_length_u", "gf_plate_1_padding_left", "gf_plate_1_padding_bottom"]);
        let n = names(&plan);
        assert!(n.contains(&"Padding left") && n.contains(&"Padding bottom"));
        assert!(!n.contains(&"Padding right") && !n.contains(&"Padding top"));
        // The left strip runs the plate's full length, the bottom one between the cells' sides.
        assert_eq!(step(&plan, "Padding left outline").args["p0"], json!(["-0.2 mm - gf_plate_1_padding_left", "-0.2 mm - gf_plate_1_padding_bottom"]));
        assert_eq!(step(&plan, "Padding bottom outline").args["p1"], json!(["(gf_plate_1_base_width * gf_plate_1_width_u) - 0.25 mm", "-0.25 mm + 0 * gf_plate_1_base_width"]));
        assert_eq!(step(&plan, "Plate outline trim outline").args["p0"], json!(["-0.2 mm - gf_plate_1_padding_left", "-0.2 mm - gf_plate_1_padding_bottom"]));
    }

    #[test]
    fn padding_values_without_padding_turned_on_do_nothing() {
        let plan = plan_for(json!({"plateLength": 2, "paddingLeft": 5}));
        assert!(!names(&plan).iter().any(|n| n.starts_with("Padding")));
        assert_eq!(plan.steps.iter().filter(|s| s.command == "parameters.add").count(), 4);
    }

    #[test]
    fn connection_holes_go_along_the_unpadded_sides_of_a_skeletonized_plate() {
        let plan = plan_for(json!({"plateWidth": 3, "plateLength": 2, "plateType": "Skeletonized", "hasConnectionHoles": true, "hasPadding": true, "paddingLeft": 5}));
        let n = names(&plan);
        assert!(!n.contains(&"Connection hole left"));
        for side in ["right", "bottom", "top"] {
            assert!(n.contains(&format!("Connection hole {side}").as_str()), "{side}");
        }
        // One hole under every cell along the side.
        assert_eq!(step(&plan, "Connection hole rights pattern").args["count1"], 2);
        assert_eq!(step(&plan, "Connection hole bottoms pattern").args["count1"], 3);
        // Holes along Y start at the far cutout's straight edge and run outwards.
        let right = step(&plan, "Connection hole right sketch");
        assert_eq!(right.args["plane"], "YZ");
        assert_eq!(right.args["offset"], "(gf_plate_1_base_width * 3) - 3.2 mm");
        assert_eq!(step(&plan, "Connection hole right circle").args["center"], json!(["(gf_plate_1_base_length / 2) - 0.25 mm", "-8.2 mm + 0 * gf_plate_1_base_width"]));
        assert_eq!(step(&plan, "Connection hole right").args.get("direction"), None);
        // On the XZ plane the sketch y is world -Z.
        assert_eq!(step(&plan, "Connection hole bottom circle").args["center"][1], "8.2 mm + 0 * gf_plate_1_base_width");
        assert_eq!(step(&plan, "Connection hole bottom").args["direction"], "negative");
    }

    #[test]
    fn only_a_skeletonized_plate_gets_connection_holes() {
        for plate in ["Light", "Full"] {
            let plan = plan_for(json!({"plateType": plate, "hasConnectionHoles": true}));
            assert!(!names(&plan).iter().any(|n| n.starts_with("Connection hole")), "{plate}");
        }
    }

    #[test]
    fn the_skeleton_cutout_reaches_the_cell_centre_around_a_pad_past_the_larger_hole() {
        let plan = plan_for(json!({"plateType": "Skeletonized", "magnetSocketSize": 6.5, "screwHeadSize": 8}));
        assert_eq!(step(&plan, "Skeleton cutout outline").args["p1"], json!(["(gf_plate_1_base_width / 2) - 0.25 mm", "(gf_plate_1_base_length / 2) - 0.25 mm"]));
        assert_eq!(step(&plan, "Skeleton pad disc circle").args["radius"], "5 mm");
        assert_eq!(step(&plan, "Skeleton cutout").args["distance"], "6.4 mm");
        let order = |name: &str| plan.steps.iter().position(|s| s.name == name).unwrap();
        assert!(order("Skeleton cutouts join") < order("Socket bottom cutouts join"));
    }

    #[test]
    fn a_skeletonized_plate_needs_room_for_its_pads() {
        let err = BaseplateInput::parse(&json!({"plateType": "Skeletonized", "baseWidth": 20, "baseLength": 20})).unwrap_err();
        assert_eq!(field_of(err), "baseWidth");
        assert!(BaseplateInput::parse(&json!({"plateType": "Light", "baseWidth": 20, "baseLength": 20})).is_ok());
    }

    fn fill(extra: Value) -> Value {
        let mut params = json!({"sizingMode": "Fill area", "areaWidth": 300, "areaLength": 200, "bedWidth": 180, "bedLength": 180, "alignmentX": "Left", "alignmentY": "Back", "hasMagnetSockets": false, "hasScrewHoles": false});
        params.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        params
    }

    #[test]
    fn a_fill_is_named_for_its_area_and_its_pieces_for_their_cells() {
        let input = BaseplateInput::parse(&fill(json!({}))).unwrap();
        let shape = input.shape().unwrap();
        assert_eq!(shape.name, "Gridfinity baseplate fill 200x300 mm");
        assert_eq!((shape.columns, shape.rows), (7, 4));
        let names: Vec<&str> = shape.pieces.as_ref().unwrap().iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["Gridfinity baseplate 2x4 (1-1)", "Gridfinity baseplate 2x3 (2-1)", "Gridfinity baseplate 2x4 (1-2)", "Gridfinity baseplate 2x3 (2-2)"]);
        // Pushed back, the half cells go to the front, and the fill keeps the bin clearance at its edges.
        assert!(shape.half_cells.bottom && !shape.half_cells.top);
        assert_eq!(shape.edge_clearance, 0.25);
    }

    #[test]
    fn a_printer_sets_the_bed_size_and_custom_takes_the_fields() {
        let input = BaseplateInput::parse(&json!({"printBed": "Prusa MK3, MK4", "bedWidth": 100})).unwrap();
        assert_eq!(input.bed_size(), (250.0, 210.0));
        let input = BaseplateInput::parse(&json!({"bedWidth": 100, "bedLength": 120})).unwrap();
        assert_eq!(input.bed_size(), (100.0, 120.0));
        assert_eq!(field_of(BaseplateInput::parse(&json!({"printBed": "Unknown"})).unwrap_err()), "printBed");
    }

    #[test]
    fn a_fill_that_does_not_fit_names_the_field() {
        assert_eq!(field_of(BaseplateInput::parse(&fill(json!({"areaWidth": 30}))).unwrap_err()), "areaWidth");
        assert_eq!(field_of(BaseplateInput::parse(&fill(json!({"bedWidth": 30, "bedLength": 30}))).unwrap_err()), "bedWidth");
    }

    #[test]
    fn a_fill_is_cut_into_its_pieces_and_each_renamed_by_where_it_is() {
        let plan = plan_for(fill(json!({})));
        let n = names(&plan);
        assert!(n.contains(&"Half cells bottom") || n.iter().any(|s| s.starts_with("Half cells bottom")));
        assert_eq!(plan.steps.iter().filter(|s| s.name.starts_with("Plate pieces cut outline")).count(), 4);
        assert_eq!(step(&plan, "Plate pieces cut").args["targets"], json!([reply_ref("plate rename", "/name")]));
        let rename = step(&plan, "piece 2-1 rename");
        assert!(rename.compute.is_some());
        assert_eq!(rename.args["name"], "Gridfinity baseplate 2x3 (2-1)");
        assert!(!n.iter().any(|s| s.ends_with("spread")));
    }

    #[test]
    fn only_the_plate_corners_of_the_pieces_are_rounded() {
        let plate = [0.0, 0.0, 300.0, 200.0];
        assert_eq!(outer_corners([0.0, 0.0, 150.0, 100.0], plate), [true, false, false, false]);
        assert_eq!(outer_corners([150.0, 100.0, 300.0, 200.0], plate), [false, false, true, false]);
        assert_eq!(outer_corners([0.0, 0.0, 300.0, 100.0], plate), [true, true, false, false]);
        assert_eq!(outer_corners(plate, plate), [true; 4]);
        // A seam side is as long as the piece; a side with one rounded end, a radius less.
        let edges = piece_chamfer_edges([0.0, 0.0], [40.0, 40.0], [true, false, false, false], 4.0, -5.0);
        assert_eq!(edges.len(), 4);

        let plan = plan_for(fill(json!({})));
        let fillet = step(&plan, "Plate pieces cut outer corners");
        assert_eq!(fillet.args["points"].as_array().unwrap().len(), 4);
        assert_eq!(plan.steps.iter().filter(|s| s.name.starts_with("Plate pieces cut outline")).count(), 4);
    }

    #[test]
    fn a_fill_preview_spreads_the_pieces_apart() {
        let input = BaseplateInput { is_preview: true, ..BaseplateInput::parse(&fill(json!({}))).unwrap() };
        let plan = plan_baseplate(&input, &[]).plan;
        assert!(plan.steps.iter().all(|s| s.name != "piece 1-1 spread"));
        assert_eq!(step(&plan, "piece 2-2 spread").args["translate"], json!(["5 mm", "5 mm", "0 mm"]));
        assert_eq!(step(&plan, "piece 2-2 spread").args["bodies"], json!([reply_ref("piece 2-2 rename", "/name")]));
    }

    #[test]
    fn connection_holes_cross_every_seam_of_a_fill() {
        let plan = plan_for(fill(json!({"plateType": "Skeletonized", "hasConnectionHoles": true})));
        let n = names(&plan);
        assert!(n.contains(&"Connection hole seam X4") && n.contains(&"Connection hole seam Y2"), "{n:?}");
        // The half cells at the front and the padding on the right have none.
        assert!(!n.contains(&"Connection hole bottom") && !n.contains(&"Connection hole right"));
        assert_eq!(step(&plan, "Connection hole seam X4 sketch").args["offset"], "(gf_plate_1_base_width * 4) + 2.7 mm");
    }

    #[test]
    fn a_piece_is_the_body_around_its_centre() {
        let bodies = json!([
            {"name": "A", "bbox": {"min": [0, 0, 0], "max": [10, 10, 1]}},
            {"name": "A (1)", "bbox": {"min": [11, 0, 0], "max": [20, 10, 1]}},
        ]);
        let out = rename_piece_at(&json!({"bodies": bodies, "at": [15, 5], "name": "Piece"})).unwrap();
        assert_eq!(out, json!({"bodies": ["A (1)"], "name": "Piece"}));
        assert!(rename_piece_at(&json!({"bodies": bodies, "at": [10.5, 5], "name": "Piece"})).unwrap_err().contains("found 0"));
    }

    #[test]
    fn a_baseplate_goes_to_the_free_spot_nearest_the_origin_clear_of_other_plates() {
        let place = |params: Value, occupied: Vec<[f64; 4]>| {
            let input = BaseplateInput { occupied, ..BaseplateInput::parse(&params).unwrap() };
            plan_baseplate(&input, &[]).plan.steps.into_iter().find(|s| s.name == "placement")
        };
        assert!(place(json!({"plateLength": 2}), vec![]).is_none());
        let step = place(json!({"plateLength": 2}), vec![[-0.2, -0.2, 83.7, 83.7]]).unwrap();
        assert_eq!(step.args["translate"], json!(["gf_plate_1_base_width * 3", "gf_plate_1_base_length * 0", "0 mm"]));
        assert_eq!(step.args["bodies"], json!([reply_ref("body rename", "/name")]));
        // A fill moves all its pieces.
        let step = place(fill(json!({})), vec![[-0.2, -0.2, 83.7, 83.7]]).unwrap();
        assert_eq!(step.args["bodies"].as_array().unwrap().len(), 4);
    }

    #[test]
    fn a_plate_built_again_keeps_its_spot_and_reports_it() {
        let input = |spot| BaseplateInput { occupied: vec![[-0.2, -0.2, 83.7, 83.7]], spot, ..BaseplateInput::parse(&json!({"plateLength": 2})).unwrap() };
        assert_eq!(plan_baseplate(&input(None), &[]).spot, Some((3, 0)));
        let plate = plan_baseplate(&input(Some((0, 5))), &[]);
        assert_eq!(plate.spot, Some((0, 5)));
        let step = plate.plan.steps.iter().find(|s| s.name == "placement").unwrap();
        assert_eq!(step.args["translate"], json!(["gf_plate_1_base_width * 0", "gf_plate_1_base_length * 5", "0 mm"]));
    }

    #[test]
    fn a_grid_units_plate_is_named_with_its_outline_size() {
        let name = |params: Value| {
            let input = BaseplateInput::parse(&params).unwrap();
            let shape = input.shape().unwrap();
            component_name(&input, &shape)
        };
        assert_eq!(name(json!({"plateWidth": 3, "plateLength": 2})), "Baseplate 2x3 (83.9 x 125.9 mm)");
        assert_eq!(name(json!({"plateWidth": 2, "plateLength": 2, "hasPadding": true, "paddingLeft": 5, "paddingBottom": 3})), "Baseplate 2x2 (86.9 x 88.9 mm)");
        assert_eq!(name(fill(json!({}))), "Baseplate fill 200x300 mm");
    }
}
