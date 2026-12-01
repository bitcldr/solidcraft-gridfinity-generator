//! Compartments: a uniform grid of pockets, or a custom layout of merged ones (port of
//! `compartmentLayout.py` and the compartment part of `binBodyGenerator.createGridfinityBinBody`).
//!
//! The custom layout is text, because the dialog cannot edit a list: pockets separated by `;`,
//! each `x,y,width,length` in grid cells, with an optional depth in mm from the bin top, for
//! example `0,0,2,1; 2,0,1,2,10`. A pocket may add its own label text and icon after a colon each:
//! `0,0,2,1: M3 screws: Hex nut`. A compartment without a label shows the bin's label text, one
//! without an icon the bin's icon; the icon `None` leaves it out.
//!
//! The layout can instead be drawn with letters, a row of cells at a time from the back, rows
//! separated by `/`: `AAB/CDB`. The cells of one letter make one compartment, which must be a
//! rectangle, and the drawing sets the compartment grid. A letter's depth, label and icon follow
//! in items of their own, as for a pocket: `AAB/CDB; C,15: Washers; D: M3: Hex nut`.

use super::PlanError;

#[derive(Debug, Clone, PartialEq)]
pub struct Pocket {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub length: u32,
    /// Depth in mm from the bin top; `None` for the full depth.
    pub depth: Option<f64>,
    /// Its own label text; empty for the bin's.
    pub label: String,
    /// Its own icon by name (`None` for no icon); `None` here for the bin's.
    pub icon: Option<String>,
}

impl Pocket {
    pub fn cell(x: u32, y: u32) -> Pocket {
        Pocket { x, y, width: 1, length: 1, depth: None, label: String::new(), icon: None }
    }

    fn cells(&self) -> impl Iterator<Item = (u32, u32)> + '_ {
        (self.x..self.x + self.width).flat_map(move |x| (self.y..self.y + self.length).map(move |y| (x, y)))
    }
}

/// The most cells a drawing may have along X or Y, as many as the compartment fields take.
pub const MAX_DRAWN_CELLS: usize = 64;

/// A parsed layout: its pockets, and with a drawing, the compartment grid it sets.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Layout {
    pub pockets: Vec<Pocket>,
    /// Columns and rows of a drawn layout.
    pub grid: Option<(u32, u32)>,
}

fn invalid(message: String) -> PlanError {
    PlanError::invalid("compartmentPockets", message)
}

/// Whether an item is a drawing: letters, with `/` between rows.
fn is_drawing(item: &str) -> bool {
    !item.contains([',', ':']) && item.chars().any(|c| c.is_ascii_alphabetic()) && item.chars().all(|c| c.is_ascii_alphabetic() || c == '/' || c.is_whitespace())
}

/// The compartments of a drawing, each with its letter. Rows run from the back; pocket `y` counts
/// from the front row, as in the `x,y,width,length` items.
fn parse_drawing(item: &str) -> Result<(Vec<(char, Pocket)>, u32, u32), PlanError> {
    let rows: Vec<Vec<char>> = item.split('/').map(|r| r.chars().filter(|c| !c.is_whitespace()).collect()).collect();
    let columns = rows[0].len();
    if rows.iter().any(|r| r.len() != columns || r.is_empty()) {
        return Err(invalid(format!("`{item}`: every row of the drawing needs the same number of letters")));
    }
    if columns > MAX_DRAWN_CELLS || rows.len() > MAX_DRAWN_CELLS {
        return Err(invalid(format!("`{item}`: a drawing takes at most {MAX_DRAWN_CELLS} cells along X and Y")));
    }
    let row_count = rows.len();
    let mut letters: Vec<char> = vec![];
    for c in rows.iter().flatten() {
        if !letters.contains(c) {
            letters.push(*c);
        }
    }
    let mut pockets = vec![];
    for letter in letters {
        let cells: Vec<(usize, usize)> = rows.iter().enumerate().flat_map(|(r, row)| row.iter().enumerate().filter(move |(_, c)| **c == letter).map(move |(x, _)| (x, r))).collect();
        let (min_x, max_x) = (cells.iter().map(|c| c.0).min().unwrap_or(0), cells.iter().map(|c| c.0).max().unwrap_or(0));
        let (min_r, max_r) = (cells.iter().map(|c| c.1).min().unwrap_or(0), cells.iter().map(|c| c.1).max().unwrap_or(0));
        if cells.len() != (max_x - min_x + 1) * (max_r - min_r + 1) {
            return Err(invalid(format!("`{letter}` is not a rectangle: the cells of one letter must make one")));
        }
        let pocket = Pocket { x: min_x as u32, y: (row_count - 1 - max_r) as u32, width: (max_x - min_x + 1) as u32, length: (max_r - min_r + 1) as u32, ..Pocket::cell(0, 0) };
        pockets.push((letter, pocket));
    }
    Ok((pockets, columns as u32, row_count as u32))
}

/// Reads the layout text: `x,y,width,length` items, or a drawing and its letters' items. An empty
/// text is no custom pockets.
pub fn parse_layout(text: &str) -> Result<Layout, PlanError> {
    let items: Vec<&str> = text.split(';').map(str::trim).filter(|s| !s.is_empty()).collect();
    let mut drawn: Option<(Vec<(char, Pocket)>, u32, u32)> = None;
    let mut pockets = vec![];
    for (i, item) in items.iter().enumerate() {
        if is_drawing(item) {
            if i > 0 || drawn.is_some() {
                return Err(invalid(format!("`{item}`: the drawing comes first, and only once")));
            }
            drawn = Some(parse_drawing(item)?);
            continue;
        }
        let mut sections = item.splitn(3, ':').map(str::trim);
        let geometry = sections.next().unwrap_or_default();
        let label = sections.next().unwrap_or_default().to_string();
        let icon = match sections.next().filter(|s| !s.is_empty()) {
            None => None,
            Some(name) => Some(icon_name(name).ok_or_else(|| invalid(format!("`{name}` is not a label icon")))?),
        };
        let parts: Vec<&str> = geometry.split(',').map(str::trim).collect();
        let depth_of = |text: Option<&&str>, bad: &dyn Fn() -> PlanError| -> Result<Option<f64>, PlanError> {
            match text {
                Some(d) => Ok(Some(d.parse::<f64>().map_err(|_| bad())?).filter(|d| *d > 0.0)),
                None => Ok(None),
            }
        };
        if let Some((letters, _, _)) = drawn.as_mut() {
            let bad = || invalid(format!("`{item}` is not a letter of the drawing, or a letter and a depth"));
            let letter = parts[0].chars().next().filter(|_| parts[0].chars().count() == 1 && parts.len() <= 2).ok_or_else(bad)?;
            let pocket = letters.iter_mut().find(|(l, _)| *l == letter).map(|(_, p)| p).ok_or_else(|| invalid(format!("`{letter}` is not in the drawing")))?;
            pocket.depth = depth_of(parts.get(1), &bad)?;
            pocket.label = label;
            pocket.icon = icon;
            continue;
        }
        let bad = || invalid(format!("`{item}` is not x,y,width,length or x,y,width,length,depth"));
        if parts.len() != 4 && parts.len() != 5 {
            return Err(bad());
        }
        let n = |i: usize| parts[i].parse::<u32>().map_err(|_| bad());
        let depth = depth_of(parts.get(4), &bad)?;
        pockets.push(Pocket { x: n(0)?, y: n(1)?, width: n(2)?, length: n(3)?, depth, label, icon });
    }
    Ok(match drawn {
        Some((letters, columns, rows)) => Layout { pockets: letters.into_iter().map(|(_, p)| p).collect(), grid: Some((columns, rows)) },
        None => Layout { pockets, grid: None },
    })
}

/// Reads `x,y,width,length` items or a drawing, as `parse_layout`, for the pockets alone.
pub fn parse_pockets(text: &str) -> Result<Vec<Pocket>, PlanError> {
    parse_layout(text).map(|l| l.pockets)
}

/// An icon's name as the dialog lists it, from any case; `None` for no icon.
fn icon_name(name: &str) -> Option<String> {
    if name.eq_ignore_ascii_case("none") {
        return Some("None".into());
    }
    super::icons::ICONS.iter().map(|i| i.name).find(|n| n.eq_ignore_ascii_case(name)).map(String::from)
}

/// Pockets tiling a grid of the given size (`normalizePockets`). Pockets reaching past the grid
/// or overlapping an earlier one are dropped, cells left over become single cell pockets.
/// Sorted by column, then row, the order the uniform pattern uses.
pub fn normalize(pockets: &[Pocket], columns: u32, rows: u32) -> Vec<Pocket> {
    let mut taken = std::collections::HashSet::new();
    let mut result = vec![];
    for p in pockets {
        if p.width < 1 || p.length < 1 || p.x + p.width > columns || p.y + p.length > rows {
            continue;
        }
        if p.cells().any(|c| taken.contains(&c)) {
            continue;
        }
        taken.extend(p.cells());
        result.push(p.clone());
    }
    for x in 0..columns {
        for y in 0..rows {
            if !taken.contains(&(x, y)) {
                result.push(Pocket::cell(x, y));
            }
        }
    }
    result.sort_by_key(|p| (p.x, p.y));
    result
}

/// Every pocket a single cell of full depth, so one can be built and patterned.
pub fn is_uniform(pockets: &[Pocket]) -> bool {
    pockets.iter().all(|p| p.width == 1 && p.length == 1 && p.depth.is_none())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_pockets_with_and_without_depth() {
        let pockets = parse_pockets("0,0,2,1; 2, 0, 1, 2, 10").unwrap();
        assert_eq!(pockets, vec![Pocket { x: 0, y: 0, width: 2, length: 1, depth: None, label: String::new(), icon: None }, Pocket { x: 2, y: 0, width: 1, length: 2, depth: Some(10.0), label: String::new(), icon: None }]);
        assert!(parse_pockets("").unwrap().is_empty());
    }

    #[test]
    fn malformed_pockets_are_refused() {
        assert!(parse_pockets("0,0,2").is_err());
        assert!(parse_pockets("a,0,1,1").is_err());
    }

    #[test]
    fn left_over_cells_become_single_pockets() {
        let pockets = normalize(&parse_pockets("0,0,2,1; 2,0,1,2,10").unwrap(), 3, 2);
        assert_eq!(pockets.len(), 4);
        assert_eq!(pockets[0], Pocket { x: 0, y: 0, width: 2, length: 1, depth: None, label: String::new(), icon: None });
        assert_eq!(pockets[1], Pocket::cell(0, 1));
        assert_eq!(pockets[2], Pocket::cell(1, 1));
        assert!(!is_uniform(&pockets));
    }

    #[test]
    fn overlapping_or_outside_pockets_are_dropped() {
        let pockets = normalize(&parse_pockets("0,0,2,2; 1,1,1,1; 2,0,2,1").unwrap(), 3, 2);
        assert_eq!(pockets.len(), 3);
        assert_eq!(pockets[0].width, 2);
    }

    #[test]
    fn no_layout_is_a_uniform_grid() {
        let pockets = normalize(&[], 2, 3);
        assert_eq!(pockets.len(), 6);
        assert!(is_uniform(&pockets));
        assert_eq!((pockets[1].x, pockets[1].y), (0, 1));
    }

    #[test]
    fn a_pocket_may_have_its_own_label_and_icon() {
        let pockets = parse_pockets("0,0,2,1: M3 screws: hex NUT; 2,0,1,1,10: Washers; 2,1,1,1:: none").unwrap();
        assert_eq!((pockets[0].label.as_str(), pockets[0].icon.as_deref()), ("M3 screws", Some("Hex nut")));
        assert_eq!((pockets[1].label.as_str(), pockets[1].icon.as_deref(), pockets[1].depth), ("Washers", None, Some(10.0)));
        assert_eq!((pockets[2].label.as_str(), pockets[2].icon.as_deref()), ("", Some("None")));
        assert!(parse_pockets("0,0,1,1: A: Spanner").is_err());
    }

    #[test]
    fn a_drawing_makes_one_compartment_per_letter_and_sets_the_grid() {
        // A wide A and a tall B at the back, C and D in front of A.
        let layout = parse_layout("AAB/CDB").unwrap();
        assert_eq!(layout.grid, Some((3, 2)));
        assert_eq!(layout.pockets, vec![
            Pocket { x: 0, y: 1, width: 2, length: 1, ..Pocket::cell(0, 0) },
            Pocket { x: 2, y: 0, width: 1, length: 2, ..Pocket::cell(0, 0) },
            Pocket::cell(0, 0),
            Pocket::cell(1, 0),
        ]);
        let pockets = normalize(&layout.pockets, 3, 2);
        assert_eq!(pockets.len(), 4);
    }

    #[test]
    fn a_letter_takes_a_depth_a_label_and_an_icon() {
        let layout = parse_layout("AAB / CDB; C,15: Washers; D: M3: hex nut").unwrap();
        let c = &layout.pockets[2];
        assert_eq!((c.depth, c.label.as_str(), c.icon.as_deref()), (Some(15.0), "Washers", None));
        let d = &layout.pockets[3];
        assert_eq!((d.depth, d.label.as_str(), d.icon.as_deref()), (None, "M3", Some("Hex nut")));
        // Lower case letters are letters of their own.
        assert_eq!(parse_layout("aA").unwrap().pockets.len(), 2);
    }

    #[test]
    fn a_bad_drawing_is_refused() {
        for (text, message) in [
            ("AB/A", "same number"),
            ("ABA", "not a rectangle"),
            ("AA/AB", "not a rectangle"),
            ("AB; C: x", "not in the drawing"),
            ("AB; A,5,6", "not a letter"),
            ("0,0,1,1; AB", "comes first"),
        ] {
            match parse_layout(text) {
                Err(PlanError::InvalidInput { field, reason: m }) => {
                    assert_eq!(field, "compartmentPockets");
                    assert!(m.contains(message), "{text}: {m}");
                }
                other => panic!("{text}: {other:?}"),
            }
        }
        assert!(parse_layout(&["A".repeat(65)].join("")).is_err());
    }
}
