use std::cell::Cell;

thread_local! {
    static PRICINGS: Cell<u32> = const { Cell::new(0) };
}

pub(crate) fn note() {
    PRICINGS.with(|count| count.set(count.get() + 1));
}

pub(crate) fn take() -> u32 {
    PRICINGS.with(|count| count.replace(0))
}
