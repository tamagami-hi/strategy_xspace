use super::*;
use std::fs;

fn root_with(files: &[(&str, &str)], folders: &[&str]) -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    for (name, text) in files {
        fs::write(root.path().join(name), text).unwrap();
    }
    for folder in folders {
        fs::create_dir(root.path().join(folder)).unwrap();
    }
    root
}

fn read(files: &[(&str, &str)], folders: &[&str]) -> (Figure, Figure) {
    let root = root_with(files, folders);
    cgroup_figures(root.path())
}

const CONTROLLERS: (&str, &str) = ("cgroup.controllers", "cpu memory\n");

#[test]
fn the_cgroup_figures_read_each_case_by_name() {
    let both = read(
        &[
            CONTROLLERS,
            ("memory.current", "123456\n"),
            ("memory.peak", "234567\n"),
        ],
        &[],
    );
    assert_eq!(both, (Figure::Bytes(123_456), Figure::Bytes(234_567)));
    let no_peak = read(&[CONTROLLERS, ("memory.current", "123456\n")], &[]);
    let unknown = Figure::Unknown;
    assert_eq!(no_peak, (Figure::Bytes(123_456), unknown(NO_MEMORY_PEAK)));
    let host = read(&[CONTROLLERS], &[]);
    let outside = unknown(NO_CONTAINER_CGROUP);
    assert_eq!(host, (outside, outside));
    let v1 = read(&[], &["memory"]);
    assert_eq!(v1, (unknown(CGROUP_V1), unknown(CGROUP_V1)));
    assert_eq!(read(&[], &[]), (unknown(NO_CGROUP), unknown(NO_CGROUP)));
    let garbled = read(
        &[CONTROLLERS, ("memory.current", "x"), ("memory.peak", "0\n")],
        &[],
    );
    assert_eq!(garbled, (unknown(UNREADABLE), Figure::Bytes(0)));
}

#[test]
fn the_allocator_is_named_by_the_build() {
    let allocator = allocator_figures();
    if cfg!(feature = "jemalloc") {
        let Allocator::Jemalloc {
            allocated,
            resident,
        } = allocator
        else {
            panic!("{allocator:?}");
        };
        let (Figure::Bytes(allocated), Figure::Bytes(resident)) = (allocated, resident) else {
            panic!("{allocated:?} {resident:?}");
        };
        assert!(
            resident >= allocated && allocated > 0,
            "{allocated} {resident}"
        );
    } else {
        assert_eq!(allocator, Allocator::System);
    }
}
