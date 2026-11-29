//! Baseplates (port of `baseplateGenerator.createBaseplateBodies` and `baseplateBuilder.py`, grid
//! units sizing).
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

#[derive(Debug, Clone, PartialEq)]
pub struct BaseplateInput {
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
    pub has_padding: bool,
    /// Extra plate past the cells on each side.
    pub padding: Paddings,
}

impl Default for BaseplateInput {
    fn default() -> Self {
        BaseplateInput {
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
            has_padding: false,
            padding: Paddings { left: 0.0, top: 0.0, right: 0.0, bottom: 0.0 },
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
        let input = BaseplateInput {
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
            has_padding: r.boolean("hasPadding", d.has_padding)?,
            padding: Paddings {
                left: at_least("paddingLeft", r.number("paddingLeft", d.padding.left)?, 0.0)?,
                top: at_least("paddingTop", r.number("paddingTop", d.padding.top)?, 0.0)?,
                right: at_least("paddingRight", r.number("paddingRight", d.padding.right)?, 0.0)?,
                bottom: at_least("paddingBottom", r.number("paddingBottom", d.padding.bottom)?, 0.0)?,
            },
        };
        if input.xy_clearance * 2.0 >= input.base_width.min(input.base_length) {
            return Err(PlanError::invalid("xyClearance", "leaves no room for the sockets"));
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
        Ok(input)
    }

    /// The paddings that apply: none without padding.
    pub fn paddings(&self) -> Option<&Paddings> {
        self.has_padding.then_some(&self.padding)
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

/// The body and component name, as Fusion names it: rows first, then columns.
pub fn baseplate_name(input: &BaseplateInput) -> String {
    format!("Gridfinity baseplate {}x{}", input.plate_length, input.plate_width)
}

pub struct BaseplatePlan {
    pub prefix: String,
    pub plan: Plan,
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
    let (width, length) = (max[0] - min[0], max[1] - min[1]);
    let near = |edge: f64| (edge - length).abs() <= BOTTOM_CHAMFER_LENGTH_TOLERANCE;
    let (mid_x, mid_y) = ((min[0] + max[0]) / 2.0, (min[1] + max[1]) / 2.0);
    let mut edges = vec![];
    if near(length - radius * 2.0) {
        edges.push([min[0], mid_y, z]);
        edges.push([max[0], mid_y, z]);
    }
    if near(width - radius * 2.0) {
        edges.push([mid_x, min[1], z]);
        edges.push([mid_x, max[1], z]);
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

/// One plate side, for the padding strips and the connection holes.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Side {
    Left,
    Right,
    Bottom,
    Top,
}

/// The connection holes along one side: a hole from the skeleton cutout out through the plate
/// edge, half a cell long, at mid height under every cell along the side.
#[allow(clippy::too_many_arguments)]
fn connection_holes(plan: &mut Plan, scope: &str, input: &BaseplateInput, side: Side, w: &Dim, l: &Dim, center: [&Dim; 2]) -> Vec<Value> {
    let c = input.xy_clearance;
    let edge = Dim::length(BIN_BASE_TOP_SECTION_HEIGHT + BIN_BASE_BOTTOM_SECTION_HEIGHT - c * 2.0);
    let z = Dim::length(-(BIN_BASE_HEIGHT + input.grid_height()) / 2.0);
    let r = format!("{} mm", format_number(input.connection_hole_size / 2.0));
    let two_c = Dim::length(c * 2.0);
    // Holes along X start at the left cutout or at its mirror on the right, along Y at the front
    // cutout or at the back one; each runs outwards.
    let (plane, offset, along, count, spacing, cell_length, direction) = match side {
        Side::Left => ("YZ", edge.clone(), center[1], input.plate_length, l, w, "negative"),
        Side::Right => ("YZ", &(&(w * input.plate_width as f64) - &two_c) - &edge, center[1], input.plate_length, l, w, "positive"),
        Side::Bottom => ("XZ", edge.clone(), center[0], input.plate_width, w, l, "negative"),
        Side::Top => ("XZ", &(&(l * input.plate_length as f64) - &two_c) - &edge, center[0], input.plate_width, w, l, "positive"),
    };
    let name = match side {
        Side::Left => "Connection hole left",
        Side::Right => "Connection hole right",
        Side::Bottom => "Connection hole bottom",
        Side::Top => "Connection hole top",
    };
    let sketch = format!("{scope} {name} sketch");
    plan.push(format!("{name} sketch"), "sketch.create", json!({"plane": plane, "offset": offset.length_expr(), "name": sketch}));
    // On the YZ plane the sketch x runs along world Y, its y along world Z and its normal along
    // +X. On the XZ plane the sketch x runs along world X, its y along world -Z and its normal
    // along +Y.
    let sketch_y = if plane == "XZ" { Dim::length(-z.value) } else { z.clone() };
    plan.push(format!("{name} circle"), "sketch.circle.center", json!({"center": [along.length_expr(), sketch_y.length_expr()], "radius": r}));
    plan.push(format!("{name} sketch finish"), "sketch.finish", json!({}));
    let mut args = json!({"sketch": sketch, "distance": (cell_length / 2.0).length_expr(), "operation": "new", "name": format!("{scope} {name}"), "body_name": name});
    if direction == "negative" {
        args["direction"] = json!("negative");
    }
    plan.push(name, "solid.extrude", args);
    let hole = reply_ref(name, "/created_bodies/0");
    let mut holes = vec![hole.clone()];
    if count > 1 {
        let pattern = format!("{name}s pattern");
        let dir = if plane == "YZ" { [0, 1, 0] } else { [1, 0, 0] };
        plan.push(
            pattern.clone(),
            "solid.pattern.rectangular",
            json!({"bodies": [hole], "dir1": dir, "count1": count, "spacing1": spacing.length_expr(), "name": format!("{scope} {pattern}")}),
        );
        holes.push(reply_ref(&pattern, "/created_bodies"));
    }
    holes
}

pub fn plan_baseplate(input: &BaseplateInput, existing: &[String]) -> BaseplatePlan {
    let prefix = next_free_prefix(BASEPLATE_BASE_NAME, &BASEPLATE_OWN_NAMES, existing);
    let scope = prefix.as_str();
    let (parameters, dims) = baseplate_parameters(&prefix, input.base_width, input.base_length, input.paddings());
    let mut plan = Plan::default();
    parameters.add_to(&mut plan);
    plan.anchor = Some(dims.base_width.expression.clone());
    let name = baseplate_name(input);
    plan.push("component", "component.create", json!({"name": name, "parent": 0}));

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
    if input.plate_width * input.plate_length > 1 {
        plan.push(
            "Socket cell grid",
            "solid.pattern.rectangular",
            json!({
                "bodies": [plate], "dir1": [1, 0, 0], "count1": input.plate_width, "spacing1": w.length_expr(),
                "dir2": [0, 1, 0], "count2": input.plate_length, "spacing2": l.length_expr(), "name": format!("{scope} Socket cell grid"),
            }),
        );
        plan.push(
            "Socket cells join",
            "solid.combine",
            json!({"target": plate, "tools": flatten_targets(vec![reply_ref("Socket cell grid", "/created_bodies")]), "operation": "join", "name": format!("{scope} Socket cells join")}),
        );
    }

    // Padding past the cells; the plate edge is the edge clearance short of the outer cell borders
    // before it.
    let edge = Dim::length(input.plate_edge_clearance);
    let cells_min = Dim::length(-c);
    let cells_max_x = &(w * input.plate_width as f64) - &clearance;
    let cells_max_y = &(l * input.plate_length as f64) - &clearance;
    // A side without padding has a plain 0, never a parameter, and is left out of the expression.
    let low = |padding: &Dim| {
        let at = Dim::length(input.plate_edge_clearance - c);
        if padding.value == 0.0 { at } else { &at - padding }
    };
    let high = |at: Dim, padding: &Dim| if padding.value == 0.0 { at } else { &at + padding };
    let (min_x, min_y) = (low(&dims.padding_left), low(&dims.padding_bottom));
    let max_x = high(&cells_max_x - &edge, &dims.padding_right);
    let max_y = high(&cells_max_y - &edge, &dims.padding_top);
    let strips = [
        ("Padding left", [&min_x, &min_y], [&cells_min, &max_y]),
        ("Padding right", [&cells_max_x, &min_y], [&max_x, &max_y]),
        ("Padding bottom", [&cells_min, &min_y], [&cells_max_x, &cells_min]),
        ("Padding top", [&cells_min, &cells_max_y], [&cells_max_x, &max_y]),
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

    // Connection holes on the sides another plate can meet: not on a padded one.
    if input.has_cut_connection_holes() {
        let padded = |p: f64| input.has_padding && p > 0.0;
        let sides = [(Side::Left, input.padding.left), (Side::Right, input.padding.right), (Side::Bottom, input.padding.bottom), (Side::Top, input.padding.top)];
        let mut holes = vec![];
        for (side, pad) in sides {
            if !padded(pad) {
                holes.extend(connection_holes(&mut plan, scope, input, side, w, l, [&center_x, &center_y]));
            }
        }
        if !holes.is_empty() {
            plan.push("Connection holes cut", "solid.combine", json!({"target": plate, "tools": flatten_targets(holes), "operation": "cut", "name": format!("{scope} Connection holes cut")}));
        }
    }

    let radius = BIN_CORNER_FILLET_RADIUS - c;
    cut_outside_rounded_rectangle_at(&mut plan, scope, "Plate outline trim", [&min_x, &min_y, &max_x, &max_y], radius, vec![plate.clone()]);

    let edges = bottom_chamfer_edges([min_x.value, min_y.value], [max_x.value, max_y.value], radius, -grid_height);
    if !edges.is_empty() {
        let picks: Vec<Value> = edges.into_iter().map(pick).collect();
        plan.push(
            "Plate bottom chamfer",
            "solid.chamfer",
            json!({"edges": picks, "body": plate, "distance": format!("{} mm", format_number(BOTTOM_CHAMFER)), "name": format!("{scope} Plate bottom chamfer")}),
        );
    }
    plan.push("body rename", "body.rename", json!({"bodies": [plate], "name": name}));
    plan.push("activate root", "component.activate", json!({"component": 0}));
    BaseplatePlan { prefix, plan }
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
                other => panic!("no change for {key}: {other}"),
            };
            assert_ne!(BaseplateInput::parse(&Value::Object(changed)).unwrap(), BaseplateInput::default(), "{key} is ignored");
        }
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
    fn a_plate_takes_the_next_plate_prefix() {
        let bin = plan_baseplate(&BaseplateInput::default(), &["gfPlate1_baseWidth".to_string(), "gfBin2_baseWidth".to_string()]);
        assert_eq!(bin.prefix, "gfPlate2");
        assert_eq!(bin.plan.commands()[..3], ["parameters.add", "parameters.add", "component.create"]);
    }

    #[test]
    fn a_light_plate_is_one_cell_deep_without_holes() {
        let plan = plan_for(json!({"plateWidth": 2, "plateLength": 2}));
        assert!(!plan.steps.iter().any(|s| s.name.starts_with("Plate magnet") || s.name.starts_with("Plate screw")));
        let cell = step(&plan, "Socket cell");
        assert_eq!(cell.args["distance"], "4.5 mm");
        assert_eq!(step(&plan, "Socket cell sketch").args["offset"], "-0.5 mm");
        let grid = step(&plan, "Socket cell grid");
        assert_eq!((grid.args["count1"].clone(), grid.args["count2"].clone()), (json!(2), json!(2)));
    }

    #[test]
    fn a_full_plate_has_holes_in_every_socket_corner() {
        let plan = plan_for(json!({"plateType": "Full", "plateWidth": 3, "plateLength": 2}));
        assert_eq!(step(&plan, "Socket cell").args["distance"], "10.9 mm");
        let holes = step(&plan, "Plate holes pattern");
        assert_eq!(holes.args["bodies"].as_array().unwrap().len(), 4);
        assert_eq!(holes.args["spacing1"], "gfPlate1_baseWidth - 16 mm");
        assert_eq!(step(&plan, "Plate screw head").args["distance"], "1.9 mm");
        assert_eq!(step(&plan, "Plate screw head chamfer").args["distance"], "1.4 mm");
        assert!(plan.steps.iter().position(|s| s.name == "Socket bottom cutouts join") < plan.steps.iter().position(|s| s.name == "Socket cell cut"));
    }

    #[test]
    fn the_outline_stops_the_edge_clearance_short_of_the_cells() {
        let plan = plan_for(json!({"plateWidth": 2, "plateLength": 2}));
        let outline = step(&plan, "Plate outline trim outline");
        assert_eq!(outline.args["p1"], json!(["((gfPlate1_baseWidth * 2) - 0.25 mm) - 0.05 mm", "((gfPlate1_baseLength * 2) - 0.25 mm) - 0.05 mm"]));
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
        assert_eq!(added, ["gfPlate1_baseWidth", "gfPlate1_baseLength", "gfPlate1_paddingLeft", "gfPlate1_paddingBottom"]);
        let n = names(&plan);
        assert!(n.contains(&"Padding left") && n.contains(&"Padding bottom"));
        assert!(!n.contains(&"Padding right") && !n.contains(&"Padding top"));
        // The left strip runs the plate's full length, the bottom one between the cells' sides.
        assert_eq!(step(&plan, "Padding left outline").args["p0"], json!(["-0.2 mm - gfPlate1_paddingLeft", "-0.2 mm - gfPlate1_paddingBottom"]));
        assert_eq!(step(&plan, "Padding bottom outline").args["p1"], json!(["(gfPlate1_baseWidth * 2) - 0.25 mm", "-0.25 mm + 0 * gfPlate1_baseWidth"]));
        assert_eq!(step(&plan, "Plate outline trim outline").args["p0"], json!(["-0.2 mm - gfPlate1_paddingLeft", "-0.2 mm - gfPlate1_paddingBottom"]));
    }

    #[test]
    fn padding_values_without_padding_turned_on_do_nothing() {
        let plan = plan_for(json!({"plateLength": 2, "paddingLeft": 5}));
        assert!(!names(&plan).iter().any(|n| n.starts_with("Padding")));
        assert_eq!(plan.steps.iter().filter(|s| s.command == "parameters.add").count(), 2);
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
        assert_eq!(right.args["offset"], "((gfPlate1_baseWidth * 3) - 0.5 mm) - 2.7 mm");
        assert_eq!(step(&plan, "Connection hole right circle").args["center"], json!(["(gfPlate1_baseLength / 2) - 0.25 mm", "-8.2 mm + 0 * gfPlate1_baseWidth"]));
        assert_eq!(step(&plan, "Connection hole right").args.get("direction"), None);
        // On the XZ plane the sketch y is world -Z.
        assert_eq!(step(&plan, "Connection hole bottom circle").args["center"][1], "8.2 mm + 0 * gfPlate1_baseWidth");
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
        assert_eq!(step(&plan, "Skeleton cutout outline").args["p1"], json!(["(gfPlate1_baseWidth / 2) - 0.25 mm", "(gfPlate1_baseLength / 2) - 0.25 mm"]));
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
}
