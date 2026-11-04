use super::*;
use crate::archive::chain::axes::scan_day_axes;
use crate::archive::layout::{MatrixKind, Underlying, chain_day_files, matrix_day_files};
use crate::archive::matrix::scan::scan_matrix_day;
use crate::archive::support::fixtures;
use crate::registry::log::read_log;
use crate::store::grid::SourceGrid;
use crate::store::manifest::{Provenance, SourceManifest};

fn multiple(cache: &Path) -> (Build, DayManifest, tempfile::TempDir) {
    let archive = tempfile::tempdir().unwrap();
    for relative in [
        "INDICES/NIFTY/2026-10-29.bin.zst",
        "INDICES_FnO/2026-10-29.bin.zst",
    ] {
        let path = archive.path().join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let root = if relative.starts_with("INDICES/") {
            "archive"
        } else {
            "matrix"
        };
        fs::copy(fixtures().join(root).join(relative), path).unwrap();
    }
    let registry =
        read_log(&fs::read(fixtures().join("registry/registry.v1.matrix.log")).unwrap()).registry;
    let date = date!(2026 - 10 - 29);
    let chain = chain_day_files(
        archive.path(),
        Underlying::from_name("NIFTY").unwrap(),
        date,
    )
    .unwrap()
    .unwrap();
    let axes = scan_day_axes(&chain);
    let matrix = matrix_day_files(archive.path(), MatrixKind::IndexFno, date)
        .unwrap()
        .unwrap();
    let scan = scan_matrix_day(&matrix);
    let grids = [
        SourceGrid::chain(&axes, &registry, LIMIT).unwrap(),
        SourceGrid::matrix(&scan, &registry, LIMIT).unwrap(),
    ];
    let provenance = [
        chain
            .segments
            .iter()
            .zip(&axes.scan().segments)
            .map(|(file, scan)| ok(Provenance::capture(archive.path(), file, scan)))
            .collect(),
        matrix
            .segments
            .iter()
            .zip(&scan.segments)
            .map(|(file, scan)| ok(Provenance::capture(archive.path(), file, scan)))
            .collect(),
    ];
    let build = ok(Build::begin(cache, archive.path(), date, "multiple", LIMIT));
    let mut sources = BTreeMap::new();
    for (grid, provenance) in grids.iter().zip(provenance) {
        let mut files = BTreeMap::new();
        for name in ["grid.bin", "ts_ms.col", "securities.bin", "ltp.col"] {
            files.insert(
                name.to_string(),
                ok(build.write_file(grid.source(), name, PAYLOAD)),
            );
        }
        let metadata = ok(SourceManifest::new(
            grid,
            provenance,
            files,
            grid.len() as u64,
        ));
        sources.insert(grid.source().to_string(), metadata);
    }
    let day = ok(DayManifest::new(date, 1_793_245_600_000, sources));
    (build, day, archive)
}

#[test]
fn a_multi_source_day_keeps_distinct_times_and_refuses_a_bad_secondary_source() {
    let cache = tempfile::tempdir().unwrap();
    let (build, day, archive) = multiple(cache.path());
    ok(build.publish(&day, Expected::Absent));
    let catalog = ok(Catalog::open(cache.path(), LIMIT));
    let date = date!(2026 - 10 - 29);
    let chain = ok(catalog.lookup(date, "INDICES/NIFTY", archive.path(), false)).unwrap();
    let matrix = ok(catalog.lookup(date, "INDICES_FnO", archive.path(), false)).unwrap();
    assert_eq!(chain.manifest.first_timestamp_ms, Some(1_793_245_500_500));
    assert_eq!(matrix.manifest.first_timestamp_ms, Some(1_793_245_500_700));
    assert!(chain.manifest.ids.contains(&1));
    assert!(matrix.manifest.ids.contains(&1));
    assert_ne!(chain.directory, matrix.directory);
    let mut corrupt = PAYLOAD.to_vec();
    corrupt[0] ^= 1;
    fs::write(ok(matrix.file("ltp.col")), corrupt).unwrap();
    assert!(
        catalog
            .lookup(date, "INDICES/NIFTY", archive.path(), false)
            .is_err()
    );
}

#[test]
fn adding_a_chain_or_matrix_segment_invalidates_the_entire_cached_day() {
    for source in ["INDICES/NIFTY", "INDICES_FnO"] {
        let cache = tempfile::tempdir().unwrap();
        let (build, day, archive) = multiple(cache.path());
        ok(build.publish(&day, Expected::Absent));
        let catalog = ok(Catalog::open(cache.path(), LIMIT));
        let date = date!(2026 - 10 - 29);
        fs::copy(
            archive.path().join(source).join("2026-10-29.bin.zst"),
            archive.path().join(source).join("2026-10-29.p2.bin.zst"),
        )
        .unwrap();
        let result = catalog.lookup(date, "INDICES/NIFTY", archive.path(), false);
        assert!(
            result.is_err(),
            "added {source} segment remained usable: {result:?}"
        );
    }
}
