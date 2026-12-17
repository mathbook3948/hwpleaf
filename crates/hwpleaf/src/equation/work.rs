#[cfg(test)]
use std::cell::Cell;

#[cfg(test)]
thread_local! {
    static WORK: Cell<u64> = const { Cell::new(0) };
}

#[cfg(test)]
pub(super) fn tick() {
    WORK.with(|work| work.set(work.get() + 1));
}

#[cfg(not(test))]
pub(super) fn tick() {}

#[cfg(test)]
pub(super) fn reset() {
    WORK.with(|work| work.set(0));
}

#[cfg(test)]
pub(super) fn get() -> u64 {
    WORK.with(Cell::get)
}
