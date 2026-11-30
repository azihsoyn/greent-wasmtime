//! Yielding through the global queue, so preempted green threads spread across
//! busy workers (Go: `goschedImpl` → `globrunqput`). The greent executor does this
//! directly; tokio only uses its inject queue for wakes from outside the runtime,
//! so under tokio the waker is handed to a dedicated thread.

use std::future::Future;
use std::pin::Pin;
use std::sync::OnceLock;
use std::sync::mpsc;
use std::task::{Context, Poll, Waker};

fn requeue_thread() -> &'static mpsc::Sender<Waker> {
    static TX: OnceLock<mpsc::Sender<Waker>> = OnceLock::new();
    TX.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<Waker>();
        std::thread::Builder::new()
            .name("greent-requeue".into())
            .spawn(move || rx.into_iter().for_each(Waker::wake))
            .expect("spawn requeue thread");
        tx
    })
}

pub struct YieldGlobal {
    sent: bool,
}

impl Future for YieldGlobal {
    type Output = ();
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        if self.sent {
            return Poll::Ready(());
        }
        self.sent = true;
        if crate::executor::yield_to_global() {
            cx.waker().wake_by_ref();
        } else {
            requeue_thread().send(cx.waker().clone()).expect("requeue thread alive");
        }
        Poll::Pending
    }
}

pub fn yield_global() -> YieldGlobal {
    YieldGlobal { sent: false }
}
