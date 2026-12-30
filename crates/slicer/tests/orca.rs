//! Slices real parts with the real OrcaSlicer.
//!
//! `BUSE_ORCA` is a folder where it is, or will be, installed. Without it these tests are skipped,
//! because they download 200 MB: `BUSE_ORCA=/some/folder cargo test -p buse-slicer`.

use std::path::{Path, PathBuf};

use buse_slicer::settings::Overrides;
use buse_slicer::{Job, Material, Quality, SliceError, engine, run, slice};
use tokio::sync::OnceCell;

static ENGINE: OnceCell<Option<PathBuf>> = OnceCell::const_new();

async fn engine() -> Option<&'static Path> {
    let engine = ENGINE.get_or_init(|| async {
        let folder = PathBuf::from(std::env::var_os("BUSE_ORCA")?);
        match engine::installed(&folder) {
            Some(engine) => Some(engine),
            None => Some(engine::install(&folder, |_| ()).await.unwrap()),
        }
    });
    let engine = engine.await.as_deref();
    if engine.is_none() {
        eprintln!("skipped: BUSE_ORCA is not set");
    }
    engine
}

type Block = ([f32; 3], [f32; 3]);

/// An STL file made of boxes, given by two corners.
fn stl(blocks: &[Block]) -> Vec<u8> {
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
    let mut file = vec![0; 80];
    file.extend((blocks.len() as u32 * 12).to_le_bytes());
    for ([x0, y0, z0], [x1, y1, z1]) in blocks {
        let base = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
        let corner = |n: usize| [base[n % 4][0], base[n % 4][1], if n < 4 { z0 } else { z1 }];
        for face in FACES {
            file.extend([0; 12]);
            for number in face.into_iter().flat_map(corner) {
                file.extend(number.to_le_bytes());
            }
            file.extend([0; 2]);
        }
    }
    file
}

fn job(folder: &Path, blocks: &[Block], material: Material) -> Job {
    let model = folder.join("model.stl");
    std::fs::write(&model, stl(blocks)).unwrap();
    Job {
        model,
        material,
        nozzle: None,
        quality: Quality::Normal,
        overrides: Overrides::new(),
    }
}

const CUBE: Block = ([80.0, 80.0, 0.0], [100.0, 100.0, 10.0]);

#[tokio::test]
async fn each_material_gets_its_own_temperatures() {
    let Some(engine) = engine().await else { return };
    for material in Material::ALL {
        let folder = tempfile::tempdir().unwrap();
        let sliced = slice(
            engine,
            &job(folder.path(), &[CUBE], material),
            folder.path(),
        )
        .await
        .unwrap();
        let heat = material.heat();
        assert_eq!(sliced.material, material.family());
        assert_eq!(sliced.nozzle, heat.nozzle, "{material:?}");
        assert_eq!(sliced.bed, heat.bed, "{material:?}");
        assert_eq!(sliced.printer, "Bambu Lab A1 mini");
        assert_eq!(sliced.nozzle_diameter, "0.4");
        assert_eq!(sliced.layers.len(), 50);
        assert!(!sliced.overhangs);
        assert!((1.0..4.0).contains(&sliced.grams));
        assert!((300..3000).contains(&sliced.seconds));
        assert!(run::output(folder.path()).is_file());
    }
}

#[tokio::test]
async fn changed_settings_reach_the_file() {
    let Some(engine) = engine().await else { return };
    let folder = tempfile::tempdir().unwrap();
    let mut job = job(folder.path(), &[CUBE], Material::Petg);
    job.nozzle = Some(240);
    job.overrides.insert("layer_height".into(), "0.1".into());
    let sliced = slice(engine, &job, folder.path()).await.unwrap();
    assert_eq!(sliced.nozzle, 240);
    assert_eq!(sliced.layers.len(), 99);
}

#[tokio::test]
async fn overhangs_are_noticed_and_supports_solve_them() {
    let Some(engine) = engine().await else { return };
    let table = [
        ([85.0, 85.0, 0.0], [95.0, 95.0, 20.0]),
        ([60.0, 60.0, 20.0], [120.0, 120.0, 24.0]),
    ];
    let folder = tempfile::tempdir().unwrap();
    let mut job = job(folder.path(), &table, Material::Pla);
    let sliced = slice(engine, &job, folder.path()).await.unwrap();
    assert!(sliced.overhangs && !sliced.supports);

    let folder = tempfile::tempdir().unwrap();
    job.overrides.insert("enable_support".into(), "1".into());
    let sliced = slice(engine, &job, folder.path()).await.unwrap();
    assert!(!sliced.overhangs && sliced.supports);
}

#[tokio::test]
async fn failures_are_told_apart() {
    let Some(engine) = engine().await else { return };
    let folder = tempfile::tempdir().unwrap();
    let big = ([10.0, 10.0, 0.0], [170.0, 170.0, 250.0]);
    let too_big = slice(
        engine,
        &job(folder.path(), &[big], Material::Pla),
        folder.path(),
    )
    .await;
    assert_eq!(too_big, Err(SliceError::TooBig));

    let folder = tempfile::tempdir().unwrap();
    let mut job = job(folder.path(), &[CUBE], Material::Pla);
    std::fs::write(&job.model, "not a model").unwrap();
    let unreadable = slice(engine, &job, folder.path()).await;
    assert!(matches!(unreadable, Err(SliceError::Unreadable { .. })));

    job.overrides.insert("post_process".into(), "calc".into());
    let refused = slice(engine, &job, folder.path()).await;
    assert!(matches!(refused, Err(SliceError::Setting { .. })));

    let missing = Path::new("/nowhere/orca-slicer");
    job.overrides.clear();
    let engine = slice(missing, &job, folder.path()).await;
    assert!(matches!(engine, Err(SliceError::Engine { .. })));
}
