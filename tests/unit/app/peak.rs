use super::*;

#[test]
fn the_peak_resident_set_is_read_from_the_vmhwm_line() {
    assert_eq!(vm_hwm_kib("VmHWM:\t    2040 kB"), Some(2040));
    let status = "Name:\tssp-app\nVmPeak:\t  123456 kB\nVmHWM:\t   51200 kB\nVmRSS:\t   40960 kB\n";
    assert_eq!(vm_hwm_kib(status), Some(51_200));
}

#[test]
fn a_status_without_the_line_or_with_a_malformed_number_gives_none() {
    for status in [
        "",
        "Name:\tssp-app\nVmRSS:\t   40960 kB\n",
        "VmHWM:\t   abc kB",
        "VmHWM:\t   -5 kB",
        "VmHWM:\t   2040 MB",
        "VmHWM:\t   2040",
        "VmHWM:\t   2040 kB extra",
        "VmHWM:",
    ] {
        assert_eq!(vm_hwm_kib(status), None, "{status:?}");
    }
}

#[test]
fn this_process_reports_a_peak_above_zero() {
    assert!(peak_rss_kib().is_some_and(|kib| kib > 0));
}
