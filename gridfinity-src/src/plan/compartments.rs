//! Compartments: a uniform grid of pockets, or a custom layout of merged ones (port of
//! `compartmentLayout.py` and the compartment part of `binBodyGenerator.createGridfinityBinBody`).
//!
//! The custom layout is text, because the dialog cannot edit a list: pockets separated by `;`,
//! each `x,y,width,length` in grid cells, with an optional depth in mm from the bin top, for
//! example `0,0,2,1; 2,0,1,2,10`. A pocket may add its own label text and icon after a colon each:
//! `0,0,2,1: M3 screws: Hex nut`. A compartment without a label shows the bin's label text, one
//! without an icon the bin's icon; the icon `None` leaves it out.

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

/// Reads the layout text. An empty text is no custom pockets.
pub fn parse_pockets(text: &str) -> Result<Vec<Pocket>, PlanError> {
    let mut pockets = vec![];
    for item in text.split(';').map(str::trim).filter(|s| !s.is_empty()) {
        let mut sections = item.splitn(3, ':').map(str::trim);
        let geometry = sections.next().unwrap_or_default();
        let label = sections.next().unwrap_or_default().to_string();
        let icon = match sections.next().filter(|s| !s.is_empty()) {
            None => None,
            Some(name) => Some(icon_name(name).ok_or_else(|| PlanError::invalid("compartmentPockets", format!("`{name}` is not a label icon")))?),
        };
        let parts: Vec<&str> = geometry.split(',').map(str::trim).collect();
        let bad = || PlanError::invalid("compartmentPockets", format!("`{item}` is not x,y,width,length or x,y,width,length,depth"));
        if parts.len() != 4 && parts.len() != 5 {
            return Err(bad());
        }
        let n = |i: usize| parts[i].parse::<u32>().map_err(|_| bad());
        let depth = match parts.get(4) {
            Some(d) => Some(d.parse::<f64>().map_err(|_| bad())?).filter(|d| *d > 0.0),
            None => None,
        };
        pockets.push(Pocket { x: n(0)?, y: n(1)?, width: n(2)?, length: n(3)?, depth, label, icon });
    }
    Ok(pockets)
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
}
