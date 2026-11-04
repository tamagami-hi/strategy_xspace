use super::*;
use crate::results::table::{read_table, write_table};

#[test]
fn a_figure_holds_its_value_or_its_reason_and_always_its_counts() {
    let counts = Counts {
        total: 9,
        left_out: 2,
    };
    let known = Figure::of(counts, Ok(0.5));
    assert_eq!((known.value, known.unknown), (Some(0.5), None));
    let unknown: Figure<f64> = Figure::of(counts, Err(Unknown::TooFewTrials));
    assert_eq!(unknown.value, None);
    assert_eq!(unknown.unknown, Some(Unknown::TooFewTrials));
    assert_eq!((unknown.trials_total, unknown.trials_left_out), (9, 2));
}

#[test]
fn the_combinations_table_reads_back_as_written_with_its_schema() {
    let folder = tempfile::tempdir().expect("a folder");
    let path = folder.path().join(CSCV_FILE);
    let rows = vec![
        Selection {
            in_sample: 0.25,
            out_of_sample: -0.125,
            logit: -1.5,
        },
        Selection {
            in_sample: 0.5,
            out_of_sample: 0.0,
            logit: 0.0,
        },
    ];
    write_table(&path, &rows).expect("written");
    assert_eq!(read_table::<Selection>(&path).expect("read"), rows);
}

#[test]
fn a_walk_forward_keeps_each_window_s_combinations_in_a_file_of_its_own() {
    assert_eq!(cscv_file(None), "cscv.parquet");
    assert_eq!(cscv_file(Some(3)), "cscv.3.parquet");
}

#[test]
fn the_paths_table_reads_back_as_written_with_its_schema() {
    let folder = tempfile::tempdir().expect("a folder");
    let path = folder.path().join(cpcv_file(None));
    let rows = vec![
        PathSharpe {
            path: 0,
            sharpe: 0.25,
        },
        PathSharpe {
            path: 1,
            sharpe: -0.5,
        },
    ];
    write_table(&path, &rows).expect("written");
    assert_eq!(read_table::<PathSharpe>(&path).expect("read"), rows);
    assert_eq!(cpcv_file(Some(2)), "cpcv.2.parquet");
}
