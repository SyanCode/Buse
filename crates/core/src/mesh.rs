//! Triangles, and the files they come from. Every file is untrusted.

use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

pub type Point = [f32; 3];
pub type Triangle = [Point; 3];

pub const MAX_TRIANGLES: usize = 5_000_000;
pub const MAX_FILE: u64 = 512 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum ImportError {
    NotFound,
    /// STEP, G-code, or something else.
    Format {
        extension: String,
    },
    /// An already sliced file: it holds G-code Buse did not prepare.
    AlreadySliced,
    TooBig,
    Unreadable,
    Empty,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    pub triangles: Vec<Triangle>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bounds {
    pub min: Point,
    pub max: Point,
}

impl Bounds {
    pub fn of<'a>(points: impl Iterator<Item = &'a Point>) -> Option<Self> {
        let mut bounds: Option<Self> = None;
        for point in points {
            let bounds = bounds.get_or_insert(Self {
                min: *point,
                max: *point,
            });
            for axis in 0..3 {
                bounds.min[axis] = bounds.min[axis].min(point[axis]);
                bounds.max[axis] = bounds.max[axis].max(point[axis]);
            }
        }
        bounds
    }

    pub fn size(&self) -> Point {
        [0, 1, 2].map(|axis| self.max[axis] - self.min[axis])
    }
}

impl Mesh {
    pub fn bounds(&self) -> Option<Bounds> {
        Bounds::of(self.triangles.iter().flatten())
    }

    /// Checks the triangles and puts the middle of the part at the origin.
    pub(crate) fn centered(mut self) -> Result<Self, ImportError> {
        if self.triangles.len() > MAX_TRIANGLES {
            return Err(ImportError::TooBig);
        }
        let sane = |value: &f32| value.is_finite() && value.abs() < 1.0e6;
        if !self.triangles.iter().flatten().flatten().all(sane) {
            return Err(ImportError::Unreadable);
        }
        let bounds = self.bounds().ok_or(ImportError::Empty)?;
        if bounds.size().iter().all(|side| *side < 1.0e-6) {
            return Err(ImportError::Empty);
        }
        let middle = [0, 1, 2].map(|axis| (bounds.min[axis] + bounds.max[axis]) / 2.0);
        for point in self.triangles.iter_mut().flatten() {
            for axis in 0..3 {
                point[axis] -= middle[axis];
            }
        }
        Ok(self)
    }

    pub fn to_stl(&self) -> Vec<u8> {
        let mut file = Vec::with_capacity(84 + self.triangles.len() * 50);
        file.extend([0; 80]);
        file.extend((self.triangles.len() as u32).to_le_bytes());
        for triangle in &self.triangles {
            file.extend([0; 12]);
            for value in triangle.iter().flatten() {
                file.extend(value.to_le_bytes());
            }
            file.extend([0; 2]);
        }
        file
    }

    pub fn from_stl(file: &[u8]) -> Result<Self, ImportError> {
        let count = file
            .get(80..84)
            .map(|count| u32::from_le_bytes([count[0], count[1], count[2], count[3]]) as usize);
        // A text file starts with "solid", but so do some binary ones: the size settles it.
        if let Some(count) = count
            && count.checked_mul(50).map(|size| size + 84) == Some(file.len())
        {
            let triangles = file[84..].as_chunks::<50>().0.iter().map(|facet| {
                let value = |at: usize| {
                    let at = 12 + at * 4;
                    f32::from_le_bytes([facet[at], facet[at + 1], facet[at + 2], facet[at + 3]])
                };
                [0, 1, 2].map(|corner| [0, 1, 2].map(|axis| value(corner * 3 + axis)))
            });
            return Self {
                triangles: triangles.collect(),
            }
            .centered();
        }
        if !file.trim_ascii_start().starts_with(b"solid") {
            return Err(ImportError::Unreadable);
        }
        let text = String::from_utf8_lossy(file);
        let mut corners = Vec::new();
        for line in text.lines() {
            if let Some(point) = line.trim_start().strip_prefix("vertex") {
                corners.push(point_from(point.split_ascii_whitespace())?);
            }
        }
        if corners.len() % 3 != 0 {
            return Err(ImportError::Unreadable);
        }
        let triangles = corners.as_chunks::<3>().0.iter().copied();
        Self {
            triangles: triangles.collect(),
        }
        .centered()
    }

    pub fn from_obj(file: &[u8]) -> Result<Self, ImportError> {
        let text = String::from_utf8_lossy(file);
        let mut points = Vec::new();
        let mut triangles = Vec::new();
        for line in text.lines() {
            let mut words = line.split_ascii_whitespace();
            match words.next() {
                Some("v") => points.push(point_from(words)?),
                Some("f") => {
                    let corners: Option<Vec<Point>> = words
                        .map(|word| {
                            let number: i64 = word.split('/').next()?.parse().ok()?;
                            let index = if number < 0 {
                                points.len() as i64 + number
                            } else {
                                number - 1
                            };
                            points.get(usize::try_from(index).ok()?).copied()
                        })
                        .collect();
                    let corners = corners.ok_or(ImportError::Unreadable)?;
                    for pair in corners.windows(2).skip(1) {
                        triangles.push([corners[0], pair[0], pair[1]]);
                    }
                    if triangles.len() > MAX_TRIANGLES {
                        return Err(ImportError::TooBig);
                    }
                }
                _ => {}
            }
        }
        Self { triangles }.centered()
    }

    /// Identifies the shape, wherever it came from.
    pub fn hash(&self) -> String {
        let digest = Sha256::digest(self.to_stl());
        let short = digest.iter().take(16);
        short.map(|byte| format!("{byte:02x}")).collect()
    }
}

fn point_from<'a>(mut words: impl Iterator<Item = &'a str>) -> Result<Point, ImportError> {
    let mut next = || {
        let word = words.next().ok_or(ImportError::Unreadable)?;
        word.parse::<f32>().map_err(|_| ImportError::Unreadable)
    };
    Ok([next()?, next()?, next()?])
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A closed box, given by two corners.
    pub fn block([x0, y0, z0]: Point, [x1, y1, z1]: Point) -> Mesh {
        const FACES: [[usize; 3]; 12] = [
            [0, 2, 1],
            [0, 3, 2],
            [4, 5, 6],
            [4, 6, 7],
            [0, 1, 5],
            [0, 5, 4],
            [1, 2, 6],
            [1, 6, 5],
            [2, 3, 7],
            [2, 7, 6],
            [3, 0, 4],
            [3, 4, 7],
        ];
        let base = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
        let corner = |n: usize| [base[n % 4][0], base[n % 4][1], if n < 4 { z0 } else { z1 }];
        Mesh {
            triangles: FACES.iter().map(|face| face.map(corner)).collect(),
        }
    }

    #[test]
    fn a_binary_file_comes_back_centered() {
        let mesh = Mesh::from_stl(&block([10.0, 10.0, 0.0], [30.0, 20.0, 5.0]).to_stl()).unwrap();
        let bounds = mesh.bounds().unwrap();
        assert_eq!(bounds.min, [-10.0, -5.0, -2.5]);
        assert_eq!(bounds.size(), [20.0, 10.0, 5.0]);
    }

    #[test]
    fn a_text_file_is_read_too() {
        let text = "solid a\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 2 0 0\n\
            vertex 0 2e0 0\nendloop\nendfacet\nendsolid a\n";
        assert_eq!(Mesh::from_stl(text.as_bytes()).unwrap().triangles.len(), 1);
    }

    #[test]
    fn faces_with_many_corners_are_split() {
        let text = "v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nf 1/1 2/2 3/3 4/4\nf -4 -3 -2\n";
        assert_eq!(Mesh::from_obj(text.as_bytes()).unwrap().triangles.len(), 3);
    }

    #[test]
    fn broken_files_are_refused() {
        let mut cut = block([0.0; 3], [1.0; 3]).to_stl();
        cut.truncate(200);
        assert_eq!(Mesh::from_stl(&cut), Err(ImportError::Unreadable));
        assert_eq!(Mesh::from_stl(b""), Err(ImportError::Unreadable));
        assert_eq!(Mesh::from_stl(b"solid a"), Err(ImportError::Empty));
        let far = "v 0 0 0\nv 1 0 0\nf 1 2 9\n";
        assert_eq!(Mesh::from_obj(far.as_bytes()), Err(ImportError::Unreadable));
        let mut broken = block([0.0; 3], [1.0; 3]);
        broken.triangles[0][0][0] = f32::NAN;
        assert_eq!(broken.centered(), Err(ImportError::Unreadable));
    }
}
