//! Spools, plate, settings and slicing.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use buse_slicer::engine::{self, InstallError};
use buse_slicer::{Job as SliceJob, Quality, SliceError, Sliced};
use serde::Serialize;
use tempfile::TempDir;
use tokio::task::JoinHandle;

use super::{App, Failure, Mounted, State, now};
use crate::mesh::{ImportError, MAX_FILE, Mesh};
use crate::plate::{self, Silhouette, Transform};
use crate::project::{self, Part, Project};
use crate::spool::Spool;
use crate::store::Table;
use crate::workspace::{Item, Source, Workspace};

/// Changes often come in groups: wait for the last one before slicing again.
const SETTLE: Duration = Duration::from_millis(600);
const MAX_ITEMS: usize = 64;

#[derive(Default)]
pub(super) struct Engine {
    pub path: Option<PathBuf>,
    /// Whether this is the version Buse downloads and is tested with.
    pub ours: bool,
    pub received: Option<u64>,
    pub error: Option<InstallError>,
    task: Option<JoinHandle<()>>,
}

impl Engine {
    fn folder(folder: &Path) -> PathBuf {
        folder.join("orca")
    }

    pub fn find(folder: &Path, chosen: Option<PathBuf>) -> Self {
        let chosen = chosen.filter(|path| path.is_file());
        let ours = engine::installed(&Self::folder(folder));
        Self {
            ours: chosen.is_none() && ours.is_some(),
            path: chosen.or(ours).or_else(engine::existing),
            ..Self::default()
        }
    }
}

/// The file the parts came from.
pub(super) struct OpenFile {
    pub name: String,
    pub project: Arc<Project>,
    pub plate: usize,
}

pub(super) struct Ready {
    pub sliced: Sliced,
    /// Deleted once the result is no longer used.
    pub folder: Arc<TempDir>,
    pub silhouette: Silhouette,
    pub spool: i64,
}

#[derive(Default)]
pub(super) struct Slicing {
    /// Slicing starts with a click. After that, it follows changes.
    pub live: bool,
    pub since: Option<i64>,
    pub ready: Option<Ready>,
    pub error: Option<SliceError>,
    /// Duration and weight for the other qualities.
    pub others: BTreeMap<String, Estimate>,
    task: Option<JoinHandle<()>>,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub(super) struct Estimate {
    pub seconds: u32,
    pub grams: f64,
}

impl Slicing {
    fn reset(&mut self) {
        if let Some(task) = self.task.take() {
            task.abort();
        }
        *self = Self {
            live: self.live,
            ..Self::default()
        };
    }
}

pub(super) fn quality_name(quality: Quality) -> String {
    let name = serde_json::to_value(quality).expect("a plain name");
    name.as_str().unwrap_or_default().to_owned()
}

impl State {
    pub(super) fn spool(&self) -> Option<&Spool> {
        let mounted = self.mounted?;
        self.spools.iter().find(|spool| spool.id == mounted.id)
    }

    fn can_slice(&self) -> bool {
        self.engine.path.is_some()
            && self.spool().is_some()
            && !self.workspace.items.is_empty()
            && self.workspace.fits()
    }
}

impl App {
    // Engine

    pub(super) fn install_engine(&self) {
        let app = self.clone();
        let mut state = self.state();
        if state.engine.received.is_some() {
            return;
        }
        state.engine.received = Some(0);
        state.engine.error = None;
        state.engine.task = Some(tokio::spawn(async move {
            let folder = Engine::folder(&app.0.folder);
            let result = engine::install(&folder, |received| {
                let previous = app.state().engine.received.replace(received);
                // One update per megabyte is enough for a progress bar.
                if previous.unwrap_or(0) >> 20 != received >> 20 {
                    app.changed();
                }
            })
            .await;
            app.state().engine = match result {
                Ok(path) => Engine {
                    path: Some(path),
                    ours: true,
                    ..Engine::default()
                },
                Err(error) => Engine {
                    error: Some(error),
                    ..Engine::default()
                },
            };
            app.changed();
        }));
    }

    pub(super) fn cancel_install(&self) {
        let mut state = self.state();
        if let Some(task) = state.engine.task.take() {
            task.abort();
        }
        state.engine.received = None;
    }

    pub(super) fn choose_engine(&self, path: Option<PathBuf>) -> Result<(), Failure> {
        if path.as_ref().is_some_and(|path| !path.is_file()) {
            return Err(Failure::Invalid);
        }
        self.store().set_fact("engine", &path)?;
        self.state().engine = Engine::find(&self.0.folder, path);
        self.refresh();
        Ok(())
    }

    // Spools

    pub(super) fn save_spool(&self, spool: Spool) -> Result<(), Failure> {
        let mut spool = spool.checked().ok_or(Failure::Invalid)?;
        let known = Some(spool.id).filter(|id| *id != 0);
        spool.id = self.store().put(Table::Spools, known, &spool)?;
        let mut state = self.state();
        let mounted = state.mounted.is_some_and(|mounted| mounted.id == spool.id);
        let nothing_mounted = state.mounted.is_none();
        let id = spool.id;
        match state.spools.iter_mut().find(|other| other.id == spool.id) {
            Some(old) => {
                // The remaining weight has no influence on slicing.
                let same = (old.material, old.nozzle) == (spool.material, spool.nozzle);
                *old = spool;
                drop(state);
                if mounted && !same {
                    self.refresh();
                }
            }
            None => {
                state.spools.push(spool);
                drop(state);
                if nothing_mounted {
                    self.mount(Some(id))?;
                }
            }
        }
        Ok(())
    }

    pub(super) fn remove_spool(&self, id: i64) -> Result<(), Failure> {
        if self.state().mounted.is_some_and(|mounted| mounted.id == id) {
            self.mount(None)?;
        }
        self.store().remove(Table::Spools, id)?;
        self.state().spools.retain(|spool| spool.id != id);
        Ok(())
    }

    /// Changes the mounted spool. Opening a file never does.
    pub(super) fn mount(&self, id: Option<i64>) -> Result<(), Failure> {
        let mut state = self.state();
        if id.is_some_and(|id| !state.spools.iter().any(|spool| spool.id == id)) {
            return Err(Failure::Invalid);
        }
        if state.mounted.map(|mounted| mounted.id) == id {
            return Ok(());
        }
        let mounted = id.map(|id| Mounted {
            id,
            ..Mounted::default()
        });
        self.store().set_fact("mounted", &mounted)?;
        state.mounted = mounted;
        drop(state);
        self.refresh();
        Ok(())
    }

    pub(super) fn answer_spool(
        &self,
        right: Option<bool>,
        flowing: Option<bool>,
    ) -> Result<(), Failure> {
        let mut state = self.state();
        let mounted = state.mounted.as_mut().ok_or(Failure::Invalid)?;
        mounted.right = right.unwrap_or(mounted.right);
        mounted.flowing = flowing.unwrap_or(mounted.flowing);
        self.store().set_fact("mounted", &Some(*mounted))?;
        Ok(())
    }

    pub(super) fn flowing(&self, yes: bool) -> Result<(), Failure> {
        self.answer_spool(None, Some(yes))
    }

    // Plate

    pub(super) fn drop_unused_models(&self) -> Result<(), Failure> {
        let mut used: HashSet<String> = HashSet::new();
        let jobs = self.jobs()?;
        let workspaces = jobs.iter().map(|job| job.workspace.clone());
        for workspace in workspaces.chain([self.state().workspace.clone()]) {
            used.extend(workspace.items.into_iter().map(|item| item.model));
        }
        for entry in fs::read_dir(self.0.folder.join("models"))?.flatten() {
            let path = entry.path();
            let name = path.file_stem().and_then(|name| name.to_str());
            if name.is_some_and(|name| !used.contains(name)) {
                fs::remove_file(path)?;
            }
        }
        Ok(())
    }

    fn model_path(&self, hash: &str) -> PathBuf {
        self.0.folder.join("models").join(format!("{hash}.stl"))
    }

    fn mesh(&self, hash: &str) -> Option<Arc<Mesh>> {
        if let Some(mesh) = self.state().models.get(hash) {
            return Some(Arc::clone(mesh));
        }
        let file = fs::read(self.model_path(hash)).ok()?;
        let mesh = Arc::new(Mesh::from_stl(&file).ok()?);
        let mut state = self.state();
        state.models.insert(hash.to_owned(), Arc::clone(&mesh));
        Some(mesh)
    }

    /// A shape on the plate, as an STL file centered on the origin.
    pub fn model(&self, hash: &str) -> Option<Vec<u8>> {
        // The name comes from the window: only accept one that is on the plate.
        let known = self
            .state()
            .workspace
            .items
            .iter()
            .any(|item| item.model == hash);
        known.then(|| self.mesh(hash)).flatten().map(|m| m.to_stl())
    }

    pub(super) async fn import(
        &self,
        path: &Path,
        replace: bool,
        source: Option<Source>,
    ) -> Result<(), Failure> {
        let path = path.to_owned();
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        let name: String = name.chars().filter(|c| !c.is_control()).take(80).collect();
        let fallback = name.clone();
        let project = tokio::task::spawn_blocking(move || read_file(&path, &fallback))
            .await
            .map_err(|_| ImportError::Unreadable)??;
        let file = OpenFile {
            name,
            project: Arc::new(project),
            plate: 0,
        };
        let empty = self.state().workspace.items.is_empty();
        if replace || empty {
            self.open_plate(file, source)
        } else {
            let project = Arc::clone(&file.project);
            self.state().file = Some(file);
            self.add_parts(&project.plates[0])
        }
    }

    fn open_plate(&self, file: OpenFile, source: Option<Source>) -> Result<(), Failure> {
        let workspace = Workspace {
            quality: self.state().workspace.quality,
            from_file: file.project.settings.clone(),
            source,
            ..Workspace::default()
        };
        self.replace_workspace(workspace)?;
        let project = Arc::clone(&file.project);
        let plate = file.plate;
        self.state().file = Some(file);
        self.add_parts(&project.plates[plate])
    }

    pub(super) fn choose_plate(&self, index: usize) -> Result<(), Failure> {
        let mut state = self.state();
        let source = state.workspace.source.clone();
        let mut file = state.file.take().ok_or(Failure::Invalid)?;
        drop(state);
        if index < file.project.plates.len() {
            file.plate = index;
        }
        self.open_plate(file, source)
    }

    fn add_parts(&self, parts: &[Part]) -> Result<(), Failure> {
        if self.state().workspace.items.len() + parts.len() > MAX_ITEMS {
            return Err(ImportError::TooBig.into());
        }
        for part in parts {
            let model = part.mesh.hash();
            let path = self.model_path(&model);
            if !path.exists() {
                fs::write(path, part.mesh.to_stl())?;
            }
            let mut state = self.state();
            let mesh = Arc::new(part.mesh.clone());
            state.models.insert(model.clone(), mesh);
            add_item(&mut state.workspace, &part.name, model, &part.mesh);
        }
        self.edit(|_| true)
    }

    pub(super) fn replace_workspace(&self, workspace: Workspace) -> Result<(), Failure> {
        let mut state = self.state();
        let old = std::mem::replace(&mut state.workspace, workspace);
        if !old.items.is_empty() {
            state.previous = Some(old);
        }
        state.file = None;
        state.slicing.live = false;
        drop(state);
        self.edit(|_| true)
    }

    pub(super) fn restore(&self) -> Result<(), Failure> {
        let previous = self.state().previous.take().ok_or(Failure::Invalid)?;
        self.replace_workspace(previous)
    }

    /// Changes the plate or its settings, saves them, and slices again if needed.
    pub(super) fn edit(&self, change: impl FnOnce(&mut Workspace) -> bool) -> Result<(), Failure> {
        let mut state = self.state();
        if !change(&mut state.workspace) {
            return Err(Failure::Invalid);
        }
        self.store().set_fact("workspace", &state.workspace)?;
        drop(state);
        self.refresh();
        Ok(())
    }

    pub(super) fn move_item(&self, id: u32, transform: Transform) -> Result<(), Failure> {
        let transform = transform.checked().ok_or(Failure::Invalid)?;
        let items = self.state().workspace.items.clone();
        let item = items.iter().find(|item| item.id == id);
        let model = &item.ok_or(Failure::Invalid)?.model;
        let mesh = self.mesh(model).ok_or(ImportError::NotFound)?;
        let placed = plate::place(&mesh, &transform);
        let bounds = placed.bounds().ok_or(ImportError::Empty)?;
        self.edit(|workspace| {
            let item = workspace.items.iter_mut().find(|item| item.id == id);
            item.map(|item| {
                item.transform = transform;
                item.bounds = bounds;
            })
            .is_some()
        })
    }

    pub(super) fn duplicate(&self, id: u32) -> Result<(), Failure> {
        self.edit(|workspace| {
            let Some(item) = workspace.items.iter().find(|item| item.id == id).cloned() else {
                return false;
            };
            if workspace.items.len() >= MAX_ITEMS {
                return false;
            }
            let taken: Vec<_> = workspace.items.iter().map(|item| item.bounds).collect();
            let (x, y) = plate::free_place(item.bounds.size(), &taken);
            let mut copy = item;
            // The part turns around its middle, which is not always the middle of its bounds.
            let middle = |axis: usize| (copy.bounds.min[axis] + copy.bounds.max[axis]) / 2.0;
            let (dx, dy) = (x - middle(0), y - middle(1));
            copy.id = workspace.next_id();
            copy.transform.x += dx;
            copy.transform.y += dy;
            for corner in [&mut copy.bounds.min, &mut copy.bounds.max] {
                corner[0] += dx;
                corner[1] += dy;
            }
            workspace.items.push(copy);
            true
        })
    }

    // Slicing

    /// Forgets results that no longer match, and starts again if slicing was already asked.
    pub(super) fn refresh(&self) {
        let mut state = self.state();
        state.slicing.reset();
        state.gate = None;
        if state.slicing.live && state.can_slice() {
            self.start_slicing(&mut state, SETTLE);
        }
        drop(state);
        self.changed();
    }

    pub(super) fn slice(&self) -> Result<(), Failure> {
        let mut state = self.state();
        if !state.can_slice() {
            return Err(Failure::Invalid);
        }
        state.slicing.reset();
        state.gate = None;
        state.slicing.live = true;
        self.start_slicing(&mut state, Duration::ZERO);
        Ok(())
    }

    pub(super) fn cancel_slice(&self) {
        let mut state = self.state();
        state.slicing.live = false;
        state.slicing.reset();
    }

    fn start_slicing(&self, state: &mut State, delay: Duration) {
        let app = self.clone();
        state.slicing.since = Some(now());
        state.slicing.task = Some(tokio::spawn(async move {
            tokio::time::sleep(delay).await;
            // Any change aborts this task, so what it reads stays true until it ends.
            let result = app.run_slicing().await;
            let worked = result.is_ok();
            {
                let mut state = app.state();
                state.slicing.since = None;
                match result {
                    Ok(ready) => state.slicing.ready = Some(ready),
                    Err(error) => state.slicing.error = Some(error),
                }
            }
            app.changed();
            if worked {
                app.compare_qualities().await;
            }
        }));
    }

    async fn run_slicing(&self) -> Result<Ready, SliceError> {
        let (engine, workspace, spool) = {
            let state = self.state();
            let engine = state.engine.path.clone();
            (engine, state.workspace.clone(), state.spool().cloned())
        };
        let gone = || SliceError::Engine { log: String::new() };
        let (engine, spool) = engine.zip(spool).ok_or_else(gone)?;
        let folder = Arc::new(self.work_folder()?);
        let model = folder.path().join("model.stl");
        let app = self.clone();
        let items = workspace.items.clone();
        let target = model.clone();
        let silhouette = tokio::task::spawn_blocking(move || {
            let placed = items.iter().map(|item| {
                let mesh = app.mesh(&item.model)?;
                Some(plate::place(&mesh, &item.transform))
            });
            let placed: Vec<Mesh> = placed.collect::<Option<_>>()?;
            let shape = plate::silhouette(&placed);
            let triangles = placed.into_iter().flat_map(|mesh| mesh.triangles);
            let whole = Mesh {
                triangles: triangles.collect(),
            };
            fs::write(target, whole.to_stl()).ok()?;
            Some(shape)
        });
        let unreadable = || SliceError::Unreadable { log: String::new() };
        let silhouette = silhouette.await.ok().flatten().ok_or_else(unreadable)?;
        let job = SliceJob {
            model,
            material: spool.material,
            nozzle: spool.nozzle,
            quality: workspace.quality,
            overrides: workspace.overrides(),
        };
        let sliced = buse_slicer::slice(&engine, &job, folder.path()).await?;
        Ok(Ready {
            sliced,
            folder,
            silhouette,
            spool: spool.id,
        })
    }

    fn work_folder(&self) -> std::io::Result<TempDir> {
        TempDir::new_in(self.0.folder.join("work"))
    }

    /// Slices with the other qualities, to say how much time each one takes.
    async fn compare_qualities(&self) {
        for quality in Quality::ALL {
            let (engine, mut workspace, spool, folder) = {
                let state = self.state();
                let Some(ready) = &state.slicing.ready else {
                    return;
                };
                let (Some(engine), Some(spool)) = (state.engine.path.clone(), state.spool()) else {
                    return;
                };
                let folder = Arc::clone(&ready.folder);
                (engine, state.workspace.clone(), spool.clone(), folder)
            };
            if workspace.quality == quality {
                continue;
            }
            workspace.set_quality(quality);
            let job = SliceJob {
                model: folder.path().join("model.stl"),
                material: spool.material,
                nozzle: spool.nozzle,
                quality,
                overrides: workspace.overrides(),
            };
            let Ok(work) = self.work_folder() else { return };
            // Without an estimate, the window simply shows none.
            if let Ok(sliced) = buse_slicer::slice(&engine, &job, work.path()).await {
                let estimate = Estimate {
                    seconds: sliced.seconds,
                    grams: sliced.grams,
                };
                let mut state = self.state();
                let others = &mut state.slicing.others;
                others.insert(quality_name(quality), estimate);
                drop(state);
                self.changed();
            }
        }
    }
}

fn read_file(path: &Path, name: &str) -> Result<Project, ImportError> {
    let extension = path.extension().unwrap_or_default().to_string_lossy();
    let extension = extension.to_ascii_lowercase();
    if !["stl", "obj", "3mf"].contains(&extension.as_str()) {
        let extension = extension.chars().take(10).collect();
        return Err(ImportError::Format { extension });
    }
    let size = fs::metadata(path).map_err(|_| ImportError::NotFound)?.len();
    if size > MAX_FILE {
        return Err(ImportError::TooBig);
    }
    let content = fs::read(path).map_err(|_| ImportError::NotFound)?;
    let mesh = match extension.as_str() {
        "3mf" => return project::read(&content, name),
        "obj" => Mesh::from_obj(&content)?,
        _ => Mesh::from_stl(&content)?,
    };
    let name = name.to_owned();
    Ok(Project {
        plates: vec![vec![Part { name, mesh }]],
        ..Project::default()
    })
}

fn add_item(workspace: &mut Workspace, name: &str, model: String, mesh: &Mesh) {
    let Some(size) = mesh.bounds().map(|bounds| bounds.size()) else {
        return;
    };
    let taken: Vec<_> = workspace.items.iter().map(|item| item.bounds).collect();
    let (x, y) = plate::free_place(size, &taken);
    let transform = Transform {
        x,
        y,
        rotation: Transform::UPRIGHT,
        scale: 1.0,
    };
    let half = [size[0] / 2.0, size[1] / 2.0];
    let id = workspace.next_id();
    workspace.items.push(Item {
        id,
        name: name.to_owned(),
        model,
        transform,
        bounds: crate::mesh::Bounds {
            min: [x - half[0], y - half[1], 0.0],
            max: [x + half[0], y + half[1], size[2]],
        },
    });
}
