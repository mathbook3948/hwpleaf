use super::*;

fn limits(records: u64, bytes: u64) -> Limits {
    Limits {
        max_records: records,
        max_memory_bytes: bytes,
        ..Limits::default()
    }
}

#[test]
fn records_are_counted_until_the_limit() {
    let mut budget = Budget::new(&limits(2, 100));
    assert!(budget.record());
    assert!(budget.record());
    assert!(budget.alive());
    assert!(!budget.record());
    assert_eq!(budget.check().unwrap_err().kind(), ErrorKind::LimitExceeded);
}

#[test]
fn several_records_are_counted_at_once() {
    let mut budget = Budget::new(&limits(5, 100));
    assert!(budget.records(3));
    assert!(!budget.records(3));
    assert_eq!(budget.check().unwrap_err().kind(), ErrorKind::LimitExceeded);
}

#[test]
fn bytes_are_charged_until_the_limit_and_a_failure_stays() {
    let mut budget = Budget::new(&limits(10, 100));
    assert!(budget.bytes(60));
    assert!(budget.bytes(40));
    assert!(!budget.bytes(1));
    assert!(!budget.alive());
    assert!(!budget.bytes(0));
    assert!(!budget.record());
    assert!(
        budget
            .check()
            .unwrap_err()
            .to_string()
            .contains("100 bytes")
    );
}

#[test]
fn a_node_costs_its_size_with_room_to_grow_and_what_it_owns() {
    let mut budget = Budget::new(&limits(10, u64::MAX));
    assert!(budget.node::<u64>(5));
    let spent = u64::MAX - budget.bytes;
    assert_eq!(spent, (NODE_SLACK * size_of::<u64>() + 5) as u64);
}

#[test]
fn a_charge_that_cannot_be_counted_fails() {
    let mut budget = Budget::new(&limits(10, 100));
    assert!(!budget.bytes(usize::MAX));
}
