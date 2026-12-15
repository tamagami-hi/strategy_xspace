use super::*;
use serde_json::json;

const MIB: u64 = 1_048_576;
const GIB: u64 = 1024 * MIB;
const BUDGET: u64 = 384 * MIB;
const STAT: &str = "anon 3505254400\nfile 1804652544\ninactive_file 1777881088\n\
                    active_file 26738688\n";
const MEMINFO: &str = "MemTotal:       15275612 kB\nMemFree:         1000000 kB\n\
                       MemAvailable:    7731336 kB\n";

fn roomy() -> Readings {
    Readings {
        memory_limit: Some(6 * GIB),
        memory_used: Some(GIB),
        host_available: Some(10 * GIB),
        host_total: Some(15 * GIB),
        cpu_quota: Some(CpuQuota {
            quota: 600_000,
            period: 100_000,
        }),
    }
}

#[test]
fn beonedges_cgroup_and_meminfo_texts_read_as_bytes_and_cores() {
    assert_eq!(whole("6442450944\n"), Some(6 * GIB));
    assert_eq!(whole("max\n"), None);
    assert_eq!(whole("5325307904\n"), Some(5_325_307_904));
    assert_eq!(whole("five\n"), None);
    assert_eq!(inactive_file(STAT), Some(1_777_881_088));
    assert_eq!(inactive_file("anon 1\nfile 2\n"), None);
    assert_eq!(meminfo(MEMINFO, "MemTotal"), Some(15_275_612 * 1024));
    assert_eq!(meminfo(MEMINFO, "MemAvailable"), Some(7_731_336 * 1024));
    assert_eq!(meminfo("MemTotal: 15275612\n", "MemTotal"), None);
    assert_eq!(meminfo(MEMINFO, "SwapTotal"), None);
    assert_eq!(
        cpu_max("600000 100000\n"),
        Some(CpuQuota {
            quota: 600_000,
            period: 100_000
        })
    );
    assert_eq!(cpu_max("max 100000\n"), None);
    assert_eq!(cpu_max("600000 0\n"), None);
    assert_eq!(cpu_max("600000\n"), None);
}

#[test]
fn the_container_gauge_reads_its_working_set_less_inactive_file_and_the_hosts_meminfo() {
    let folder = tempfile::tempdir().unwrap();
    let cgroup = folder.path().join("cgroup");
    std::fs::create_dir(&cgroup).unwrap();
    for (name, text) in [
        ("memory.max", "6442450944\n"),
        ("memory.current", "5325307904\n"),
        ("memory.stat", STAT),
        ("cpu.max", "600000 100000\n"),
    ] {
        std::fs::write(cgroup.join(name), text).unwrap();
    }
    let meminfo_file = folder.path().join("meminfo");
    std::fs::write(&meminfo_file, MEMINFO).unwrap();
    let gauge = Machine {
        cgroup: cgroup.clone(),
        meminfo: meminfo_file,
    };
    assert_eq!(
        gauge.read(),
        Readings {
            memory_limit: Some(6 * GIB),
            memory_used: Some(5_325_307_904 - 1_777_881_088),
            host_available: Some(7_731_336 * 1024),
            host_total: Some(15_275_612 * 1024),
            cpu_quota: Some(CpuQuota {
                quota: 600_000,
                period: 100_000
            }),
        }
    );
    std::fs::write(cgroup.join("memory.max"), "max\n").unwrap();
    std::fs::write(cgroup.join("cpu.max"), "max 100000\n").unwrap();
    std::fs::remove_file(cgroup.join("memory.stat")).unwrap();
    let unlimited = gauge.read();
    assert_eq!(unlimited.memory_limit, None);
    assert_eq!(unlimited.memory_used, None);
    assert_eq!(unlimited.cpu_quota, None);
    let nowhere = Machine {
        cgroup: folder.path().join("absent"),
        meminfo: folder.path().join("absent"),
    };
    assert_eq!(nowhere.read(), Readings::default());
}

#[test]
fn with_every_gate_open_a_job_fits() {
    assert_eq!(room_for(&roomy(), BUDGET, 0), Ok(()));
    assert_eq!(room_for(&roomy(), BUDGET, 5), Ok(()));
}

#[test]
fn a_job_waits_once_builder_jobs_fill_the_containers_cores() {
    assert_eq!(room_for(&roomy(), BUDGET, 6), Err(Held::Cores));
    let half = Readings {
        cpu_quota: Some(CpuQuota {
            quota: 150_000,
            period: 100_000,
        }),
        ..roomy()
    };
    assert_eq!(room_for(&half, BUDGET, 1), Ok(()));
    assert_eq!(room_for(&half, BUDGET, 2), Err(Held::Cores));
}

#[test]
fn the_container_holds_the_budget_of_the_new_job_and_of_every_job_still_running() {
    let edge = Readings {
        memory_limit: Some(GIB + 3 * BUDGET),
        ..roomy()
    };
    assert_eq!(room_for(&edge, BUDGET, 2), Ok(()));
    let short = Readings {
        memory_limit: Some(GIB + 3 * BUDGET - 1),
        ..roomy()
    };
    assert_eq!(room_for(&short, BUDGET, 2), Err(Held::Container));
    assert_eq!(room_for(&short, BUDGET, 1), Ok(()));
    let over = Readings {
        memory_used: Some(7 * GIB),
        ..roomy()
    };
    assert_eq!(room_for(&over, BUDGET, 0), Err(Held::Container));
}

#[test]
fn the_host_keeps_a_fifth_of_its_memory_free_after_every_running_jobs_budget() {
    let total = 15 * GIB;
    let floor_edge = Readings {
        host_available: Some(total / 5 + 2 * BUDGET),
        ..roomy()
    };
    assert_eq!(room_for(&floor_edge, BUDGET, 1), Ok(()));
    let below = Readings {
        host_available: Some(total / 5 + 2 * BUDGET - 1),
        ..roomy()
    };
    assert_eq!(room_for(&below, BUDGET, 1), Err(Held::HostFloor));
    assert_eq!(room_for(&below, BUDGET, 0), Ok(()));
    let empty = Readings {
        host_available: Some(0),
        ..roomy()
    };
    assert_eq!(room_for(&empty, BUDGET, 0), Err(Held::HostFloor));
}

#[test]
fn an_unread_or_unlimited_figure_holds_the_job() {
    let blanks: [fn(&mut Readings); 5] = [
        |readings| readings.memory_limit = None,
        |readings| readings.memory_used = None,
        |readings| readings.host_available = None,
        |readings| readings.host_total = None,
        |readings| readings.cpu_quota = None,
    ];
    for blank in blanks {
        let mut readings = roomy();
        blank(&mut readings);
        assert_eq!(room_for(&readings, BUDGET, 0), Err(Held::Unread));
    }
    assert_eq!(room_for(&roomy(), u64::MAX, 1), Err(Held::Container));
}

#[test]
fn a_budget_is_a_positive_whole_number_of_mib() {
    assert_eq!(budget_of(Some(&json!(384))), Some(BUDGET));
    for value in [json!(0), json!(-1), json!(1.5), json!("384"), Value::Null] {
        assert_eq!(budget_of(Some(&value)), None, "{value}");
    }
    assert_eq!(budget_of(None), None);
    assert_eq!(budget_of(Some(&json!(u64::MAX))), None);
}
