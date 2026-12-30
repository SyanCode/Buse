//! Parts on the plate: where they are, whether they fit, and what they look like from the side.

use serde::{Deserialize, Serialize};

use crate::mesh::{Bounds, Mesh, Point};

/// Width, depth and height the A1 mini can print, in mm.
pub const VOLUME: Point = [180.0, 180.0, 180.0];
const GAP: f32 = 4.0;
/// Rounding in the 3D view must not push a part that touches the edge out of the plate.
const TOLERANCE: f32 = 0.01;

/// The part keeps its lowest point on the plate, whatever its rotation.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Transform {
    pub x: f32,
    pub y: f32,
    /// A quaternion: x, y, z, w.
    pub rotation: [f32; 4],
    pub scale: f32,
}

impl Transform {
    pub const UPRIGHT: [f32; 4] = [0.0, 0.0, 0.0, 1.0];

    /// Refuses what cannot be a placement, and normalizes the rotation.
    pub fn checked(mut self) -> Option<Self> {
        let finite = [self.x, self.y, self.scale].iter().all(|v| v.is_finite());
        let length = self.rotation.iter().map(|v| v * v).sum::<f32>().sqrt();
        let sane = finite
            && (0.01..=100.0).contains(&self.scale)
            && self.x.abs() < 1000.0
            && self.y.abs() < 1000.0
            && (0.5..2.0).contains(&length);
        self.rotation = self.rotation.map(|v| v / length);
        sane.then_some(self)
    }

    fn turn(&self, p: Point) -> Point {
        let [qx, qy, qz, w] = self.rotation;
        let cross = |a: Point, b: Point| {
            [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ]
        };
        let q = [qx, qy, qz];
        let t = cross(q, p).map(|v| v * 2.0);
        let u = cross(q, t);
        [0, 1, 2].map(|axis| (p[axis] + w * t[axis] + u[axis]) * self.scale)
    }
}

/// The part as it will be printed, in plate coordinates.
pub fn place(mesh: &Mesh, transform: &Transform) -> Mesh {
    let mut placed = Mesh {
        triangles: mesh
            .triangles
            .iter()
            .map(|triangle| triangle.map(|point| transform.turn(point)))
            .collect(),
    };
    let lowest = placed.bounds().map_or(0.0, |bounds| bounds.min[2]);
    for point in placed.triangles.iter_mut().flatten() {
        *point = [
            point[0] + transform.x,
            point[1] + transform.y,
            point[2] - lowest,
        ];
    }
    placed
}

pub fn fits(bounds: &Bounds) -> bool {
    (0..3)
        .all(|axis| bounds.min[axis] >= -TOLERANCE && bounds.max[axis] <= VOLUME[axis] + TOLERANCE)
}

fn apart(a: &Bounds, b: &Bounds) -> bool {
    (0..2).any(|axis| a.max[axis] + GAP <= b.min[axis] || b.max[axis] + GAP <= a.min[axis])
}

/// Finds a free place for a part of this size, as close to the middle as possible.
pub fn free_place(size: Point, taken: &[Bounds]) -> (f32, f32) {
    const STEP: f32 = 5.0;
    let middle = (VOLUME[0] / 2.0, VOLUME[1] / 2.0);
    let (half_x, half_y) = (size[0] / 2.0, size[1] / 2.0);
    let steps = (middle.0 / STEP) as i32;
    let mut best: Option<(f32, (f32, f32))> = None;
    for column in -steps..=steps {
        for row in -steps..=steps {
            let (dx, dy) = (column as f32 * STEP, row as f32 * STEP);
            let (x, y) = (middle.0 + dx, middle.1 + dy);
            let spot = Bounds {
                min: [x - half_x, y - half_y, 0.0],
                max: [x + half_x, y + half_y, size[2].min(VOLUME[2])],
            };
            let distance = dx * dx + dy * dy;
            let closer = best.is_none_or(|(least, _)| distance < least);
            if closer && fits(&spot) && taken.iter().all(|other| apart(other, &spot)) {
                best = Some((distance, (x, y)));
            }
        }
    }
    best.map_or(middle, |(_, spot)| spot)
}

/// The shape seen from the front, as rows of filled spans from the plate up.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Silhouette {
    /// In mm.
    pub width: f32,
    pub height: f32,
    /// Spans as fractions of the width: `[from, to]`.
    pub rows: Vec<Vec<[f32; 2]>>,
}

pub fn silhouette(parts: &[Mesh]) -> Silhouette {
    const CELLS: usize = 96;
    let Some(bounds) = Bounds::of(parts.iter().flat_map(|part| &part.triangles).flatten()) else {
        return Silhouette::default();
    };
    let size = bounds.size();
    let cell = size[0].max(size[2]) / CELLS as f32;
    let columns = ((size[0] / cell).ceil() as usize).clamp(1, CELLS);
    let rows = ((size[2] / cell).ceil() as usize).clamp(1, CELLS);
    let mut filled = vec![false; columns * rows];
    for triangle in parts.iter().flat_map(|part| &part.triangles) {
        let flat = triangle.map(|p| [(p[0] - bounds.min[0]) / cell, p[2] / cell]);
        let low = |axis: usize| flat.iter().map(|p| p[axis]).fold(f32::MAX, f32::min);
        let high = |axis: usize| flat.iter().map(|p| p[axis]).fold(0.0, f32::max);
        for row in low(1).floor() as usize..=(high(1) as usize).min(rows - 1) {
            for column in low(0).floor() as usize..=(high(0) as usize).min(columns - 1) {
                let center = [column as f32 + 0.5, row as f32 + 0.5];
                if inside(center, flat) {
                    filled[row * columns + column] = true;
                }
            }
        }
    }
    let rows = filled.chunks(columns).map(|row| {
        let mut spans = Vec::new();
        let mut start = None;
        for column in 0..=columns {
            match (row.get(column).copied().unwrap_or(false), start) {
                (true, None) => start = Some(column),
                (false, Some(from)) => {
                    let share = |column: usize| column as f32 / columns as f32;
                    spans.push([share(from), share(column)]);
                    start = None;
                }
                _ => {}
            }
        }
        spans
    });
    Silhouette {
        width: size[0],
        height: size[2],
        rows: rows.collect(),
    }
}

fn inside(p: [f32; 2], [a, b, c]: [[f32; 2]; 3]) -> bool {
    let side =
        |a: [f32; 2], b: [f32; 2]| (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
    let sides = [side(a, b), side(b, c), side(c, a)];
    sides.iter().all(|side| *side >= 0.0) || sides.iter().all(|side| *side <= 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::tests::block;

    fn at(x: f32, y: f32, rotation: [f32; 4]) -> Transform {
        Transform {
            x,
            y,
            rotation,
            scale: 1.0,
        }
    }

    #[test]
    fn a_turned_part_still_sits_on_the_plate() {
        let part = block([-10.0, -5.0, -20.0], [10.0, 5.0, 20.0]);
        let half = std::f32::consts::FRAC_1_SQRT_2;
        let lying = place(&part, &at(90.0, 90.0, [half, 0.0, 0.0, half]));
        let bounds = lying.bounds().unwrap();
        assert!(bounds.min[2].abs() < 1e-4);
        assert!((bounds.size()[2] - 10.0).abs() < 1e-3);
        assert!((bounds.size()[1] - 40.0).abs() < 1e-3);
    }

    #[test]
    fn parts_outside_the_volume_do_not_fit() {
        let part = block([-10.0; 3], [10.0; 3]);
        let bounds = |x| {
            place(&part, &at(x, 90.0, Transform::UPRIGHT))
                .bounds()
                .unwrap()
        };
        assert!(fits(&bounds(10.0)));
        assert!(!fits(&bounds(9.0)));
        assert!(!fits(&bounds(171.0)));
    }

    #[test]
    fn a_new_part_does_not_land_on_another() {
        let size = [20.0, 20.0, 20.0];
        assert_eq!(free_place(size, &[]), (90.0, 90.0));
        let first = Bounds {
            min: [80.0, 80.0, 0.0],
            max: [100.0, 100.0, 20.0],
        };
        let (x, y) = free_place(size, &[first]);
        let second = Bounds {
            min: [x - 10.0, y - 10.0, 0.0],
            max: [x + 10.0, y + 10.0, 20.0],
        };
        assert!(apart(&first, &second) && fits(&second));
    }

    #[test]
    fn nonsense_placements_are_refused() {
        assert!(at(f32::NAN, 0.0, Transform::UPRIGHT).checked().is_none());
        assert!(at(0.0, 0.0, [0.0; 4]).checked().is_none());
        assert!(at(90.0, 90.0, Transform::UPRIGHT).checked().is_some());
    }

    #[test]
    fn a_table_is_wide_on_top() {
        let foot = block([40.0, 0.0, 0.0], [60.0, 20.0, 50.0]);
        let top = block([0.0, 0.0, 50.0], [100.0, 20.0, 60.0]);
        let shape = silhouette(&[foot, top]);
        let width = |row: &Vec<[f32; 2]>| row.iter().map(|[a, b]| b - a).sum::<f32>();
        assert!((width(&shape.rows[3]) - 0.2).abs() < 0.03);
        assert!((width(shape.rows.last().unwrap()) - 1.0).abs() < 0.03);
        assert_eq!((shape.width, shape.height), (100.0, 60.0));
    }
}
