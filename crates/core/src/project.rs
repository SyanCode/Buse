//! Reads 3MF files. Only shapes and a few known settings are taken from them. Their code never
//! reaches the slicer: it is listed so that it can be shown.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{Cursor, Read as _};

use buse_slicer::settings::{self, Overrides};
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use serde_json::Value;

use crate::mesh::{ImportError, MAX_FILE, MAX_TRIANGLES, Mesh, Point, Triangle};

const MAX_ENTRIES: usize = 5_000;
const MAX_DEPTH: usize = 8;
const MAX_CODE: usize = 4_000;

/// Settings worth keeping from a file. Everything else describes someone else's printer.
const KEPT: &[&str] = &[
    "layer_height",
    "wall_loops",
    "top_shell_layers",
    "bottom_shell_layers",
    "sparse_infill_density",
    "sparse_infill_pattern",
    "enable_support",
    "support_type",
    "support_threshold_angle",
    "support_on_build_plate_only",
    "brim_type",
    "brim_width",
    "seam_position",
    "ironing_type",
    "elefant_foot_compensation",
    "spiral_mode",
];

/// Settings that hold code or commands.
const CODE: &[&str] = &[
    "post_process",
    "machine_start_gcode",
    "machine_end_gcode",
    "layer_change_gcode",
    "before_layer_change_gcode",
    "change_filament_gcode",
    "time_lapse_gcode",
    "filament_start_gcode",
    "filament_end_gcode",
    "printing_by_object_gcode",
];

#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub name: String,
    pub mesh: Mesh,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Project {
    /// The parts of each plate that holds something.
    pub plates: Vec<Vec<Part>>,
    pub settings: Overrides,
    /// The material the author chose. Only shown: it never replaces the mounted spool.
    pub material: Option<String>,
    /// Code found in the file, and never run.
    pub ignored_code: Vec<(String, String)>,
    /// Cut-outs and modifiers Buse does not apply.
    pub ignored_parts: usize,
}

type Matrix = [f32; 12];
const IDENTITY: Matrix = [1., 0., 0., 0., 1., 0., 0., 0., 1., 0., 0., 0.];

fn matrix(text: &str) -> Option<Matrix> {
    let values: Vec<f32> = text
        .split_ascii_whitespace()
        .map(|word| word.parse().ok())
        .collect::<Option<_>>()?;
    values.try_into().ok()
}

fn apply(m: &Matrix, [x, y, z]: Point) -> Point {
    [0, 1, 2].map(|axis| x * m[axis] + y * m[3 + axis] + z * m[6 + axis] + m[9 + axis])
}

struct Component {
    file: Option<String>,
    object: u32,
    matrix: Matrix,
}

#[derive(Default)]
struct Object {
    name: Option<String>,
    points: Vec<Point>,
    faces: Vec<[u32; 3]>,
    components: Vec<Component>,
}

#[derive(Default)]
struct Model {
    objects: HashMap<u32, Object>,
    items: Vec<(u32, Matrix)>,
    scale: f32,
}

struct Archive<'a> {
    zip: zip::ZipArchive<Cursor<&'a [u8]>>,
    /// What may still be unpacked, whatever the sizes the archive announces.
    left: u64,
}

impl Archive<'_> {
    fn read(&mut self, name: &str) -> Result<Option<Vec<u8>>, ImportError> {
        let entry = match self.zip.by_name(name.trim_start_matches('/')) {
            Ok(entry) => entry,
            Err(zip::result::ZipError::FileNotFound) => return Ok(None),
            Err(_) => return Err(ImportError::Unreadable),
        };
        let mut content = Vec::new();
        entry
            .take(self.left + 1)
            .read_to_end(&mut content)
            .map_err(|_| ImportError::Unreadable)?;
        self.left = self
            .left
            .checked_sub(content.len() as u64)
            .ok_or(ImportError::TooBig)?;
        Ok(Some(content))
    }
}

fn attribute(tag: &BytesStart, name: &str) -> Option<String> {
    let attribute = tag
        .attributes()
        .flatten()
        .find(|attribute| attribute.key.local_name().as_ref() == name)?;
    let value = quick_xml::escape::unescape(&attribute.value).ok()?;
    Some(value.into_owned())
}

fn parse_model(content: &[u8]) -> Result<Model, ImportError> {
    let mut reader = Reader::from_reader(content);
    let mut model = Model {
        scale: 1.0,
        ..Model::default()
    };
    let mut current: Option<(u32, Object)> = None;
    let mut buffer = Vec::new();
    let number = |tag: &BytesStart, name: &str| {
        attribute(tag, name)
            .and_then(|value| value.trim().parse::<f32>().ok())
            .ok_or(ImportError::Unreadable)
    };
    let index = |tag: &BytesStart, name: &str| {
        attribute(tag, name)
            .and_then(|value| value.trim().parse::<u32>().ok())
            .ok_or(ImportError::Unreadable)
    };
    let placement = |tag: &BytesStart| match attribute(tag, "transform") {
        Some(text) => matrix(&text).ok_or(ImportError::Unreadable),
        None => Ok(IDENTITY),
    };
    loop {
        buffer.clear();
        let event = reader
            .read_event_into(&mut buffer)
            .map_err(|_| ImportError::Unreadable)?;
        match event {
            Event::Start(tag) | Event::Empty(tag) => match tag.local_name().as_ref() {
                "model" => {
                    model.scale = match attribute(&tag, "unit").as_deref() {
                        Some("micron") => 0.001,
                        Some("centimeter") => 10.0,
                        Some("inch") => 25.4,
                        Some("foot") => 304.8,
                        Some("meter") => 1000.0,
                        _ => 1.0,
                    }
                }
                "object" => {
                    model.objects.extend(current.take());
                    let object = Object {
                        name: attribute(&tag, "name"),
                        ..Object::default()
                    };
                    current = Some((index(&tag, "id")?, object));
                }
                "vertex" => {
                    let point = [number(&tag, "x")?, number(&tag, "y")?, number(&tag, "z")?];
                    if let Some((_, object)) = &mut current {
                        object.points.push(point);
                    }
                }
                "triangle" => {
                    let face = [index(&tag, "v1")?, index(&tag, "v2")?, index(&tag, "v3")?];
                    if let Some((_, object)) = &mut current {
                        object.faces.push(face);
                    }
                }
                "component" => {
                    let component = Component {
                        file: attribute(&tag, "path"),
                        object: index(&tag, "objectid")?,
                        matrix: placement(&tag)?,
                    };
                    if let Some((_, object)) = &mut current {
                        object.components.push(component);
                    }
                }
                "item" => model
                    .items
                    .push((index(&tag, "objectid")?, placement(&tag)?)),
                _ => {}
            },
            Event::Eof => break,
            _ => {}
        }
    }
    model.objects.extend(current);
    Ok(model)
}

/// What `model_settings.config` says about objects and plates.
#[derive(Default)]
struct Layout {
    names: HashMap<u32, String>,
    /// Parts that are not printed as such: cut-outs, modifiers, support painters.
    special: HashSet<(u32, u32)>,
    plates: Vec<Vec<u32>>,
}

fn parse_layout(content: &[u8]) -> Layout {
    let mut reader = Reader::from_reader(content);
    let mut layout = Layout::default();
    let mut buffer = Vec::new();
    let mut object = 0;
    let mut in_part = false;
    loop {
        buffer.clear();
        match reader.read_event_into(&mut buffer) {
            Ok(Event::Start(tag) | Event::Empty(tag)) => {
                let id = || attribute(&tag, "id")?.parse::<u32>().ok();
                match tag.local_name().as_ref() {
                    "object" => {
                        object = id().unwrap_or(0);
                        in_part = false;
                    }
                    "part" => {
                        in_part = true;
                        let plain = attribute(&tag, "subtype")
                            .is_none_or(|subtype| subtype == "normal_part");
                        if let (false, Some(part)) = (plain, id()) {
                            layout.special.insert((object, part));
                        }
                    }
                    "plate" => layout.plates.push(Vec::new()),
                    "metadata" => {
                        let (key, value) = (attribute(&tag, "key"), attribute(&tag, "value"));
                        let (Some(key), Some(value)) = (key, value) else {
                            continue;
                        };
                        match (key.as_str(), layout.plates.last_mut()) {
                            ("object_id", Some(plate)) => plate.extend(value.parse::<u32>()),
                            ("name", None) if !in_part => {
                                layout.names.insert(object, value);
                            }
                            _ => {}
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Eof) | Err(_) => return layout,
            Ok(_) => {}
        }
    }
}

struct Builder<'a> {
    archive: Archive<'a>,
    models: HashMap<String, Model>,
    layout: Layout,
    ignored: usize,
}

impl Builder<'_> {
    fn load(&mut self, file: &str) -> Result<(), ImportError> {
        if !self.models.contains_key(file) {
            let content = self.archive.read(file)?.ok_or(ImportError::Unreadable)?;
            self.models.insert(file.to_owned(), parse_model(&content)?);
        }
        Ok(())
    }

    /// Adds the triangles of an object, following references.
    fn collect(
        &mut self,
        file: &str,
        id: u32,
        path: &[Matrix],
        triangles: &mut Vec<Triangle>,
    ) -> Result<(), ImportError> {
        if path.len() > MAX_DEPTH {
            return Err(ImportError::Unreadable);
        }
        self.load(file)?;
        let object = self.models[file]
            .objects
            .get(&id)
            .ok_or(ImportError::Unreadable)?;
        for face in &object.faces {
            let corner = |index: u32| object.points.get(index as usize).copied();
            let (Some(a), Some(b), Some(c)) = (corner(face[0]), corner(face[1]), corner(face[2]))
            else {
                return Err(ImportError::Unreadable);
            };
            let place = |point| path.iter().rev().fold(point, |point, m| apply(m, point));
            triangles.push([place(a), place(b), place(c)]);
        }
        if triangles.len() > MAX_TRIANGLES {
            return Err(ImportError::TooBig);
        }
        let components: Vec<_> = object
            .components
            .iter()
            .map(|component| {
                let target = component.file.clone().unwrap_or_else(|| file.to_owned());
                (target, component.object, component.matrix)
            })
            .collect();
        for (target, part, matrix) in components {
            if path.len() == 1 && self.layout.special.contains(&(id, part)) {
                self.ignored += 1;
                continue;
            }
            let mut path = path.to_vec();
            path.push(matrix);
            self.collect(&target, part, &path, triangles)?;
        }
        Ok(())
    }
}

pub fn read(file: &[u8], fallback_name: &str) -> Result<Project, ImportError> {
    const MAIN: &str = "3D/3dmodel.model";
    let zip = zip::ZipArchive::new(Cursor::new(file)).map_err(|_| ImportError::Unreadable)?;
    if zip.len() > MAX_ENTRIES {
        return Err(ImportError::TooBig);
    }
    let sliced = zip
        .file_names()
        .flatten()
        .any(|name| name.starts_with("Metadata/plate_") && name.ends_with(".gcode"));
    let mut archive = Archive {
        zip,
        left: MAX_FILE,
    };
    let config = archive.read("Metadata/project_settings.config")?;
    let layer_code = archive.read("Metadata/custom_gcode_per_layer.xml")?;
    let layout = archive.read("Metadata/model_settings.config")?;
    let mut builder = Builder {
        archive,
        models: HashMap::new(),
        layout: layout
            .map(|layout| parse_layout(&layout))
            .unwrap_or_default(),
        ignored: 0,
    };
    builder.load(MAIN)?;
    let main = &builder.models[MAIN];
    let scale = main.scale;
    let items = main.items.clone();
    if items.is_empty() && sliced {
        return Err(ImportError::AlreadySliced);
    }

    let mut parts = Vec::new();
    for (id, matrix) in items {
        let mut triangles = Vec::new();
        builder.collect(MAIN, id, &[matrix], &mut triangles)?;
        for value in triangles.iter_mut().flatten().flatten() {
            *value *= scale;
        }
        let name = builder.layout.names.get(&id).cloned();
        let name = name
            .or_else(|| builder.models[MAIN].objects[&id].name.clone())
            .filter(|name| !name.trim().is_empty())
            .unwrap_or_else(|| fallback_name.to_owned());
        let name = name.chars().filter(|c| !c.is_control()).take(80).collect();
        if !triangles.is_empty() {
            let mesh = Mesh { triangles }.centered()?;
            parts.push((id, Part { name, mesh }));
        }
    }
    if parts.is_empty() {
        return Err(if sliced {
            ImportError::AlreadySliced
        } else {
            ImportError::Empty
        });
    }

    let mut project = Project {
        ignored_parts: builder.ignored,
        ..Project::default()
    };
    for ids in &builder.layout.plates {
        let (on_plate, others) = parts.into_iter().partition(|(id, _)| ids.contains(id));
        parts = others;
        let on_plate: Vec<_> = on_plate;
        project
            .plates
            .push(on_plate.into_iter().map(|(_, part)| part).collect());
    }
    // Parts outside every plate, or all of them when the file has no plates.
    project
        .plates
        .push(parts.into_iter().map(|(_, part)| part).collect());
    project.plates.retain(|plate| !plate.is_empty());

    if let Some(config) = config.and_then(|config| serde_json::from_slice(&config).ok()) {
        read_config(&config, &mut project);
    }
    if let Some(code) = layer_code {
        let code = String::from_utf8_lossy(&code);
        if code.contains("<layer") {
            keep_code(&mut project, "custom_gcode_per_layer", &code);
        }
    }
    Ok(project)
}

fn keep_code(project: &mut Project, name: &str, code: &str) {
    let code = code.trim();
    if !code.is_empty() {
        let code = code.chars().take(MAX_CODE).collect();
        project.ignored_code.push((name.to_owned(), code));
    }
}

fn read_config(config: &BTreeMap<String, Value>, project: &mut Project) {
    let text = |key: &str| {
        let value = config.get(key)?;
        value.as_str().or_else(|| value[0].as_str())
    };
    let defaults = settings::defaults(buse_slicer::Quality::Normal);
    for key in KEPT {
        if let Some(value) = text(key)
            && settings::accepts(key, value)
            && !same(&defaults[*key], value)
        {
            project.settings.insert((*key).to_owned(), value.to_owned());
        }
    }
    project.material = text("filament_type").map(|material| material.chars().take(20).collect());
    for key in CODE {
        let Some(value) = config.get(*key) else {
            continue;
        };
        let code = match value {
            Value::Array(lines) => lines
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join("\n"),
            other => other.as_str().unwrap_or_default().to_owned(),
        };
        keep_code(project, key, &code);
    }
}

fn same(a: &str, b: &str) -> bool {
    a == b
        || matches!((a.parse::<f64>(), b.parse::<f64>()), (Ok(a), Ok(b)) if (a - b).abs() < 1.0e-9)
}

#[cfg(test)]
pub(crate) mod tests {
    use std::io::Write as _;

    use super::*;

    pub fn archive(entries: &[(&str, &str)]) -> Vec<u8> {
        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, content) in entries {
            let options = zip::write::SimpleFileOptions::default();
            writer.start_file(*name, options).unwrap();
            writer.write_all(content.as_bytes()).unwrap();
        }
        writer.finish().unwrap().into_inner()
    }

    const TETRAHEDRON: &str = r#"<mesh><vertices><vertex x="0" y="0" z="0"/>
        <vertex x="10" y="0" z="0"/><vertex x="0" y="10" z="0"/><vertex x="0" y="0" z="10"/>
        </vertices><triangles><triangle v1="0" v2="2" v3="1"/><triangle v1="0" v2="1" v3="3"/>
        <triangle v1="1" v2="2" v3="3"/><triangle v1="2" v2="0" v3="3"/></triangles></mesh>"#;

    fn plain(unit: &str) -> String {
        format!(
            r#"<model unit="{unit}"><resources><object id="1" name="Pi&amp;ce">{TETRAHEDRON}</object>
            </resources><build><item objectid="1" transform="2 0 0 0 1 0 0 0 1 5 5 5"/></build></model>"#
        )
    }

    #[test]
    fn shapes_are_placed_and_named() {
        let file = archive(&[("3D/3dmodel.model", &plain("centimeter"))]);
        let project = read(&file, "file").unwrap();
        let part = &project.plates[0][0];
        assert_eq!(part.name, "Pi&ce");
        assert_eq!(part.mesh.bounds().unwrap().size(), [200.0, 100.0, 100.0]);
    }

    fn with_plates() -> Vec<u8> {
        let objects = format!(
            r#"<model unit="millimeter"><resources><object id="7">{TETRAHEDRON}</object>
            <object id="8">{TETRAHEDRON}</object></resources><build/></model>"#
        );
        let main = r#"<model unit="millimeter"><resources>
            <object id="1"><components><component p:path="/3D/Objects/a.model" objectid="7"/>
            <component p:path="/3D/Objects/a.model" objectid="8"/></components></object>
            <object id="2"><components><component p:path="/3D/Objects/a.model" objectid="7"/>
            </components></object></resources>
            <build><item objectid="1"/><item objectid="2"/></build></model>"#;
        let layout = r#"<config><object id="1"><metadata key="name" value="Support"/>
            <part id="7" subtype="normal_part"><metadata key="name" value="x"/></part>
            <part id="8" subtype="negative_part"/></object>
            <object id="2"><metadata key="name" value="Crochet"/></object>
            <plate><metadata key="plater_id" value="1"/><model_instance>
            <metadata key="object_id" value="2"/></model_instance></plate>
            <plate><model_instance><metadata key="object_id" value="1"/></model_instance></plate>
            </config>"#;
        let settings = r#"{"layer_height":"0.16","wall_loops":"2","filament_type":["PLA","PLA"],
            "sparse_infill_density":"900%","post_process":["calc.exe"],
            "machine_start_gcode":"M104 S400","top_shell_layers":"5"}"#;
        archive(&[
            ("3D/3dmodel.model", main),
            ("3D/Objects/a.model", &objects),
            ("Metadata/model_settings.config", layout),
            ("Metadata/project_settings.config", settings),
        ])
    }

    #[test]
    fn plates_and_references_are_followed() {
        let project = read(&with_plates(), "file").unwrap();
        let names: Vec<Vec<_>> = project
            .plates
            .iter()
            .map(|plate| plate.iter().map(|part| part.name.as_str()).collect())
            .collect();
        assert_eq!(names, [["Crochet"], ["Support"]]);
        assert_eq!(project.ignored_parts, 1);
        assert_eq!(project.plates[1][0].mesh.triangles.len(), 4);
    }

    #[test]
    fn only_known_settings_are_kept_and_code_is_only_shown() {
        let project = read(&with_plates(), "file").unwrap();
        let kept: Vec<_> = project.settings.iter().collect();
        assert_eq!(kept, [(&"layer_height".to_owned(), &"0.16".to_owned())]);
        assert_eq!(project.material.as_deref(), Some("PLA"));
        let code: Vec<_> = project.ignored_code.iter().map(|(name, _)| name).collect();
        assert_eq!(code, ["post_process", "machine_start_gcode"]);
    }

    #[test]
    fn hostile_files_are_refused() {
        let looping = r#"<model><resources><object id="1"><components>
            <component objectid="1"/></components></object></resources>
            <build><item objectid="1"/></build></model>"#;
        let missing = r#"<model><resources/><build><item objectid="4"/></build></model>"#;
        for model in [looping, missing, "<model", "not xml"] {
            let file = archive(&[("3D/3dmodel.model", model)]);
            assert!(read(&file, "file").is_err(), "{model}");
        }
        assert_eq!(read(b"PK", "file"), Err(ImportError::Unreadable));
        let sliced = archive(&[
            ("3D/3dmodel.model", "<model><resources/><build/></model>"),
            ("Metadata/plate_1.gcode", "G28"),
        ]);
        assert_eq!(read(&sliced, "file"), Err(ImportError::AlreadySliced));
    }

    #[test]
    fn a_bomb_stops_at_the_limit() {
        let file = archive(&[("a", &"0".repeat(100_000))]);
        let mut archive = Archive {
            zip: zip::ZipArchive::new(Cursor::new(&file[..])).unwrap(),
            left: 50_000,
        };
        assert_eq!(archive.read("a"), Err(ImportError::TooBig));
    }
}
