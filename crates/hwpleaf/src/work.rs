#[cfg(test)]
use std::cell::Cell;

#[cfg(test)]
thread_local! {
    static COUNTED: Cell<u64> = const { Cell::new(0) };
}

#[cfg(test)]
pub(crate) fn add(units: usize) {
    COUNTED.with(|counted| counted.set(counted.get().saturating_add(units as u64)));
}

#[cfg(not(test))]
#[inline(always)]
pub(crate) fn add(_units: usize) {}

#[cfg(test)]
pub(crate) fn counted() -> u64 {
    COUNTED.with(Cell::get)
}

#[cfg(test)]
pub(crate) fn measure<T>(run: impl FnOnce() -> T) -> (T, u64) {
    let before = counted();
    let value = run();
    (value, counted().saturating_sub(before))
}

#[cfg(test)]
pub(crate) fn measure_file(file: &[u8]) -> (u64, usize) {
    let (text, work) = measure(|| crate::to_markdown_with(file, &crate::Options::default()));
    (work, text.map_or(0, |text| text.len()))
}

#[cfg(test)]
pub(crate) fn assert_files_linear(file_of: impl Fn(usize) -> Vec<u8>) {
    let (small_work, small_len) = measure_file(&file_of(50));
    let (large_work, large_len) = measure_file(&file_of(200));
    assert!(small_work > 0);
    assert!(
        large_work <= 5 * small_work + 4096,
        "work {small_work} then {large_work}"
    );
    assert!(
        large_len <= 5 * small_len + 4096,
        "output {small_len} then {large_len}"
    );
}
