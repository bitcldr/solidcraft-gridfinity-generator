//! Label icons: the Fusion add-in's SVG drawings, embedded in the component. Each path is
//! polygons and full circles (two half-circle arcs), which the label draws with sketch lines and
//! circles: inserting an SVG needs the `file` command group.

pub struct Icon {
    /// As the dialog shows it: "Hex nut".
    pub name: &'static str,
    pub svg: &'static str,
}

/// One closed loop of an icon, in SVG units (y down).
#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    Polygon(Vec<[f64; 2]>),
    Circle { center: [f64; 2], radius: f64 },
}

impl Icon {
    /// The loops of the icon's path.
    pub fn shapes(&self) -> Vec<Shape> {
        let d = self.svg.split(" d=\"").nth(1).and_then(|s| s.split('"').next()).unwrap_or("");
        d.split('M')
            .filter(|s| !s.trim().is_empty())
            .filter_map(|sub| {
                let numbers: Vec<f64> = sub
                    .split(|c: char| c.is_ascii_alphabetic() || c == ',' || c.is_whitespace())
                    .filter(|s| !s.is_empty())
                    .filter_map(|s| s.parse().ok())
                    .collect();
                if sub.contains('A') {
                    // M start, A rx ry rotation large sweep end, A ... back to the start.
                    let (start, radius, end) = ([numbers[0], numbers[1]], numbers[2], [numbers[7], numbers[8]]);
                    Some(Shape::Circle { center: [(start[0] + end[0]) / 2.0, (start[1] + end[1]) / 2.0], radius })
                } else {
                    Some(Shape::Polygon(numbers.chunks(2).filter(|c| c.len() == 2).map(|c| [c[0], c[1]]).collect()))
                }
            })
            .collect()
    }

    /// Bounds of the drawing: min x, min y, max x, max y in SVG units.
    pub fn bounds(&self) -> [f64; 4] {
        let mut b = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
        for shape in self.shapes() {
            let (lo, hi) = match &shape {
                Shape::Polygon(points) => (
                    [points.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min), points.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min)],
                    [points.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max), points.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max)],
                ),
                Shape::Circle { center, radius } => ([center[0] - radius, center[1] - radius], [center[0] + radius, center[1] + radius]),
            };
            b = [b[0].min(lo[0]), b[1].min(lo[1]), b[2].max(hi[0]), b[3].max(hi[1])];
        }
        b
    }

    /// The drawing's width per unit of height.
    pub fn aspect(&self) -> f64 {
        let b = self.bounds();
        (b[2] - b[0]) / (b[3] - b[1])
    }
}

pub const ICONS: &[Icon] = &[
    Icon { name: "Button head phillips screw", svg: include_str!("../../assets/label-icons/button-head-phillips-screw.svg") },
    Icon { name: "Button head phillips self tapping screw", svg: include_str!("../../assets/label-icons/button-head-phillips-self-tapping-screw.svg") },
    Icon { name: "Button head screw", svg: include_str!("../../assets/label-icons/button-head-screw.svg") },
    Icon { name: "Button head self tapping screw", svg: include_str!("../../assets/label-icons/button-head-self-tapping-screw.svg") },
    Icon { name: "Button head slotted screw", svg: include_str!("../../assets/label-icons/button-head-slotted-screw.svg") },
    Icon { name: "Countersunk phillips screw", svg: include_str!("../../assets/label-icons/countersunk-phillips-screw.svg") },
    Icon { name: "Countersunk phillips self tapping screw", svg: include_str!("../../assets/label-icons/countersunk-phillips-self-tapping-screw.svg") },
    Icon { name: "Countersunk screw", svg: include_str!("../../assets/label-icons/countersunk-screw.svg") },
    Icon { name: "Countersunk self tapping screw", svg: include_str!("../../assets/label-icons/countersunk-self-tapping-screw.svg") },
    Icon { name: "Countersunk slotted screw", svg: include_str!("../../assets/label-icons/countersunk-slotted-screw.svg") },
    Icon { name: "Grub screw", svg: include_str!("../../assets/label-icons/grub-screw.svg") },
    Icon { name: "Heat-set insert", svg: include_str!("../../assets/label-icons/heat-set-insert.svg") },
    Icon { name: "Hex bolt", svg: include_str!("../../assets/label-icons/hex-bolt.svg") },
    Icon { name: "Hex locknut", svg: include_str!("../../assets/label-icons/hex-locknut.svg") },
    Icon { name: "Hex nut", svg: include_str!("../../assets/label-icons/hex-nut.svg") },
    Icon { name: "Socket head screw", svg: include_str!("../../assets/label-icons/socket-head-screw.svg") },
    Icon { name: "Square nut", svg: include_str!("../../assets/label-icons/square-nut.svg") },
    Icon { name: "Washer", svg: include_str!("../../assets/label-icons/washer.svg") },
];

/// The icon of that name; `None` for "None" or an unknown name.
pub fn icon(name: &str) -> Option<&'static Icon> {
    ICONS.iter().find(|i| i.name == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_are_found_by_their_dialog_name() {
        let hex = icon("Hex nut").unwrap();
        assert!(hex.svg.contains("<svg"));
        assert!(icon("None").is_none());
        assert_eq!(ICONS.len(), 18);
    }

    #[test]
    fn paths_are_polygons_and_circles() {
        let hex = icon("Hex nut").unwrap();
        let shapes = hex.shapes();
        assert_eq!(shapes.len(), 2);
        assert!(matches!(&shapes[0], Shape::Polygon(p) if p.len() == 6));
        assert_eq!(shapes[1], Shape::Circle { center: [50.0, 50.0], radius: 22.0 });
        // Matches what SolidCraft measured when inserting the drawing.
        assert!((hex.aspect() - 1.154734).abs() < 1e-5);
        assert!((icon("Grub screw").unwrap().aspect() - 1.444444).abs() < 1e-5);
        assert!((icon("Washer").unwrap().aspect() - 1.0).abs() < 1e-9);
        // The icons drawn for this plugin: a side view and a top view.
        assert_eq!(icon("Hex bolt").unwrap().shapes().len(), 2);
        let insert = icon("Heat-set insert").unwrap().shapes();
        assert!(matches!(&insert[0], Shape::Polygon(p) if p.len() == 22));
        assert_eq!(insert[2], Shape::Circle { center: [66.5, 50.0], radius: 11.0 });
    }
}
