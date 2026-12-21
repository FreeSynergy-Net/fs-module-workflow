//! A tiny executor for the kit: the fakes answer at once, so one poll with a no-op waker is enough.
//!
//! Pattern: Null Object (a no-op waker) – one poll is enough because every fake answers at once.

use std::future::Future;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

/// Runs a future that never really waits (every fake answers immediately).
///
/// # Panics
/// When the future is not ready at the first poll: a fake that waits is a bug of the fake.
pub fn block_on<F: Future>(future: F) -> F::Output {
    let mut future = pin!(future);
    match future
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
    {
        Poll::Ready(value) => value,
        Poll::Pending => panic!("a kit fake must answer at once"),
    }
}
