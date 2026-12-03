use super::*;
use std::sync::atomic::Ordering;

#[test]
fn a_reader_reads_until_its_threads_halt_is_set_and_only_on_that_thread() {
    let flag = Arc::new(AtomicBool::new(false));
    let mut reader = Halting(&b"abcdef"[..]);
    within(Arc::clone(&flag), || {
        let mut two = [0; 2];
        reader.read_exact(&mut two).unwrap();
        assert_eq!(&two, b"ab");
        flag.store(true, Ordering::Relaxed);
        assert!(halted());
        let refused = reader.read(&mut two).unwrap_err();
        assert_eq!(refused.to_string(), HALTED);
        let elsewhere = std::thread::spawn(halted).join().unwrap();
        assert!(!elsewhere);
    });
    assert!(!halted());
    let mut rest = Vec::new();
    reader.read_to_end(&mut rest).unwrap();
    assert_eq!(rest, b"cdef");
}

#[test]
fn a_panic_inside_within_still_gives_the_thread_back_its_halt() {
    within(Arc::new(AtomicBool::new(true)), || {
        let unwound = std::panic::catch_unwind(|| {
            within(Arc::new(AtomicBool::new(false)), || panic!("a decoder bug"))
        });
        assert!(unwound.is_err());
        assert!(halted());
    });
    assert!(!halted());
}
