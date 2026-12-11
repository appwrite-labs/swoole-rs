use super::*;

#[test]
fn rejection_discards_the_incomplete_residue_set() {
    let mut values = [u64::MAX, u64::MAX - 1, 8].into_iter();
    assert_eq!(
        system_random_with(-3, 3, || Ok(values.next().unwrap())).unwrap(),
        -2
    );
    assert_eq!(values.next(), None);
}

#[test]
fn signed_endpoints_and_power_of_two_ranges_accept_the_full_draw() {
    for (min, max, draw, expected) in [
        (i32::MIN, i32::MAX, 0, i32::MIN),
        (i32::MIN, i32::MAX, u32::MAX, i32::MAX),
        (i32::MIN, -1, 0, i32::MIN),
        (i32::MIN, -1, u32::MAX, -1),
        (0, i32::MAX, u32::MAX, i32::MAX),
        (-1, 0, u32::MAX, 0),
        (10, 20, 0, 10),
        (10, 20, 10, 20),
    ] {
        let mut values = std::iter::once(u64::from(draw));
        assert_eq!(
            system_random_with(min, max, || Ok(values.next().unwrap())).unwrap(),
            expected
        );
    }
}

#[test]
fn read_failure_after_a_rejected_draw_is_returned() {
    let mut calls = 0;
    let error = system_random_with(10, 20, || {
        calls += 1;
        if calls == 1 {
            Ok(u64::MAX)
        } else {
            Err(std::io::ErrorKind::UnexpectedEof.into())
        }
    })
    .unwrap_err();
    assert_eq!(calls, 2);
    assert_eq!(error.kind(), std::io::ErrorKind::UnexpectedEof);
}
