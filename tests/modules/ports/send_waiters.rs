use super::*;

#[test]
fn an_uncancellable_waiter_does_not_hold_up_the_next_waiter() {
    let first = Rc::new(Waiter::default());
    let second = Rc::new(Waiter::default());
    let queue = Rc::new(Cell::new(VecDeque::from([
        Rc::clone(&first),
        Rc::clone(&second),
    ])));
    let expected = [&first, &second];
    let mut attempts = 0;
    let result = drain_senders(&queue, |waiter| {
        assert!(
            attempts < 2,
            "shutdown must not retry an uncancellable waiter"
        );
        assert!(std::ptr::eq(
            std::ptr::from_ref(waiter),
            Rc::as_ptr(expected[attempts])
        ));
        attempts += 1;
        // An unsuccessful cancellation returns normally without resuming the
        // coroutine: no queue removal or other callback happens here.
        Ok::<_, ()>(())
    });
    assert_eq!(result, Ok(()));
    assert_eq!(attempts, 2);
    assert!(queue.with_taken(|pending| pending.is_empty()));
}

#[test]
fn sender_bailout_stops_the_drain_and_leaves_no_borrow_across_the_callback() {
    let queue = Rc::new(Cell::new(VecDeque::from([
        Rc::new(Waiter::default()),
        Rc::new(Waiter::default()),
    ])));
    assert_eq!(
        drain_senders(&queue, |_| {
            assert_eq!(queue.with_taken(|pending| pending.len()), 1);
            Err("bailout")
        }),
        Err("bailout")
    );
    assert_eq!(queue.with_taken(|pending| pending.len()), 1);
}
