//! Entry parameters to typed inputs. Property names are the Fusion add-in's setting keys and the
//! defaults are its `lib/defaultSettings.py` values. Fields are added task by task.

use super::PlanError;
use super::consts::{BASE_UNIT_MIN, BIN_BODY_CUTOUT_BOTTOM_FILLET_RADIUS, HEIGHT_UNIT_MIN};
pub use super::lip::LipType;
use serde_json::{Map, Value};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BinType {
    Hollow,
    Shelled,
    Solid,
}

/// Where a new bin goes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Placement {
    /// The free grid spot nearest the origin, clear of the other bins.
    FreeSpot,
    /// Its footprint centred on the origin.
    CenterOnOrigin,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BinInput {
    pub base_width: f64,
    pub base_length: f64,
    pub height_unit: f64,
    pub xy_clearance: f64,
    /// Along X, in bases (whole or half).
    pub bin_width: f64,
    /// Along Y, in bases (whole or half).
    pub bin_length: f64,
    /// In height units, without the base.
    pub bin_height: f64,
    pub is_half_grid: bool,
    pub generate_base: bool,
    pub generate_body: bool,
    /// Builds the bin on the cells of `shape_cells` only, an L or T shape for example.
    pub has_custom_shape: bool,
    /// The cells, in feet, from the front left corner; see `shape.rs` for the text the dialog takes.
    pub shape_cells: Vec<super::shape::Cell>,
    /// Folds long walls in along creases, to stiffen them.
    pub has_creases: bool,
    /// How far the creases fold in, mm.
    pub crease_depth: f64,
    /// The shortest wall that gets creases, in base units.
    pub crease_min_length: f64,
    /// The longest panel between creases, in base units.
    pub crease_max_panel_length: f64,
    /// The lowest bin that gets creases, in height units.
    pub crease_min_height: f64,
    /// A joint origin at the bottom centre of every foot, to join the bin to a baseplate.
    pub has_joint_origins: bool,
    /// Where the bin goes: the free grid spot nearest the origin, or centred on the origin.
    pub placement: Placement,
    /// Not an input: the XY extents of the bins already in the design, which a new bin avoids.
    pub occupied: Vec<[f64; 4]>,
    /// Not an input: the grid offset of the bin this run builds again, which keeps its spot.
    pub spot: Option<(i64, i64)>,
    /// Not an input: set when the dialog previews the bin, which then leaves out the wall junction
    /// pockets, small and slow detail under the bin.
    pub is_preview: bool,
    pub bin_type: BinType,
    /// How high a solid bin is filled, in mm from the bottom of its feet; zero fills it to the top.
    /// Above it the bin is hollow, with its walls and lip.
    pub fill_height: f64,
    /// The pockets cut in a solid bin; see `holder_pocket`, which leaves them out of other bins.
    pub holder: Option<super::holder::Holder>,
    /// A custom pocket's diameter, or its size along X.
    pub holder_width: f64,
    /// A custom rectangular pocket's size along Y.
    pub holder_length: f64,
    /// How deep the pockets are; zero takes the holder's own depth.
    pub holder_depth: f64,
    /// The least wall between two pockets.
    pub holder_wall: f64,
    pub has_lip: bool,
    pub wall_thickness: f64,
    pub lip_type: LipType,
    pub is_lip_top_trimmed: bool,
    pub has_lip_notches: bool,
    /// A lid built beside the bin, for a bin with a lip.
    pub lid_type: super::lid::LidType,
    /// Extra room round the lid's plug, over the bin's clearance, in mm.
    pub lid_fit: f64,
    /// The text's size in mm, as the font size; zero makes it as big as the tab takes. A text
    /// too long for the tab still shrinks to fit.
    pub label_text_size: f64,
    /// The body past the feet, over a baseplate's padding; zero when off.
    pub overhang: Overhang,
    pub is_shell_rounded: bool,
    pub holes: super::holes::Holes,
    pub compartments_x: u32,
    pub compartments_y: u32,
    pub compartment_pockets: Vec<super::compartments::Pocket>,
    /// How far tabs and dividers are below the bin top.
    pub tab_top_offset: f64,
    pub has_scoop: bool,
    pub scoop_max_radius: f64,
    pub has_tab: bool,
    /// In base units.
    pub tab_length: f64,
    pub tab_width: f64,
    /// In base units from the left.
    pub tab_position: f64,
    /// Degrees.
    pub tab_overhang_angle: f64,
    pub tab_top_angle: f64,
    pub is_tab_hollow: bool,
    pub is_tab_open_through_sides: bool,
    pub label_text: String,
    pub label_icon: String,
    pub label_style: LabelStyle,
    pub is_label_bold: bool,
    /// A font family. The default is SolidCraft's built-in Liberation Sans, the one font a plugin
    /// run can use in SolidCraft 0.62 (0.68 reads installed fonts again). Fusion's labels use bold Arial.
    pub label_font: String,
}

/// The most a side may overhang, in mm: more than a cell is a bin of its own.
pub const MAX_OVERHANG: f64 = 42.0;

/// How far the body reaches past the feet on each side, over a baseplate's padding, in mm.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Overhang {
    pub left: f64,
    pub right: f64,
    pub front: f64,
    pub back: f64,
}

impl Overhang {
    pub fn any(&self) -> bool {
        self.left > 0.0 || self.right > 0.0 || self.front > 0.0 || self.back > 0.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LabelStyle {
    Outline,
    Engraved,
    Embossed,
    /// Embossed, but a body of its own, for a second filament.
    RaisedBody,
    /// Engraved, and the cut filled by a body of its own, flush with the tab.
    InlaidBody,
}

impl LabelStyle {
    /// Whether the label stands on the tab, which is lowered by its depth.
    pub fn stands_up(self) -> bool {
        matches!(self, LabelStyle::Embossed | LabelStyle::RaisedBody)
    }

    /// Whether the label is a body of its own.
    pub fn is_body(self) -> bool {
        matches!(self, LabelStyle::RaisedBody | LabelStyle::InlaidBody)
    }
}

impl BinInput {
    /// How far the tab top is below the body top. Embossed labels stand on a tab lowered by their
    /// depth, so they keep the tab's offset (`tabTopClearance`).
    /// Hollow tabs take the wall thickness, thick enough for an engraved label not to cut through.
    /// Parses the parameters for a dialog preview. Text being typed into the compartment layout or
    /// the shape is often incomplete; a failed preview puts a line above the fields, which moves
    /// them and takes the focus off the field being typed in. So the preview leaves such text out
    /// (uniform compartments, or no custom shape) instead of failing; Run still refuses it.
    pub fn parse_for_preview(params: &Value) -> Result<BinInput, PlanError> {
        let mut params = params.clone();
        for _ in 0..2 {
            match BinInput::parse(&params) {
                Err(PlanError::InvalidInput { field, .. }) if field == "compartmentPockets" || field == "shapeCells" => {
                    let object = params.as_object_mut().ok_or_else(|| PlanError::invalid("params", "must be a JSON object"))?;
                    object.remove(&field);
                    if field == "shapeCells" {
                        object.insert("hasCustomShape".into(), Value::Bool(false));
                    }
                }
                other => return other,
            }
        }
        BinInput::parse(&params)
    }

    /// Each compartment's label text and icon, in compartment order (by column, then row).
    ///
    /// A compartment with a label of its own (from the compartment layout) shows it, and its
    /// icon. The label text labels the others: with one text all of them, or, with `;`, one each
    /// in reading order: the back row first, left to right, a merged compartment in the row of its
    /// back edge. An empty entry, or a compartment past the last one, gets no text.
    /// Whether the bin's size follows its `widthU` and `lengthU` parameters at once. Its feet,
    /// body, lip, compartments, wall pockets and creases are then built from expressions of them.
    /// The options that are laid out for one size keep it fixed: half sizes and the half grid, a
    /// custom shape, an overhang, a shelled body, a lid, lip notches and joint origins. A bin
    /// without feet or without a body keeps its size too.
    pub fn follows_size(&self) -> bool {
        self.bin_width.fract() == 0.0
            && self.bin_length.fract() == 0.0
            && !self.is_half_grid
            && self.shape_outline_cells().is_none()
            && !self.overhang.any()
            && self.bin_type != BinType::Shelled
            && self.lid_type == super::lid::LidType::None
            && !self.has_lip_notches
            && !self.has_joint_origins
            && self.generate_base
            && self.generate_body
    }

    pub fn compartment_labels(&self) -> Vec<(String, Option<&'static super::icons::Icon>)> {
        let pockets = super::compartments::normalize(&self.compartment_pockets, self.compartments_x, self.compartments_y);
        let per_compartment: Option<Vec<String>> = self.label_text.contains(';').then(|| self.label_text.split(';').map(|t| t.trim().to_string()).collect());
        // Each unlabelled compartment's place in reading order.
        let mut reading: Vec<usize> = (0..pockets.len()).filter(|&i| pockets[i].label.trim().is_empty()).collect();
        reading.sort_by_key(|&i| (std::cmp::Reverse(pockets[i].y + pockets[i].length), pockets[i].x));
        let mut rank = vec![0; pockets.len()];
        for (place, &i) in reading.iter().enumerate() {
            rank[i] = place;
        }
        pockets
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let bins = match &per_compartment {
                    Some(labels) => labels.get(rank[i]).cloned().unwrap_or_default(),
                    None => self.label_text.clone(),
                };
                let text = if p.label.trim().is_empty() { bins } else { p.label.clone() };
                let icon = super::icons::icon(p.icon.as_deref().unwrap_or(&self.label_icon));
                (text, icon)
            })
            .collect()
    }

    /// Feet along X and Y, a half foot counting as one: the grid a shape is drawn on.
    pub fn feet_grid_size(&self) -> (i64, i64) {
        let per_unit = super::grid::feet_per_unit(self.is_half_grid) as f64;
        (super::grid::foot_spans(self.bin_width * per_unit).len() as i64, super::grid::foot_spans(self.bin_length * per_unit).len() as i64)
    }

    /// Outline grid cells along a base unit: half cells when the grid or a size has halves.
    pub fn outline_divisions(&self) -> i64 {
        let whole = |v: f64| v.fract() == 0.0;
        if self.is_half_grid || !(whole(self.bin_width) && whole(self.bin_length)) { 2 } else { 1 }
    }

    /// The feet of a custom shape that leaves cells out; none for a plain bin.
    pub fn shape_feet(&self) -> Option<Vec<super::shape::Cell>> {
        if !self.has_custom_shape {
            return None;
        }
        let (columns, rows) = self.feet_grid_size();
        let cells = super::shape::normalize(&self.shape_cells, columns, rows);
        (!super::shape::is_rectangle(&cells, columns, rows)).then_some(cells)
    }

    /// The cells of the shape's outline grid (`outline_divisions` to a base unit).
    pub fn shape_outline_cells(&self) -> Option<Vec<super::shape::Cell>> {
        let per_unit = super::grid::feet_per_unit(self.is_half_grid) as i64;
        let per_foot = self.outline_divisions() / per_unit;
        self.shape_feet().map(|feet| super::shape::foot_shape_to_outline(&feet, self.bin_width * per_unit as f64, self.bin_length * per_unit as f64, per_foot))
    }

    /// The creased walls with their panel count, none when the bin gets no creases.
    pub fn crease_sides(&self) -> Vec<(super::creases::WallSide, u32)> {
        if !self.generate_body || !self.has_creases || self.bin_type == BinType::Solid || self.bin_height < self.crease_min_height {
            return vec![];
        }
        let shaped = self.shape_outline_cells();
        // The scoop braces the front wall already.
        let skip_front = self.has_scoop && self.bin_type == BinType::Hollow && shaped.is_none();
        // In outline cells: half cells when the grid or a size has halves.
        let div = self.outline_divisions() as f64;
        let sides = match &shaped {
            Some(cells) => super::creases::shape_sides(&super::shape::outline(cells)),
            None => super::creases::rectangle_sides((self.bin_width * div) as i64, (self.bin_length * div) as i64),
        };
        super::creases::crease_layout(&sides, self.base_width / div, self.base_length / div, self.crease_min_length * div, self.crease_max_panel_length * div, skip_front)
    }

    /// A creased bin has one compartment and a solid tab: the folds would run into dividers and
    /// tab hollows. The input as the bin is built.
    pub fn as_built(&self) -> BinInput {
        let mut input = self.clone();
        if self.shape_feet().is_some() {
            // A shaped bin has one cavity, and no scoop or tab yet, as in Fusion.
            input.compartments_x = 1;
            input.compartments_y = 1;
            input.compartment_pockets = vec![];
            input.has_scoop = false;
            input.has_tab = false;
            input.is_tab_hollow = false;
        }
        if !self.crease_sides().is_empty() {
            input.compartments_x = 1;
            input.compartments_y = 1;
            input.compartment_pockets = vec![];
            input.is_tab_hollow = false;
        }
        if let Some(depth) = self.fill_depth() {
            // Filled part way: a hollow bin with one compartment, a shaped bin's cavity too, as deep as the space above the fill.
            input.bin_type = BinType::Hollow;
            input.compartments_x = 1;
            input.compartments_y = 1;
            input.compartment_pockets = vec![super::compartments::Pocket { depth: Some(depth), ..super::compartments::Pocket::cell(0, 0) }];
            input.has_scoop = false;
            input.has_tab = false;
            input.is_tab_hollow = false;
            input.has_creases = false;
        }
        input
    }

    /// The top of the walls, under the lip, in mm from the bottom of the feet.
    pub fn wall_top_height(&self) -> f64 {
        let body_top = super::body::body_top_height(&super::dim::Dim::number(self.bin_height), &super::dim::Dim::length(self.height_unit)).value;
        body_top + super::consts::BIN_BASE_HEIGHT
    }

    /// The lowest fill height: the floor of a hollow bin.
    pub fn lowest_fill_height(&self) -> f64 {
        super::consts::BIN_BASE_HEIGHT + super::consts::BIN_COMPARTMENT_BOTTOM_THICKNESS
    }

    /// For a solid bin filled part way, the depth of the space above the fill, in mm from the top
    /// of the walls.
    pub fn fill_depth(&self) -> Option<f64> {
        (self.bin_type == BinType::Solid && self.fill_height > 0.0 && self.generate_body).then(|| self.wall_top_height() - self.fill_height)
    }

    /// The pocket of a holder, for a solid bin that is one.
    pub fn holder_pocket(&self) -> Option<super::holder::Pocket> {
        use super::holder::{Holder, Pocket};
        let holder = self.holder.filter(|_| self.bin_type == BinType::Solid && self.generate_body)?;
        Some(match holder {
            Holder::Preset(preset) => preset.pocket,
            Holder::Round => Pocket::Round(self.holder_width),
            Holder::Rectangle => Pocket::Rectangle(self.holder_width, self.holder_length),
        })
    }

    pub fn hollow_tab_skin(&self) -> f64 {
        if self.label_style == LabelStyle::Engraved {
            self.wall_thickness.max(super::consts::BIN_LABEL_DEPTH + super::consts::BIN_TAB_HOLLOW_MIN_SKIN)
        } else {
            self.wall_thickness
        }
    }

    pub fn tab_top_clearance(&self) -> f64 {
        self.tab_top_offset + if self.label_style.stands_up() { super::consts::BIN_LABEL_DEPTH } else { 0.0 }
    }
}

impl Default for BinInput {
    fn default() -> Self {
        BinInput {
            base_width: 42.0,
            base_length: 42.0,
            height_unit: 7.0,
            xy_clearance: 0.25,
            bin_width: 2.0,
            bin_length: 3.0,
            bin_height: 5.0,
            is_half_grid: false,
            generate_base: true,
            generate_body: true,
            has_custom_shape: false,
            shape_cells: vec![],
            has_creases: true,
            crease_depth: 2.0,
            crease_min_length: 2.85,
            crease_max_panel_length: 4.75,
            crease_min_height: 10.0,
            has_joint_origins: false,
            placement: Placement::FreeSpot,
            occupied: vec![],
            spot: None,
            is_preview: false,
            bin_type: BinType::Hollow,
            fill_height: 0.0,
            holder: None,
            holder_width: 15.0,
            holder_length: 15.0,
            holder_depth: 0.0,
            holder_wall: 2.0,
            has_lip: true,
            wall_thickness: 1.2,
            lip_type: LipType::Light,
            is_lip_top_trimmed: true,
            has_lip_notches: false,
            lid_type: super::lid::LidType::None,
            lid_fit: 0.0,
            label_text_size: 0.0,
            overhang: Overhang::default(),
            is_shell_rounded: true,
            holes: super::holes::Holes { screws: false, screw_diameter: 3.0, magnets: false, magnet_tabs: false, magnet_diameter: 6.5, magnet_depth: 2.4 },
            compartments_x: 1,
            compartments_y: 1,
            compartment_pockets: vec![],
            tab_top_offset: 0.5,
            has_scoop: false,
            scoop_max_radius: 25.0,
            has_tab: false,
            tab_length: 1.0,
            tab_width: 13.0,
            tab_position: 0.0,
            tab_overhang_angle: 45.0,
            tab_top_angle: 0.0,
            is_tab_hollow: false,
            is_tab_open_through_sides: false,
            label_text: String::new(),
            label_icon: "None".into(),
            label_style: LabelStyle::Outline,
            is_label_bold: false,
            label_font: "Liberation Sans".into(),
        }
    }
}

/// Reads entry parameters. Absent keys take the defaults, unknown keys are ignored.
pub(crate) struct Reader<'a> {
    pub(crate) params: &'a Map<String, Value>,
}

impl Reader<'_> {
    pub(crate) fn text(&self, key: &str, default: &str) -> Result<String, PlanError> {
        match self.params.get(key) {
            None | Some(Value::Null) => Ok(default.to_string()),
            Some(v) => v.as_str().map(String::from).ok_or_else(|| PlanError::invalid(key, format!("must be text, got {v}"))),
        }
    }

    pub(crate) fn choice<T: Copy>(&self, key: &str, default: T, options: &[(&str, T)]) -> Result<T, PlanError> {
        match self.params.get(key) {
            None | Some(Value::Null) => Ok(default),
            Some(v) => {
                let names: Vec<&str> = options.iter().map(|(n, _)| *n).collect();
                v.as_str()
                    .and_then(|s| options.iter().find(|(n, _)| *n == s).map(|(_, t)| *t))
                    .ok_or_else(|| PlanError::invalid(key, format!("must be one of {}, got {v}", names.join(", "))))
            }
        }
    }

    pub(crate) fn boolean(&self, key: &str, default: bool) -> Result<bool, PlanError> {
        match self.params.get(key) {
            None | Some(Value::Null) => Ok(default),
            Some(v) => v.as_bool().ok_or_else(|| PlanError::invalid(key, format!("must be true or false, got {v}"))),
        }
    }

    pub(crate) fn number(&self, key: &str, default: f64) -> Result<f64, PlanError> {
        match self.params.get(key) {
            None | Some(Value::Null) => Ok(default),
            Some(v) => v
                .as_f64()
                .filter(|n| n.is_finite())
                .ok_or_else(|| PlanError::invalid(key, format!("must be a number, got {v}"))),
        }
    }
}

pub(crate) fn at_least(field: &str, value: f64, min: f64) -> Result<f64, PlanError> {
    if value < min {
        return Err(PlanError::invalid(field, format!("must be at least {min}, got {value}")));
    }
    Ok(value)
}

pub(crate) fn angle(field: &str, value: f64, min: f64, max: f64) -> Result<f64, PlanError> {
    if !(min..=max).contains(&value) {
        return Err(PlanError::invalid(field, format!("must be from {min} to {max} degrees, got {value}")));
    }
    Ok(value)
}

pub(crate) fn count(field: &str, value: f64) -> Result<u32, PlanError> {
    if value < 1.0 || value.fract() != 0.0 || value > 64.0 {
        return Err(PlanError::invalid(field, format!("must be a whole number from 1 to 64, got {value}")));
    }
    Ok(value as u32)
}

pub(crate) fn positive(field: &str, value: f64) -> Result<f64, PlanError> {
    if value <= 0.0 {
        return Err(PlanError::invalid(field, format!("must be more than 0, got {value}")));
    }
    Ok(value)
}

/// A size in bases: more than 0, in steps of a half.
pub(crate) fn half_steps(field: &str, value: f64) -> Result<f64, PlanError> {
    if value <= 0.0 || (value * 2.0).fract() != 0.0 {
        return Err(PlanError::invalid(field, format!("must be a positive multiple of 0.5, got {value}")));
    }
    Ok(value)
}

pub fn parse_object(params: &Value) -> Result<&Map<String, Value>, PlanError> {
    params.as_object().ok_or_else(|| PlanError::invalid("params", "must be a JSON object"))
}

impl BinInput {
    pub fn parse(params: &Value) -> Result<BinInput, PlanError> {
        let r = Reader { params: parse_object(params)? };
        let d = BinInput::default();
        let layout = super::compartments::parse_layout(&r.text("compartmentPockets", "")?)?;
        let input = BinInput {
            base_width: at_least("baseWidth", r.number("baseWidth", d.base_width)?, BASE_UNIT_MIN)?,
            base_length: at_least("baseLength", r.number("baseLength", d.base_length)?, BASE_UNIT_MIN)?,
            height_unit: at_least("heightUnit", r.number("heightUnit", d.height_unit)?, HEIGHT_UNIT_MIN)?,
            xy_clearance: at_least("xyClearance", r.number("xyClearance", d.xy_clearance)?, 0.0)?,
            bin_width: half_steps("binWidth", r.number("binWidth", d.bin_width)?)?,
            bin_length: half_steps("binLength", r.number("binLength", d.bin_length)?)?,
            bin_height: at_least("binHeight", r.number("binHeight", d.bin_height)?, 0.0)?,
            is_half_grid: r.boolean("isHalfGrid", d.is_half_grid)?,
            generate_base: r.boolean("generateBase", d.generate_base)?,
            generate_body: r.boolean("generateBody", d.generate_body)?,
            has_custom_shape: r.boolean("hasCustomShape", d.has_custom_shape)?,
            shape_cells: super::shape::parse(&r.text("shapeCells", "")?).map_err(|e| PlanError::invalid("shapeCells", e))?,
            has_creases: r.boolean("hasCreases", d.has_creases)?,
            crease_depth: positive("creaseDepth", r.number("creaseDepth", d.crease_depth)?)?,
            crease_min_length: positive("creaseMinLength", r.number("creaseMinLength", d.crease_min_length)?)?,
            crease_max_panel_length: positive("creaseMaxPanelLength", r.number("creaseMaxPanelLength", d.crease_max_panel_length)?)?,
            crease_min_height: at_least("creaseMinHeight", r.number("creaseMinHeight", d.crease_min_height)?, 0.0)?,
            has_joint_origins: r.boolean("hasJointOrigins", d.has_joint_origins)?,
            placement: r.choice("placement", d.placement, &[("Snap to free spot", Placement::FreeSpot), ("Center on origin", Placement::CenterOnOrigin)])?,
            occupied: vec![],
            spot: None,
            is_preview: false,
            bin_type: r.choice("binType", d.bin_type, &[("Hollow", BinType::Hollow), ("Shelled", BinType::Shelled), ("Solid", BinType::Solid)])?,
            fill_height: at_least("solidFillHeight", r.number("solidFillHeight", d.fill_height)?, 0.0)?,
            holder: super::holder::Holder::parse(&r.text("holder", "None")?)?,
            holder_width: positive("holderWidth", r.number("holderWidth", d.holder_width)?)?,
            holder_length: positive("holderLength", r.number("holderLength", d.holder_length)?)?,
            holder_depth: at_least("holderDepth", r.number("holderDepth", d.holder_depth)?, 0.0)?,
            holder_wall: at_least("holderWall", r.number("holderWall", d.holder_wall)?, super::holder::MIN_WALL)?,
            has_lip: r.boolean("hasLip", d.has_lip)?,
            wall_thickness: r.number("wallThickness", d.wall_thickness)?,
            lip_type: r.choice("lipType", d.lip_type, &[("Light", LipType::Light), ("Full", LipType::Full)])?,
            is_lip_top_trimmed: r.boolean("isLipTopTrimmed", d.is_lip_top_trimmed)?,
            has_lip_notches: r.boolean("hasLipNotches", d.has_lip_notches)?,
            lid_type: {
                use super::lid::LidType;
                r.choice("lidType", d.lid_type, &[("None", LidType::None), ("Flat", LidType::Flat), ("Stackable", LidType::Stackable)])?
            },
            lid_fit: {
                use super::lid::{LID_FIT_MAX, LID_FIT_MIN};
                let fit = r.number("lidFit", d.lid_fit)?;
                if !(LID_FIT_MIN..=LID_FIT_MAX).contains(&fit) {
                    return Err(PlanError::invalid("lidFit", format!("must be from {LID_FIT_MIN} to {LID_FIT_MAX} mm, got {fit}")));
                }
                fit
            },
            label_text_size: at_least("labelTextSize", r.number("labelTextSize", d.label_text_size)?, 0.0)?,
            overhang: if r.boolean("hasOverhang", false)? {
                let side = |key: &str| -> Result<f64, PlanError> {
                    let v = at_least(key, r.number(key, 0.0)?, 0.0)?;
                    if v > MAX_OVERHANG {
                        return Err(PlanError::invalid(key, format!("must be at most {MAX_OVERHANG} mm")));
                    }
                    Ok(v)
                };
                Overhang { left: side("overhangLeft")?, right: side("overhangRight")?, front: side("overhangFront")?, back: side("overhangBack")? }
            } else {
                Overhang::default()
            },
            is_shell_rounded: r.boolean("isShellRounded", d.is_shell_rounded)?,
            holes: super::holes::Holes {
                screws: r.boolean("hasScrewHoles", d.holes.screws)?,
                screw_diameter: positive("screwHoleDiameter", r.number("screwHoleDiameter", d.holes.screw_diameter)?)?,
                magnets: r.boolean("hasMagnetCutouts", d.holes.magnets)?,
                magnet_tabs: r.boolean("hasMagnetCutoutsTabs", d.holes.magnet_tabs)?,
                magnet_diameter: positive("magnetCutoutDiameter", r.number("magnetCutoutDiameter", d.holes.magnet_diameter)?)?,
                magnet_depth: positive("magnetCutoutDepth", r.number("magnetCutoutDepth", d.holes.magnet_depth)?)?,
            },
            // A drawn layout sets the compartment grid.
            compartments_x: match layout.grid {
                Some((columns, _)) => columns,
                None => count("compartmentsX", r.number("compartmentsX", d.compartments_x as f64)?)?,
            },
            compartments_y: match layout.grid {
                Some((_, rows)) => rows,
                None => count("compartmentsY", r.number("compartmentsY", d.compartments_y as f64)?)?,
            },
            compartment_pockets: layout.pockets,
            tab_top_offset: at_least("tabTopOffset", r.number("tabTopOffset", d.tab_top_offset)?, 0.0)?,
            has_scoop: r.boolean("hasScoop", d.has_scoop)?,
            scoop_max_radius: positive("scoopMaxRadius", r.number("scoopMaxRadius", d.scoop_max_radius)?)?,
            has_tab: r.boolean("hasTab", d.has_tab)?,
            tab_length: half_steps("tabLength", r.number("tabLength", d.tab_length)?)?,
            tab_width: positive("tabWidth", r.number("tabWidth", d.tab_width)?)?,
            tab_position: at_least("tabPosition", r.number("tabPosition", d.tab_position)?, 0.0)?,
            tab_overhang_angle: angle("tabOverhangAngle", r.number("tabOverhangAngle", d.tab_overhang_angle)?, 10.0, 80.0)?,
            tab_top_angle: angle("tabTopAngle", r.number("tabTopAngle", d.tab_top_angle)?, 0.0, 60.0)?,
            is_tab_hollow: r.boolean("isTabHollow", d.is_tab_hollow)?,
            is_tab_open_through_sides: r.boolean("isTabOpenThroughSides", d.is_tab_open_through_sides)?,
            label_text: r.text("labelText", &d.label_text)?,
            label_icon: r.text("labelIcon", &d.label_icon)?,
            label_style: r.choice("labelStyle", d.label_style, &[("Outline", LabelStyle::Outline), ("Engraved", LabelStyle::Engraved), ("Embossed", LabelStyle::Embossed), ("Raised body", LabelStyle::RaisedBody), ("Inlaid body", LabelStyle::InlaidBody)])?,
            is_label_bold: r.boolean("isLabelBold", d.is_label_bold)?,
            label_font: r.text("labelFont", &d.label_font)?,
        };
        if input.bin_type == BinType::Shelled && input.generate_base && input.wall_thickness >= super::shell::MAX_SHELL_WALL {
            return Err(PlanError::invalid("wallThickness", format!("a shelled bin with feet takes walls thinner than {} mm", super::shell::MAX_SHELL_WALL)));
        }
        if input.wall_thickness <= 0.0 {
            return Err(PlanError::invalid("wallThickness", format!("must be more than 0, got {}", input.wall_thickness)));
        }
        // A hollow bin needs room for its cavity, one cavity corner radius across at least.
        let narrowest = (input.base_width * input.bin_width).min(input.base_length * input.bin_length) - input.xy_clearance * 2.0;
        if input.bin_type != BinType::Solid && input.generate_body && narrowest - input.wall_thickness * 2.0 <= 2.0 * BIN_BODY_CUTOUT_BOTTOM_FILLET_RADIUS {
            return Err(PlanError::invalid("wallThickness", format!("walls of {} mm leave no room inside the bin", input.wall_thickness)));
        }
        if input.has_custom_shape {
            let (columns, rows) = input.feet_grid_size();
            let cells = super::shape::normalize(&input.shape_cells, columns, rows);
            if let Some(error) = super::shape::shape_error(&cells) {
                return Err(PlanError::invalid("shapeCells", error));
            }
        }
        if input.overhang.any() {
            let refuse = |field: &str, what: &str| Err(PlanError::invalid(field, format!("{what} needs a bin without overhang")));
            if input.has_custom_shape && input.shape_feet().is_some() {
                return refuse("hasOverhang", "a custom shape");
            }
            if input.lid_type != super::lid::LidType::None {
                return refuse("lidType", "a lid");
            }
            if input.has_lip && input.has_lip_notches {
                return refuse("hasLipNotches", "lip notches");
            }
            if input.bin_type == BinType::Shelled {
                return refuse("binType", "a shelled bin");
            }
        }
        if input.lid_type != super::lid::LidType::None {
            if !(input.has_lip && input.generate_body) {
                return Err(PlanError::invalid("lidType", "a lid sits on the lip: turn on the lip"));
            }
            if input.has_custom_shape && input.shape_feet().is_some() {
                return Err(PlanError::invalid("lidType", "a lid needs a rectangular bin"));
            }
            let whole = |v: f64| v.fract() == 0.0;
            if input.lid_type == super::lid::LidType::Stackable && !(whole(input.bin_width) && whole(input.bin_length)) {
                return Err(PlanError::invalid("lidType", "a stackable lid needs a bin of whole bases"));
            }
        }
        if !input.generate_base && !input.generate_body {
            return Err(PlanError::invalid("generateBody", "a bin needs its base, its body or both"));
        }
        if input.bin_type == BinType::Solid && input.fill_height > 0.0 {
            let (lowest, top) = (input.lowest_fill_height(), input.wall_top_height());
            if input.fill_height < lowest || input.fill_height >= top {
                return Err(PlanError::invalid("solidFillHeight", format!("must be 0 (filled to the top) or from {} mm to below the top of the walls at {} mm", super::dim::format_number(lowest), super::dim::format_number(top))));
            }
        }
        if input.xy_clearance * 2.0 >= input.base_width.min(input.base_length) {
            return Err(PlanError::invalid("xyClearance", "leaves no room for the bin"));
        }
        if input.holder_pocket().is_some() {
            super::holder::pocket_depth(&input)?;
            super::holder::layout(&input)?;
        }
        Ok(input)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn field_of(err: PlanError) -> String {
        match err {
            PlanError::InvalidInput { field, .. } => field,
            other => panic!("expected invalid input, got {other:?}"),
        }
    }

    #[test]
    fn a_drawn_layout_sets_the_compartments_and_labels_them_in_reading_order() {
        let input = BinInput::parse(&json!({"binWidth": 3, "binLength": 2, "compartmentsX": 1, "compartmentPockets": "AAB/CDB; D: Nuts", "labelText": "M3; M4; M5"})).unwrap();
        assert_eq!((input.compartments_x, input.compartments_y), (3, 2));
        // By column, then row: C, A, D, B. A, B and C take the label text in reading order.
        let labels: Vec<String> = input.compartment_labels().into_iter().map(|(t, _)| t).collect();
        assert_eq!(labels, ["M5", "M3", "Nuts", "M4"]);
    }

    #[test]
    fn a_solid_bin_filled_part_way_is_built_hollow_above_the_fill() {
        // 2x1x6: the walls end at 6 * 7 = 42 mm, the fill at 20 mm leaves a 22 mm deep cavity.
        let input = BinInput::parse(&json!({"binWidth": 2, "binHeight": 6, "binType": "Solid", "solidFillHeight": 20, "hasScoop": true, "hasTab": true})).unwrap();
        assert_eq!(input.fill_depth(), Some(22.0));
        let built = input.as_built();
        assert_eq!(built.bin_type, BinType::Hollow);
        assert_eq!((built.compartments_x, built.compartments_y, built.has_scoop, built.has_tab), (1, 1, false, false));
        assert_eq!(built.compartment_pockets[0].depth, Some(22.0));
        // Zero fills it to the top.
        let full = BinInput::parse(&json!({"binType": "Solid"})).unwrap();
        assert_eq!((full.fill_depth(), full.as_built().bin_type), (None, BinType::Solid));
        // Only a solid bin takes it.
        assert_eq!(BinInput::parse(&json!({"solidFillHeight": 20})).unwrap().fill_depth(), None);
    }

    #[test]
    fn a_fill_height_stays_between_the_floor_and_the_top_of_the_walls() {
        for height in [5.0, 42.0, 50.0] {
            let err = BinInput::parse(&json!({"binHeight": 6, "binType": "Solid", "solidFillHeight": height})).unwrap_err();
            assert_eq!(field_of(err), "solidFillHeight");
        }
        assert!(BinInput::parse(&json!({"binHeight": 6, "binType": "Solid", "solidFillHeight": 6})).is_ok());
    }

    #[test]
    fn empty_params_take_the_defaults() {
        assert_eq!(BinInput::parse(&json!({})).unwrap(), BinInput::default());
    }

    #[test]
    fn given_values_win_and_unknown_keys_are_ignored() {
        let input = BinInput::parse(&json!({"binWidth": 1.5, "binHeight": 3, "labelText": "x"})).unwrap();
        assert_eq!(input.bin_width, 1.5);
        assert_eq!(input.bin_height, 3.0);
        assert_eq!(input.base_width, 42.0);
    }

    #[test]
    fn zero_bases_are_refused() {
        assert_eq!(field_of(BinInput::parse(&json!({"binWidth": 0})).unwrap_err()), "binWidth");
    }

    #[test]
    fn non_half_steps_are_refused() {
        assert_eq!(field_of(BinInput::parse(&json!({"binLength": 1.25})).unwrap_err()), "binLength");
    }

    #[test]
    fn negative_clearance_is_refused() {
        assert_eq!(field_of(BinInput::parse(&json!({"xyClearance": -0.1})).unwrap_err()), "xyClearance");
    }

    #[test]
    fn small_base_unit_is_refused() {
        assert_eq!(field_of(BinInput::parse(&json!({"baseWidth": 5})).unwrap_err()), "baseWidth");
    }

    #[test]
    fn non_numbers_are_refused() {
        assert_eq!(field_of(BinInput::parse(&json!({"heightUnit": "7"})).unwrap_err()), "heightUnit");
    }

    #[test]
    fn a_bin_needs_base_or_body() {
        let err = BinInput::parse(&json!({"generateBase": false, "generateBody": false})).unwrap_err();
        assert_eq!(field_of(err), "generateBody");
        assert!(!BinInput::parse(&json!({"generateBody": false})).unwrap().generate_body);
    }

    #[test]
    fn booleans_must_be_booleans() {
        assert_eq!(field_of(BinInput::parse(&json!({"isHalfGrid": 1})).unwrap_err()), "isHalfGrid");
    }

    #[test]
    fn bin_type_is_a_choice() {
        assert_eq!(BinInput::parse(&json!({"binType": "Solid"})).unwrap().bin_type, BinType::Solid);
        assert_eq!(field_of(BinInput::parse(&json!({"binType": "Round"})).unwrap_err()), "binType");
    }

    #[test]
    fn walls_that_leave_no_inside_are_refused() {
        let err = BinInput::parse(&json!({"binWidth": 0.5, "wallThickness": 9})).unwrap_err();
        assert_eq!(field_of(err), "wallThickness");
        assert!(BinInput::parse(&json!({"binWidth": 0.5, "wallThickness": 9, "binType": "Solid"})).is_ok());
    }

    #[test]
    fn a_creased_bin_has_one_compartment_and_a_solid_tab() {
        let tall = BinInput::parse(&json!({"binWidth": 1, "binLength": 4, "binHeight": 10, "compartmentsX": 2, "isTabHollow": true})).unwrap();
        assert_eq!(tall.crease_sides().len(), 2);
        let built = tall.as_built();
        assert_eq!((built.compartments_x, built.compartments_y, built.is_tab_hollow), (1, 1, false));
        // Too low, solid, or turned off: no creases, and the input stays as it is.
        for params in [json!({"binLength": 4, "binHeight": 9}), json!({"binLength": 4, "binHeight": 10, "binType": "Solid"}), json!({"binLength": 4, "binHeight": 10, "hasCreases": false})] {
            let input = BinInput::parse(&params).unwrap();
            assert!(input.crease_sides().is_empty(), "{params}");
            assert_eq!(input.as_built(), input);
        }
    }

    #[test]
    fn a_preview_leaves_out_layout_and_shape_text_being_typed() {
        let typing = json!({"compartmentsX": 3, "compartmentPockets": "0,0,2,", "hasCustomShape": true, "shapeCells": "#./#?"});
        assert!(BinInput::parse(&typing).is_err());
        let input = BinInput::parse_for_preview(&typing).unwrap();
        assert!(input.compartment_pockets.is_empty());
        assert!(!input.has_custom_shape);
        // Other errors still fail the preview.
        assert_eq!(field_of(BinInput::parse_for_preview(&json!({"binWidth": 0.3})).unwrap_err()), "binWidth");
    }

    #[test]
    fn compartments_take_their_own_label_or_the_bins() {
        let input = BinInput::parse(&json!({"compartmentsX": 3, "compartmentsY": 1, "labelText": "All", "labelIcon": "Washer", "compartmentPockets": "1,0,1,1: Screws: Hex nut; 2,0,1,1:: None"})).unwrap();
        let labels: Vec<(String, Option<&str>)> = input.compartment_labels().into_iter().map(|(t, i)| (t, i.map(|i| i.name))).collect();
        assert_eq!(labels, [("All".to_string(), Some("Washer")), ("Screws".to_string(), Some("Hex nut")), ("All".to_string(), None)]);
    }

    #[test]
    fn a_label_text_with_semicolons_labels_the_compartments_in_reading_order() {
        let labels = |params: serde_json::Value| -> Vec<String> { BinInput::parse(&params).unwrap().compartment_labels().into_iter().map(|(t, _)| t).collect() };
        // 3 by 2: compartment order is by column then row, (0,0), (0,1), (1,0)...; reading order is
        // the back row (y = 1) left to right, then the front row.
        let grid = labels(json!({"compartmentsX": 3, "compartmentsY": 2, "labelText": "M3; M4; M5; Nuts; Washers; Springs"}));
        assert_eq!(grid, ["Nuts", "M3", "Washers", "M4", "Springs", "M5"]);
        // An empty entry and the compartments past the last one get no text.
        assert_eq!(labels(json!({"compartmentsX": 3, "labelText": "A;;"})), ["A", "", ""]);
        assert_eq!(labels(json!({"compartmentsX": 3, "labelText": "A; B"})), ["A", "B", ""]);
        // Without a semicolon one text labels them all.
        assert_eq!(labels(json!({"compartmentsX": 2, "labelText": "All"})), ["All", "All"]);
        // A merged compartment counts in the row of its back edge; its own label comes first.
        let merged = labels(json!({"compartmentsX": 3, "compartmentsY": 2, "labelText": "A; B; C; D; E", "compartmentPockets": "2,0,1,2; 0,0,1,1: Own"}));
        // Reading order of the unlabelled ones: (0,1) A, (1,1) B, (2,0)+2 rows C, (1,0) D.
        assert_eq!(merged, ["Own", "A", "D", "B", "C"]);
        // The label text fills only the compartments without a label of their own.
        let mixed = labels(json!({"compartmentsX": 2, "compartmentsY": 3, "labelText": "M3;M1", "compartmentPockets": "0,0,1,2:L1;0,2,1,1:L2;1,2,1,1:L3;"}));
        // Compartment order (0,0) (0,2) (1,0) (1,1) (1,2): the right column's middle gets M3, its front M1.
        assert_eq!(mixed, ["L1", "L2", "M1", "M3", "L3"]);
    }

    #[test]
    fn non_object_params_are_refused() {
        assert_eq!(field_of(BinInput::parse(&json!([1])).unwrap_err()), "params");
    }
}

#[cfg(test)]
pub(crate) mod schema_tests {
    use super::*;
    use serde_json::json;

    /// The defaults of an entry's input schema, with `$ref`s to the top-level `$defs` resolved.
    pub(crate) fn schema_defaults(entry: &str) -> Map<String, Value> {
        let manifest: Value = serde_json::from_str(include_str!("../../../gridfinity-generator/plugin.json")).unwrap();
        let entry = manifest["runtime"]["entries"].as_array().unwrap().iter().find(|e| e["name"] == entry).unwrap();
        let mut defaults = Map::new();
        for (key, property) in entry["input_schema"]["properties"].as_object().unwrap() {
            // Not a design input: the lib reads it, to build a stored part again.
            if key == crate::parts::REPLACE {
                continue;
            }
            let mut property = property.clone();
            if let Some(name) = property.get("$ref").and_then(Value::as_str).and_then(|r| r.strip_prefix("#/$defs/")) {
                let mut resolved = manifest["$defs"][name].clone();
                for (k, v) in property.as_object().unwrap() {
                    resolved[k] = v.clone();
                }
                property = resolved;
            }
            if let Some(default) = property.get("default") {
                defaults.insert(key.clone(), default.clone());
            }
        }
        defaults
    }

    #[test]
    fn schema_defaults_equal_the_rust_defaults() {
        let defaults = schema_defaults("bin");
        assert!(!defaults.is_empty());
        // Parsing the schema defaults gives the Rust defaults: every default is read, and agrees.
        assert_eq!(BinInput::parse(&Value::Object(defaults.clone())).unwrap(), BinInput::default());
        // And each schema default changes the input when it is changed, so none is ignored.
        for key in defaults.keys() {
            let mut changed = defaults.clone();
            changed[key] = match &defaults[key] {
                Value::Bool(b) => json!(!b),
                Value::Number(n) => json!(n.as_f64().unwrap() + 1.0),
                Value::String(s) if s == "Hollow" => json!("Solid"),
                Value::String(s) if s == "Light" => json!("Full"),
                Value::String(s) if s.is_empty() => json!("0,0,1,1,5"),
                Value::String(s) if s == "None" && key == "holder" => json!("AA batteries"),
                Value::String(s) if s == "None" && key == "lidType" => json!("Flat"),
                Value::String(s) if s == "None" => json!("Hex nut"),
                Value::String(s) if s == "Outline" => json!("Engraved"),
                Value::String(s) if s == "Liberation Sans" => json!("Helvetica"),
                Value::String(s) if s == "Snap to free spot" => json!("Center on origin"),
                other => panic!("no change for {key}: {other}"),
            };
            // The sides count only with the overhang on.
            if key.starts_with("overhang") {
                changed["hasOverhang"] = json!(true);
            }
            if key == "hasOverhang" {
                changed["overhangLeft"] = json!(5);
            }
            assert_ne!(BinInput::parse(&Value::Object(changed)).ok(), Some(BinInput::default()), "{key} is not read");
        }
    }
}
