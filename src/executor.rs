//! A work-stealing executor specialised for green threads, modelled on Go's scheduler.
//!
//! - A woken task goes to the waking worker's `runnext` slot (runs as soon as the
//!   current task parks), so a handoff between two green threads stays on one core.
//!   If the waker keeps running instead, an idle worker steals it after
//!   `runnext::RUNNEXT_GRACE` (Go's `runqsteal` with `stealRunNextG`).
//! - Tasks woken alongside it go to the local queue, which thieves also leave
//!   alone for `LOCAL_QUEUE_GRACE` (Go does not wait there).
//!   `steal_early` shortens the first wait and drops the second.
//! - A preempted task goes to its own global queue, which workers look at
//!   after their own queues and the global one (and first every
//!   `FAIRNESS_INTERVAL` ticks), so a task that I/O or another task woke runs
//!   before ones that used up their time slice, and busy workers still even out.
//!   With `preempt_for_wakes`, tasks preempted only once or twice in a row have
//!   a queue of their own, which a busy worker looks at every `SHORT_EVERY`:
//!   otherwise hundreds of them waited for seconds under a steady load.
//!   With `preempt_long_running`, a preempted task that has waited for
//!   `MAX_WAIT_TICKS` takes turns with the other work: tasks of 1.5 to 4 ms,
//!   each preempted once or more, waited for seconds behind new ones.
//! - Every `FAIRNESS_INTERVAL` ticks a worker looks at the global queue first and
//!   runs its local queue before `runnext`, so a pair of threads handing off
//!   through `runnext` cannot starve the rest.
//! - An idle worker looks at its own queues and the global ones; only a
//!   spinner (at most half the busy workers) steals from other workers, then
//!   sleeps. As in Go (`findrunnable`, `wakep`), a sleeper is woken only when
//!   no worker is already spinning, and a spinner that finds work hands the
//!   searching role to a newly woken worker. Without the cap every idle worker
//!   polled the spawning worker's queue: on 18 workers Ayu's spawn loop took
//!   five times the CPU and ran 1.5 times longer.
//! - Fiber handoff (patched wasmtime): when a green thread blocks, its fiber can
//!   switch straight to another green thread's parked fiber (`pick_handoff`)
//!   instead of returning to this worker. Every task resumed that way joins the
//!   owner's "chain" and stays owned by this worker (RUNNING / NOTIFIED, never
//!   queued) until the owner's poll returns, because only then has the resumer
//!   frame on this worker's stack gone away.
//! - Stack compaction: a green thread parked for a while has the live part of
//!   its fiber stack copied to the heap and the stack's pages returned to the
//!   OS (`compact_idle`); the worker that next runs it copies the stack back
//!   first (`restore_stack`).

use std::cell::{Cell, RefCell, UnsafeCell};
use std::future::Future;
use std::pin::Pin;
use std::ptr::NonNull;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};
use std::task::{Context, Poll, Wake, Waker};

use futures_task::{ArcWake, waker_ref};
use std::thread::Thread;

use crossbeam_deque::{Injector, Steal, Stealer, Worker};

use crate::idle::{self, Idle};
use crate::runnext::{RUNNEXT_GRACE, RUNNEXT_GRACE_EARLY, RunNext};
use crate::saved_stack::SavedStack;
use crate::sync::spin_for;
use crate::task_state::{TaskState, Woken};
use wasmtime::HandoffTarget;

/// Same as tokio and Go (`schedtick % 61`).
const FAIRNESS_INTERVAL: u32 = 61;
/// Handoffs per owner poll before falling back to a normal suspension, so a
/// chain of threads passing work around cannot starve this worker's queue.
const HANDOFF_LIMIT: u32 = FAIRNESS_INTERVAL;
/// Rounds of re-checking every queue before a worker sleeps; avoids a sleep/wake
/// syscall pair when work shows up within a few microseconds.
const SPIN_ROUNDS: u32 = 64;
/// The same with `Executor::drive_io`, while other workers are awake: new work
/// comes from I/O, which nobody may look at until a worker sleeps.
const SPIN_ROUNDS_IO: u32 = 8;
/// How long a thief leaves another worker's non-empty local queue alone. A
/// notify that wakes several threads (a channel's waiters, say) queues them
/// there while the waker keeps running: stolen at once, each ran on another
/// core, found nothing to do and waited again, which made Ayu's pipeline
/// benchmark 7 times slower on two workers than on one.
const LOCAL_QUEUE_GRACE: Duration = Duration::from_micros(10);

/// A task parked through this many compactor passes gets its stack compacted
/// (with the default interval: idle for 100 to 200 ms).
const COMPACT_AFTER_PASSES: u32 = 2;

type BoxFuture = Pin<Box<dyn Future<Output = ()> + Send>>;

/// Cache-line aligned: `state` is CASed on every wake and handoff, and tasks
/// owned by different workers must not share a line. Unaligned, which tasks
/// ended up adjacent depended on allocation order, so unrelated code changes
/// swung 16-worker pingpong by up to 40%.
#[repr(align(128))]
struct Task {
    state: TaskState,
    /// Worker that last ran the task, for the migration counter.
    last_worker: AtomicUsize,
    /// Only the worker that moved `state` to RUNNING touches the future.
    future: UnsafeCell<Option<BoxFuture>>,
    exec: Arc<Shared>,
    /// The green thread's store while its fiber may be a handoff target. Written
    /// by the task's own poll (`set_green`), read by the worker that owns it.
    green: UnsafeCell<Option<HandoffTarget>>,
    /// The runtime's word about the green thread, checked before a handoff to
    /// it (`pick_handoff_if`): where its collection gate records how it
    /// parked. Written by the task's own poll (`set_green_tag`).
    green_tag: UnsafeCell<usize>,
    /// Context to resume this task's fiber with by handoff. Set while the task is
    /// in a chain; its waker holds an `Arc<Task>` (a cycle), dropped on release.
    handoff_waker: UnsafeCell<Option<Waker>>,
    handoff_cx: UnsafeCell<Option<Context<'static>>>,
    /// Worker whose chain (or poll) holds this task, `NO_WORKER` otherwise; lets
    /// a wake on that worker queue it for a handoff without scanning the chain.
    chain_worker: AtomicUsize,
    /// An address inside the task's fiber stack, recorded when it last parked
    /// (`note_stack`); 0 until then.
    stack_hint: AtomicUsize,
    /// Compactor pass during which the task last went IDLE.
    idle_pass: AtomicU32,
    /// How often in a row a run of the task ended with a preemption.
    preemptions: AtomicU32,
    /// In `Shared::tasks`. A task is listed when it first parks: one that
    /// never parks has no stack to compact, and spawns skip the list's lock.
    listed: AtomicBool,
    /// The green thread's guest stack, low end << 32 | top (`set_guest_stack`).
    guest_stack: AtomicU64,
    /// Where the green thread's guest `__stack_pointer` is stored; 0 if unknown.
    guest_sp: AtomicUsize,
    /// The guest's `greent:worker` global: the worker about to run the task
    /// is written there (`set_worker_slot`). Null if none.
    worker_slot: AtomicPtr<i32>,
    /// Releases pages of the memory that guest stack is in: its own run's,
    /// as runs of one `Program` share the executor. Null if unknown.
    guest_release: AtomicPtr<GuestRelease>,
    /// The fiber stack's contents while compacted. Written by the compactor
    /// (COMPACTING) and taken by the worker that next runs the task, or by a
    /// collection of a shared GC heap (`pause_compaction`).
    saved: SavedStack<crate::stack_cache::Saved>,
}

impl Drop for Task {
    fn drop(&mut self) {
        // Dropping the future may resume the fiber to unwind it.
        // SAFETY: the future, and so the fiber's stack, is still alive.
        self.saved.take(|saved| unsafe { saved.restore() });
    }
}

const NO_WORKER: usize = usize::MAX;

// SAFETY: `future`, `green` and the handoff context are only touched by the single
// worker that owns the task (RUNNING / NOTIFIED in its chain, or polling it), and
// ownership moves between workers through `state` (acquire/release).
unsafe impl Sync for Task {}
unsafe impl Send for Task {}

impl ArcWake for Task {
    fn wake_by_ref(arc_self: &Arc<Self>) {
        Task::wake_arc(arc_self);
    }
}

impl Task {
    fn wake_arc(this: &Arc<Task>) {
        match this.state.wake() {
            Woken::Schedule => this.exec.schedule_woken(this.clone()),
            Woken::Owned => note_chain_notified(this),
            Woken::Nothing => {}
        }
    }
}

/// Per-worker counters; each slot is written only by its own worker.
#[derive(Default)]
#[repr(align(128))]
struct WorkerStats {
    runs: AtomicU64,
    migrations: AtomicU64,
    steals: AtomicU64,
    sleeps: AtomicU64,
    wakes_sent: AtomicU64,
    handoffs: AtomicU64,
}

#[derive(Default, Debug, Clone, Copy)]
pub struct ExecStats {
    pub runs: u64,
    pub migrations: u64,
    pub steals: u64,
    pub sleeps: u64,
    pub wakes_sent: u64,
    pub handoffs: u64,
    pub compactions: u64,
    pub restores: u64,
    /// Bytes of waiting threads' guest stacks returned to the OS.
    pub guest_bytes_released: u64,
}

struct Shared {
    injector: Injector<Arc<Task>>,
    /// Tasks that used up their time slice (`yield_to_global`).
    preempted: Preempted<Arc<Task>>,
    /// With `preempt_for_wakes`, those that did so fewer than
    /// `LONG_PREEMPTIONS` times in a row and so may be about to finish.
    preempted_short: Preempted<Arc<Task>>,
    stealers: Vec<Stealer<Arc<Task>>>,
    runnext: Vec<RunNext<Task>>,
    stats: Vec<WorkerStats>,
    /// Each worker's OS thread (`pthread_t`), for asynchronous preemption.
    threads: Vec<AtomicUsize>,
    /// The threads in `block_on` (`pthread_t`), which run the main program.
    blocked_on: Mutex<Vec<usize>>,
    /// Whether each worker is polling a task, so a preemption signal can
    /// find a green thread to stop.
    polling: Vec<AtomicBool>,
    /// Whether each worker holds a handoff chain: its members (woken ones
    /// included) wait for the running green thread, invisible to the queues.
    chained: Vec<AtomicBool>,
    idle: Idle,
    /// Every spawned task, for the compactor; `None` when compaction is off.
    tasks: Option<Mutex<Vec<Weak<Task>>>>,
    /// Compactor passes so far.
    pass: AtomicU32,
    compactions: AtomicU64,
    restores: AtomicU64,
    guest_bytes_released: AtomicU64,
    /// Collections of a shared GC heap running (`pause_compaction`): they
    /// read and update the frames on parked fibers' stacks.
    gc_pauses: AtomicUsize,
    /// Worker threads that have not ended (`Executor::shutdown`).
    live_workers: AtomicUsize,
    /// Workers inside `in_place`, and how many calls of it still to refuse
    /// after one that took long.
    in_place: AtomicUsize,
    refuse: AtomicU32,
    /// Whether a task put in an empty runnext may skip waking a sleeper
    /// (`Executor::defer_wakes`), and whether one did since the last tick.
    lazy_wake: AtomicBool,
    /// `defer_wakes_when_alone`.
    lazy_alone: AtomicBool,
    deferred: AtomicBool,
    /// When each worker started the preempted task it polls, in ns since
    /// `epoch`; 0 while it polls another task or none.
    batch_since: Vec<AtomicU64>,
    /// A preempted task runs at least this long (ns) before a task that a
    /// thread outside the workers wakes stops it; `u64::MAX` for never.
    prompt_after: AtomicU64,
    /// Set by `steal_early`.
    early: AtomicBool,
    epoch: Instant,
    io: std::sync::OnceLock<Io>,
    #[cfg(target_os = "linux")]
    alarm: std::sync::OnceLock<Alarm>,
}

/// Runs a future on the calling thread and handles I/O while it is pending.
pub type BlockOn = Box<dyn Fn(Pin<&mut dyn Future<Output = ()>>) + Send + Sync>;
/// Handles the I/O that is ready, without waiting.
pub type PollIo = Box<dyn Fn() + Send + Sync>;

/// Who waits for I/O (`Executor::drive_io`): one idle worker, which then runs
/// the task it woke itself, or the `greent-io` thread while workers are busy
/// with long tasks.
struct Io {
    block_on: BlockOn,
    poll: PollIo,
    /// Ticks left since a long task last ran (`see_long`, `run_task`).
    /// Only then is the thread worth its context switches: otherwise a busy
    /// worker is soon back to look for I/O itself.
    long: AtomicUsize,
    /// Per worker, at the last tick: its runs, times 2, plus 1 in a task.
    ticked: Box<[AtomicU64]>,
    held: AtomicBool,
    /// The worker that waits, plus 1; 0 for none.
    worker: AtomicUsize,
    /// Wakes the future the waiting thread blocks on.
    waker: Mutex<Option<Waker>>,
    /// The thread should take over / give up.
    want: AtomicBool,
    give_up: AtomicBool,
    thread: std::sync::OnceLock<Thread>,
    releases: AtomicU64,
    seen: AtomicU64,
    /// Turns after which the thread is called even with no other worker busy:
    /// I/O was ready before the last worker waited for it.
    late: AtomicUsize,
}

/// A wait that ends sooner had its I/O ready before.
const LATE_IO: Duration = Duration::from_micros(3);
const LATE_TURNS: usize = 64;
/// How many ticks after a long task the I/O thread helps out.
const LONG_TICKS: usize = 50;
/// A task preempted this often in a row is a long one.
const LONG_PREEMPTIONS: u32 = 3;
/// How often (ns) a worker with other work takes a task from `preempted_short`.
const SHORT_EVERY: u64 = 3_000_000;
/// A busy worker looks for I/O before every this many tasks (as in tokio).
const POLL_IO_EVERY: u32 = 61;

impl Io {
    fn wake(&self) {
        let waker = self.waker.lock().unwrap().take();
        if let Some(w) = waker {
            w.wake();
        }
    }

    /// For every tick: a worker in a task now and at the last tick that has
    /// begun at most two in between runs a long one.
    fn see_long(&self, exec: &Shared) {
        let mut long = self.long.load(Ordering::Relaxed).saturating_sub(1);
        for (id, last) in self.ticked.iter().enumerate() {
            let polling = exec.polling[id].load(Ordering::Relaxed);
            let now = exec.stats[id].runs.load(Ordering::Relaxed) * 2 + u64::from(polling);
            let before = last.swap(now, Ordering::Relaxed);
            if polling && before % 2 == 1 && now - before <= 4 {
                long = LONG_TICKS;
            }
        }
        self.long.store(long, Ordering::Relaxed);
    }

    /// Handles I/O until `done`; `wake` has it checked again.
    fn drive(&self, done: impl Fn() -> bool) {
        let fut = std::pin::pin!(std::future::poll_fn(|cx| {
            *self.waker.lock().unwrap() = Some(cx.waker().clone());
            if done() { Poll::Ready(()) } else { Poll::Pending }
        }));
        (self.block_on)(fut);
    }

    fn release(&self) {
        self.releases.fetch_add(1, Ordering::Relaxed);
        self.held.store(false, Ordering::SeqCst);
    }

    fn call_thread(&self) {
        self.want.store(true, Ordering::Release);
        if let Some(t) = self.thread.get() {
            t.unpark();
        }
    }
}

/// The ticker's alarm clock while it has nothing to do (`Executor::next_tick`):
/// a worker that starts a task moves the alarm ahead, so it rings only once a
/// task runs for a tick. Every tick would disturb the only busy worker, which
/// with one connection cost up to a third of the requests.
#[cfg(target_os = "linux")]
struct Alarm {
    timer: std::os::fd::OwnedFd,
    /// Whether the ticker waits for the alarm.
    on: AtomicBool,
    /// When a worker last moved it, in ns since `Shared::epoch`.
    moved: AtomicU64,
    period: AtomicU64,
}

/// Ticks in a row with nothing to do before the ticker waits for the alarm.
#[cfg(target_os = "linux")]
const QUIET_TICKS: u32 = 16;

#[cfg(target_os = "linux")]
impl Alarm {
    fn new() -> Option<Self> {
        use std::os::fd::FromRawFd;
        // SAFETY: plain syscall; the descriptor it returns has no other owner.
        let timer = unsafe {
            let fd = libc::timerfd_create(libc::CLOCK_MONOTONIC, libc::TFD_CLOEXEC);
            (fd >= 0).then(|| std::os::fd::OwnedFd::from_raw_fd(fd))
        }?;
        Some(Self { timer, on: AtomicBool::new(false), moved: AtomicU64::new(0), period: AtomicU64::new(0) })
    }

    /// Has the alarm ring `ns` from now instead of when it would have.
    fn set(&self, ns: u64) {
        use std::os::fd::AsRawFd;
        let zero = libc::timespec { tv_sec: 0, tv_nsec: 0 };
        let at = libc::timespec { tv_sec: (ns / 1_000_000_000) as _, tv_nsec: (ns % 1_000_000_000) as _ };
        let spec = libc::itimerspec { it_interval: zero, it_value: at };
        // SAFETY: `timer` is open and `spec` outlives the call.
        unsafe { libc::timerfd_settime(self.timer.as_raw_fd(), 0, &spec, std::ptr::null_mut()) };
    }

    /// Waits until the alarm rings; false on an error.
    fn wait(&self) -> bool {
        use std::os::fd::AsRawFd;
        let mut n = 0u64;
        // SAFETY: reads 8 bytes into `n`.
        unsafe { libc::read(self.timer.as_raw_fd(), (&raw mut n).cast(), 8) == 8 }
    }

    /// A worker is about to run a task. A syscall only every quarter period.
    fn task_starts(&self, exec: &Shared) {
        if !self.on.load(Ordering::Relaxed) {
            return;
        }
        // With others awake the short tasks of one must not hide another's
        // long one: the alarm rings, and the ticks go on.
        if exec.idle.busy() > 1 {
            return;
        }
        let now = exec.epoch.elapsed().as_nanos() as u64;
        let period = self.period.load(Ordering::Relaxed);
        if now.saturating_sub(self.moved.load(Ordering::Relaxed)) >= period / 4 {
            self.moved.store(now, Ordering::Relaxed);
            self.set(period);
        }
    }
}

/// With more preempted tasks than this per worker waiting, a wake stops none.
#[cfg(unix)]
const PREEMPTED_PER_WORKER: usize = 4;

/// A queue of preempted tasks that tells when the first has waited for long.
struct Preempted<T> {
    queue: Injector<T>,
    /// Tasks put in and taken out so far.
    pushed: AtomicU64,
    taken: AtomicU64,
    /// `pushed` as it was `MAX_WAIT_TICKS` ago.
    due: AtomicU64,
}

/// A task preempted this many ticks ago takes turns with the other work.
/// After 20 ticks, a short task beside long ones waited longer more often.
const MAX_WAIT_TICKS: usize = 50;

impl<T> Default for Preempted<T> {
    fn default() -> Self {
        Self { queue: Injector::new(), pushed: AtomicU64::new(0), taken: AtomicU64::new(0), due: AtomicU64::new(0) }
    }
}

impl<T> Preempted<T> {
    fn push(&self, task: T) {
        self.pushed.fetch_add(1, Ordering::Relaxed);
        self.queue.push(task);
    }

    /// One at a time: a batch would land in the local queue, ahead of woken tasks.
    fn take(&self) -> Option<T> {
        loop {
            match self.queue.steal() {
                Steal::Success(t) => {
                    self.taken.fetch_add(1, Ordering::Relaxed);
                    return Some(t);
                }
                Steal::Empty => return None,
                Steal::Retry => {}
            }
        }
    }

    /// The first task, if it was put in `MAX_WAIT_TICKS` ago or earlier.
    fn take_due(&self) -> Option<T> {
        if self.due.load(Ordering::Relaxed) <= self.taken.load(Ordering::Relaxed) {
            return None;
        }
        self.take()
    }

    /// Called every tick, with `pushed` at the ticks before.
    #[cfg(unix)]
    fn tick(&self, before: &mut std::collections::VecDeque<u64>) {
        before.push_back(self.pushed.load(Ordering::Relaxed));
        if before.len() > MAX_WAIT_TICKS
            && let Some(due) = before.pop_front()
        {
            self.due.store(due, Ordering::Relaxed);
        }
    }

    fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }

    #[cfg(unix)]
    fn len(&self) -> usize {
        self.queue.len()
    }
}

/// What `Executor::preempt_long_running` keeps between ticks. Per worker: the
/// tasks it had begun at the last tick, and how many ticks in a row that number
/// stayed. For the two queues of preempted tasks: see `Preempted::tick`.
#[derive(Default)]
pub struct Slices(Vec<(u64, u32)>, [std::collections::VecDeque<u64>; 2]);

impl Slices {
    /// Notes how many tasks worker `id` had begun by this tick. Returns for how
    /// many ticks before this one the last of them has been running.
    fn ticks(&mut self, id: usize, runs: u64) -> u32 {
        let (last, ticks) = &mut self.0[id];
        *ticks = if *last == runs { ticks.saturating_add(1) } else { 0 };
        *last = runs;
        *ticks
    }
}

/// Returns the dead part of a guest stack to the OS: (lo, sp) -> bytes.
pub type GuestRelease = Box<dyn Fn(u32, u32) -> usize + Send + Sync>;

impl Shared {
    /// Whether this worker may defer a wake (`defer_wakes_when_alone`).
    fn may_defer(&self, ctx: &WorkerCtx) -> bool {
        if !self.lazy_alone.load(Ordering::Relaxed) {
            return true;
        }
        let n = if self.idle.busy() <= 1 { ctx.alone.get().saturating_add(1) } else { 0 };
        ctx.alone.set(n);
        if n >= ALONE_WAKES {
            return true;
        }
        // A worker that wakes others is never alone: try without now and then.
        let k = ctx.not_alone.get().wrapping_add(1);
        ctx.not_alone.set(k);
        k % PROBE_EVERY < 2 * ALONE_WAKES
    }

    fn schedule_woken(self: &Arc<Self>, task: Arc<Task>) {
        let local = match current_ctx().filter(|ctx| Arc::ptr_eq(&ctx.exec, self)) {
            Some(ctx) => {
                let prev = self.runnext[ctx.id].put(task);
                let had_prev = prev.is_some();
                if let Some(prev) = prev {
                    ctx.local.push(prev);
                }
                // Woken by the I/O this idle worker waits for: it runs the task.
                if ctx.driving.get() && !had_prev && !ctx.got.get() {
                    ctx.got.set(true);
                    self.io.get().expect("the worker waits for I/O").wake();
                    return;
                }
                // Only a wake that would happen is worth deferring: with every
                // worker busy, or one spinning, the old path costs nothing.
                if self.lazy_wake.load(Ordering::Relaxed)
                    && !had_prev
                    && !ctx.deferred_wake.get()
                    && self.may_defer(ctx)
                    && self.idle.would_wake()
                {
                    let eager = ctx.eager_wakes.get();
                    if eager == 0 {
                        // This worker runs the task once the current one parks;
                        // wake a sleeper only if more work queues up meanwhile.
                        ctx.deferred_wake.set(true);
                        ctx.deferred_at.set(Some(Instant::now()));
                        self.deferred.store(true, Ordering::Relaxed);
                        return;
                    }
                    ctx.eager_wakes.set(eager - 1);
                }
                ctx.deferred_wake.set(false);
                None
            }
            None => Some(task),
        };
        // With a queue already, of woken tasks or of ones stopped before,
        // stopping another only makes the stopped ones wait longer.
        #[cfg(unix)]
        let alone = local.is_some()
            && self.injector.is_empty()
            && self.preempted.len() + self.preempted_short.len()
                <= PREEMPTED_PER_WORKER * self.stealers.len();
        if let Some(task) = local {
            self.injector.push(task);
        }
        // Even for runnext: the waker may keep running, and then a woken
        // spinner steals the task (Go's `ready` calls `wakep` the same way).
        self.wake_one();
        #[cfg(unix)]
        if alone {
            self.preempt_batch();
        }
        // The next idle worker waits for I/O itself.
        if IO_THREAD.with(|t| t.get()) {
            let io = self.io.get().expect("the I/O thread runs");
            if self.idle.busy() <= 1 || io.long.load(Ordering::Relaxed) == 0 {
                io.give_up.store(true, Ordering::Release);
                io.wake();
            }
        }
    }

    /// With every worker busy, stops the task that has run longest of those
    /// that used up a time slice before, so its worker takes the new one now
    /// instead of at the next tick.
    #[cfg(unix)]
    fn preempt_batch(&self) {
        let after = self.prompt_after.load(Ordering::Relaxed);
        if after == u64::MAX || !self.idle.all_busy() {
            return;
        }
        let Some(id) = self.take_batch(self.epoch.elapsed().as_nanos() as u64, after) else { return };
        let thread = self.threads[id].load(Ordering::Relaxed);
        if thread != 0 && self.polling[id].load(Ordering::Relaxed) {
            crate::preempt::signal(thread as libc::pthread_t);
        }
    }

    /// The worker whose preempted task has run longest, if for `after` ns at
    /// `now`. Each run of a task is returned once: the next wake stops another.
    #[cfg(unix)]
    fn take_batch(&self, now: u64, after: u64) -> Option<usize> {
        let (since, id) = (0..self.batch_since.len())
            .map(|id| (self.batch_since[id].load(Ordering::Relaxed), id))
            .filter(|(since, _)| *since != 0)
            .min()?;
        let won = now.saturating_sub(since) >= after
            && self.batch_since[id].compare_exchange(since, 0, Ordering::Relaxed, Ordering::Relaxed).is_ok();
        won.then_some(id)
    }

    /// Wakes a sleeper as the new spinner, unless someone is already spinning.
    fn wake_one(&self) {
        if self.idle.wake_one()
            && let Some(ctx) = current_ctx()
        {
            inc(&ctx.exec.stats[ctx.id].wakes_sent);
        }
    }

    fn has_visible_work(&self) -> bool {
        !self.injector.is_empty()
            || !self.preempted.is_empty()
            || !self.preempted_short.is_empty()
            || self.stealers.iter().any(|s| !s.is_empty())
            || self.runnext.iter().any(|r| !r.is_empty())
    }
}

fn inc(c: &AtomicU64) {
    c.store(c.load(Ordering::Relaxed) + 1, Ordering::Relaxed);
}

struct WorkerCtx {
    id: usize,
    exec: Arc<Shared>,
    local: Worker<Arc<Task>>,
    /// This worker waits for I/O, and has queued a task for itself since.
    driving: Cell<bool>,
    got: Cell<bool>,
    /// The task that asked (`yield_to_global`) to be requeued on the global queue.
    requeue_global: Cell<*const Task>,
    /// The task whose poll is on this worker's stack (it owns the resumer frame
    /// every fiber in the chain returns to), and the Context of that poll.
    owner: Cell<*const Task>,
    owner_cx: Cell<Option<NonNull<Context<'static>>>>,
    /// The task whose fiber is running right now: the owner or a handoff target.
    current: Cell<*const Task>,
    /// Tasks resumed by handoff during the owner's poll, owned until released.
    chain: RefCell<Vec<Arc<Task>>>,
    /// Owner / chain members notified on this worker since they parked.
    chain_ready: RefCell<std::collections::VecDeque<*const Task>>,
    handoffs: Cell<u32>,
    /// A task went to this worker's empty runnext without waking a sleeper.
    deferred_wake: Cell<bool>,
    /// Wakes in a row with no other worker awake.
    alone: Cell<u32>,
    /// Wakes while `alone` was too low to defer them.
    not_alone: Cell<u32>,
    /// Deferred tasks in a row that waited longer than `ALONE_LIMIT`.
    waited: Cell<u32>,
    deferred_at: Cell<Option<Instant>>,
    /// Wakes to send at once before deferring again: the last deferred task
    /// waited too long (`DEFER_LIMIT`) for the running one to park.
    eager_wakes: Cell<u32>,
    /// When this worker last looked at `preempted_short` first, in ns since `epoch`.
    short_at: Cell<u64>,
    /// The last task it took was one that had waited for `MAX_WAIT_TICKS`.
    took_due: Cell<bool>,
    /// Finished tasks nobody else holds, and the blocks of finished futures,
    /// for the next spawns on this worker.
    spare_tasks: RefCell<Vec<Arc<Task>>>,
    spare_futures: RefCell<SpareBlocks>,
}

/// Spare tasks and future blocks kept per worker.
const SPARES: usize = 64;
/// Larger future blocks are freed, so spares stay under about 300 KB a worker.
const SPARE_BLOCK_MAX: usize = 4096;

/// Heap blocks that held a finished future, by layout: a spawn of a future
/// with the same layout moves into one instead of allocating.
#[derive(Default)]
struct SpareBlocks(Vec<(std::alloc::Layout, NonNull<u8>)>);

impl SpareBlocks {
    fn take(&mut self, layout: std::alloc::Layout) -> Option<NonNull<u8>> {
        let i = self.0.iter().rposition(|(l, _)| *l == layout)?;
        Some(self.0.swap_remove(i).1)
    }
}

impl Drop for SpareBlocks {
    fn drop(&mut self) {
        for (layout, p) in self.0.drain(..) {
            // SAFETY: each block came from a Box of a future with this layout.
            unsafe { std::alloc::dealloc(p.as_ptr(), layout) };
        }
    }
}

/// `Box::pin(fut)`, in a spare block of this worker when one fits.
fn boxed<F: Future<Output = ()> + Send + 'static>(exec: &Arc<Shared>, fut: F) -> BoxFuture {
    let layout = std::alloc::Layout::new::<F>();
    if layout.size() != 0
        && let Some(ctx) = current_ctx()
        && Arc::ptr_eq(&ctx.exec, exec)
        && let Some(p) = ctx.spare_futures.borrow_mut().take(layout)
    {
        let p = p.as_ptr().cast::<F>();
        // SAFETY: the block was allocated by the global allocator with F's
        // layout, and nothing else points to it.
        unsafe {
            p.write(fut);
            return Pin::from(Box::from_raw(p));
        }
    }
    Box::pin(fut)
}

/// Drops a finished future and keeps its block for `boxed`.
fn recycle_future(ctx: &WorkerCtx, fut: BoxFuture) {
    let layout = std::alloc::Layout::for_value(&*fut);
    if layout.size() == 0 || layout.size() > SPARE_BLOCK_MAX || ctx.spare_futures.borrow().0.len() >= SPARES {
        drop(fut);
        return;
    }
    // SAFETY: the future is dropped in place and its block is never used as a
    // Box again; `boxed` or `SpareBlocks::drop` takes it from here.
    unsafe {
        let raw = Box::into_raw(Pin::into_inner_unchecked(fut));
        std::ptr::drop_in_place(raw);
        ctx.spare_futures.borrow_mut().0.push((layout, NonNull::new_unchecked(raw.cast::<u8>())));
    }
}

/// How long a deferred wake may leave a task waiting in runnext before this
/// worker stops deferring for `EAGER_WAKES` wakes (a parent that spawns a child
/// and keeps computing would otherwise run in series with it).
const DEFER_LIMIT: Duration = Duration::from_micros(5);
const EAGER_WAKES: u32 = 64;
/// `defer_wakes_when_alone`: the wakes in a row with no other worker awake
/// before one is deferred, and its `DEFER_LIMIT`.
const ALONE_WAKES: u32 = 16;
const ALONE_LIMIT: Duration = Duration::from_micros(100);
/// Tasks in a row over the limit before wakes are sent at once.
const ALONE_WAITED: u32 = 4;
/// Out of this many wakes that are not deferred, `2 * ALONE_WAKES` are, to
/// find out whether the other workers were awake only because of them.
const PROBE_EVERY: u32 = 512;

thread_local! {
    static IO_THREAD: Cell<bool> = const { Cell::new(false) };
    /// This worker's context; set once when the worker starts and never freed
    /// while the thread runs. A raw pointer: no RefCell/Rc work on hot paths.
    static CURRENT: Cell<*const WorkerCtx> = const { Cell::new(std::ptr::null()) };
}

/// The calling worker's context, if this is an greent worker thread.
fn current_ctx() -> Option<&'static WorkerCtx> {
    // SAFETY: the context outlives its worker thread's loop, which never ends.
    CURRENT.with(|c| unsafe { c.get().as_ref() })
}

/// The calling worker's index, if this is a greent worker thread.
pub fn current_worker() -> Option<usize> {
    current_ctx().map(|ctx| ctx.id)
}

/// Called from inside a task's poll: when the task returns Pending after waking
/// itself, put it on the global queue instead of the local one. False when not
/// running on an greent worker (the caller must requeue some other way).
pub fn yield_to_global() -> bool {
    match current_ctx() {
        Some(ctx) => {
            ctx.requeue_global.set(ctx.current.get());
            true
        }
        None => false,
    }
}

/// A task held by a worker's chain was notified; if that is this worker, queue
/// it as a handoff candidate. Wakes from elsewhere are picked up on release.
fn note_chain_notified(t: &Arc<Task>) {
    let w = t.chain_worker.load(Ordering::Relaxed);
    if w == NO_WORKER {
        return;
    }
    if let Some(ctx) = current_ctx()
        && ctx.id == w
        && Arc::ptr_eq(&ctx.exec, &t.exec)
    {
        ctx.chain_ready.borrow_mut().push_back(Arc::as_ptr(t));
    }
}

/// Called by a green thread's task future (outside its fiber) to register or
/// clear its store as a handoff target. No-op off greent workers.
pub fn set_green(target: Option<HandoffTarget>) {
    if let Some(ctx) = current_ctx() {
        let owner = ctx.owner.get();
        if !owner.is_null() {
            // SAFETY: the owner is being polled by this worker, which owns it.
            unsafe { *(*owner).green.get() = target };
        }
    }
}

/// An `in_place` call that takes this long held up its worker for too long,
/// and the next `REFUSE` ones are refused.
const LONG_CALL: Duration = Duration::from_millis(1);
const REFUSE: u32 = 64;

/// Runs `f`, which may block for a short time, on the calling worker. Gives it
/// back off greent workers, when no other worker would be left for the other
/// tasks, and for a while after a call that took long.
pub(crate) fn in_place<R, F: FnOnce() -> R>(f: F) -> Result<R, F> {
    struct Inside<'a>(&'a AtomicUsize);
    impl Drop for Inside<'_> {
        fn drop(&mut self) {
            self.0.fetch_sub(1, Ordering::Relaxed);
        }
    }
    let Some(ctx) = current_ctx() else { return Err(f) };
    let exec = &ctx.exec;
    let refuse = exec.refuse.load(Ordering::Relaxed);
    if refuse > 0 {
        exec.refuse.store(refuse - 1, Ordering::Relaxed);
        return Err(f);
    }
    let before = exec.in_place.fetch_add(1, Ordering::Relaxed);
    let inside = Inside(&exec.in_place);
    if before + 1 >= exec.stealers.len() {
        return Err(f);
    }
    // What this worker was about to run goes to another one.
    if !exec.runnext[ctx.id].is_empty() || !exec.stealers[ctx.id].is_empty() {
        ctx.deferred_wake.set(false);
        exec.wake_one();
    }
    let start = Instant::now();
    let r = f();
    drop(inside);
    if start.elapsed() >= LONG_CALL {
        exec.refuse.store(REFUSE, Ordering::Relaxed);
    }
    Ok(r)
}

/// Whether tasks wait for a worker, seen from one. False off greent workers.
pub(crate) fn others_wait() -> bool {
    current_ctx().is_some_and(|ctx| ctx.exec.has_visible_work())
}

/// Called by a green thread's task future (outside its fiber): the word
/// `pick_handoff_if` passes to its check. No-op off greent workers.
pub fn set_green_tag(tag: usize) {
    if let Some(ctx) = current_ctx() {
        let owner = ctx.owner.get();
        if !owner.is_null() {
            // SAFETY: as in `set_green`.
            unsafe { *(*owner).green_tag.get() = tag };
        }
    }
}

/// Called from a blocking fiber: picks a green thread whose fiber is parked
/// and that this worker may run, claims it, and returns its store and the
/// Context to resume it with. `None` means: suspend normally.
pub fn pick_handoff() -> Option<(HandoffTarget, NonNull<Context<'static>>)> {
    pick_handoff_if(|_| true).map(|(target, cx, _)| (target, cx))
}

/// `pick_handoff`, among green threads whose tag (`set_green_tag`) `accept`
/// takes; also returns the tag.
pub fn pick_handoff_if(accept: impl Fn(usize) -> bool) -> Option<(HandoffTarget, NonNull<Context<'static>>, usize)> {
    let ctx = current_ctx()?;
    let owner = ctx.owner.get();
    if owner.is_null() || ctx.handoffs.get() >= HANDOFF_LIMIT {
        return None;
    }
    let picked = claim_runnext(ctx, &accept).or_else(|| claim_notified(ctx, &accept))?;
    ctx.handoffs.set(ctx.handoffs.get() + 1);
    inc(&ctx.exec.stats[ctx.id].handoffs);
    Some(picked)
}

/// The runnext task, if it is a green thread with a parked fiber.
fn claim_runnext(
    ctx: &WorkerCtx,
    accept: &impl Fn(usize) -> bool,
) -> Option<(HandoffTarget, NonNull<Context<'static>>, usize)> {
    let slot = &ctx.exec.runnext[ctx.id];
    let t = slot.take()?;
    // SAFETY: a task taken out of runnext is SCHEDULED and owned by the taker.
    let tag = unsafe { *t.green_tag.get() };
    let target = unsafe { *t.green.get() }.filter(|g| unsafe { g.is_parked() } && accept(tag));
    let Some(target) = target else {
        // Only this worker puts tasks in its slot, so it is still empty.
        slot.put(t);
        return None;
    };
    if !t.state.claim_scheduled() {
        slot.put(t);
        return None;
    }
    restore_stack(&ctx.exec, &t);
    // SAFETY: the task is now RUNNING and owned by this worker.
    let cx = unsafe {
        let waker = &mut *t.handoff_waker.get();
        let w: &'static Waker = &*(waker.insert(futures_task::waker(t.clone())) as *const Waker);
        NonNull::from((*t.handoff_cx.get()).insert(Context::from_waker(w)))
    };
    ctx.current.set(Arc::as_ptr(&t));
    write_worker(t.worker_slot.load(Ordering::Relaxed), ctx.id);
    t.chain_worker.store(ctx.id, Ordering::Relaxed);
    ctx.chain.borrow_mut().push(t);
    ctx.exec.chained[ctx.id].store(true, Ordering::Relaxed);
    Some((target, cx, tag))
}

/// A task in the chain (or its owner) notified on this worker while its fiber
/// was parked, in notification order.
fn claim_notified(
    ctx: &WorkerCtx,
    accept: &impl Fn(usize) -> bool,
) -> Option<(HandoffTarget, NonNull<Context<'static>>, usize)> {
    let current = ctx.current.get();
    let owner = ctx.owner.get();
    let mut ready = ctx.chain_ready.borrow_mut();
    while let Some(t) = ready.pop_front() {
        if t == current {
            continue;
        }
        // SAFETY: owner and chain members are alive and owned by this worker
        // until release, which also clears `chain_ready`.
        let task = unsafe { &*t };
        let Some(target) = (unsafe { *task.green.get() }) else { continue };
        let tag = unsafe { *task.green_tag.get() };
        if !accept(tag) || !task.state.claim_notified() {
            continue;
        }
        ctx.current.set(t);
        write_worker(task.worker_slot.load(Ordering::Relaxed), ctx.id);
        let cx = if t == owner {
            ctx.owner_cx.get().expect("owner context set while polling")
        } else {
            // SAFETY: set when the task joined the chain; valid until release.
            unsafe { (*task.handoff_cx.get()).as_mut().map(NonNull::from).expect("chain member has a context") }
        };
        return Some((target, cx, tag));
    }
    None
}

/// Called on a green thread's fiber as it parks: remembers where its stack is,
/// for the compactor. No-op off greent workers.
pub fn note_stack(addr: usize) {
    if let Some(ctx) = current_ctx() {
        let t = ctx.current.get();
        if !t.is_null() {
            // SAFETY: the current task is owned by this worker and alive.
            let task = unsafe { &*t };
            task.stack_hint.store(addr, Ordering::Relaxed);
            if let Some(tasks) = &ctx.exec.tasks
                && !task.listed.swap(true, Ordering::Relaxed)
            {
                // SAFETY: `current` comes from `Arc::as_ptr` of a live task;
                // the count taken here is the `Arc` dropped below.
                let arc = unsafe {
                    Arc::increment_strong_count(t);
                    Arc::from_raw(t)
                };
                tasks.lock().unwrap().push(Arc::downgrade(&arc));
            }
        }
    }
}

/// Called by a green thread's task as the thread starts: its guest stack is
/// [lo, top), and `sp` is where its `__stack_pointer` is stored (it must stay
/// valid for the task's life). When the thread has waited long enough to be
/// compacted, the pages of [lo, stack pointer) go back to the OS through
/// `release`, which must work on the memory that stack is in. `sp` null
/// clears it. No-op off greent workers.
pub fn set_guest_stack(lo: u32, top: u32, sp: *const i32, release: &'static GuestRelease) {
    if let Some(ctx) = current_ctx() {
        // The running task: a fiber switched to by handoff is not the owner.
        let t = ctx.current.get();
        if !t.is_null() {
            // SAFETY: the task being polled is owned by this worker and alive.
            unsafe {
                (*t).guest_stack.store((u64::from(lo) << 32) | u64::from(top), Ordering::Relaxed);
                (*t).guest_sp.store(sp as usize, Ordering::Relaxed);
                (*t).guest_release.store(std::ptr::from_ref(release).cast_mut(), Ordering::Relaxed);
            }
        }
    }
}

/// From inside a task: before each time a worker runs it, write that worker's
/// index to `slot` (the guest's `greent:worker` global), and now. Null stops.
/// The slot must stay valid while the task runs.
pub fn set_worker_slot(slot: *mut i32) {
    if let Some(ctx) = current_ctx() {
        let t = ctx.current.get();
        if !t.is_null() {
            // SAFETY: the task running right now is owned by this worker.
            unsafe { (*t).worker_slot.store(slot, Ordering::Relaxed) };
            write_worker(slot, ctx.id);
        }
    }
}

/// Writes `worker` to a task's `greent:worker` slot, if it has one.
fn write_worker(slot: *mut i32, worker: usize) {
    if !slot.is_null() {
        // SAFETY: `set_worker_slot`'s caller keeps it valid while the task
        // runs; its wasm is not running while the worker that is about to run
        // it writes.
        unsafe { slot.write(worker as i32) };
    }
}

/// Copies a compacted task's stack back; the caller has just made the task
/// RUNNING and is about to resume its fiber.
fn restore_stack(exec: &Shared, task: &Task) {
    // SAFETY: the task's future, and so its fiber stack, is alive, and the
    // fiber is suspended.
    if task.saved.take_settled(|saved| unsafe { saved.restore() }) {
        exec.restores.fetch_add(1, Ordering::Relaxed);
    }
}

/// One compactor pass: compacts the stacks of tasks that stayed IDLE since
/// `COMPACT_AFTER_PASSES` passes ago.
fn compact_idle(exec: &Arc<Shared>) {
    let pass = exec.pass.fetch_add(1, Ordering::Relaxed).wrapping_add(1);
    let Some(tasks) = &exec.tasks else { return };
    let mut candidates = Vec::new();
    tasks.lock().unwrap().retain(|w| {
        let Some(t) = w.upgrade() else { return false };
        if t.state.is_idle()
            && t.stack_hint.load(Ordering::Relaxed) != 0
            && pass.wrapping_sub(t.idle_pass.load(Ordering::Relaxed)) >= COMPACT_AFTER_PASSES
        {
            candidates.push(t);
        }
        true
    });
    for t in candidates {
        if !t.state.begin_compact() {
            continue;
        }
        // A collection reads and updates the frames on the stack: `save`
        // leaves the stack alone while one runs.
        let saved = t.saved.save(&exec.gc_pauses, || {
            // Cleared so the task is not picked again until it parks anew.
            let hint = t.stack_hint.swap(0, Ordering::Relaxed);
            // SAFETY: COMPACTING keeps every worker away from the task, so its
            // fiber stays suspended, and the hint was recorded by that fiber.
            unsafe { crate::stack_cache::compact(hint) }
        });
        if saved {
            exec.compactions.fetch_add(1, Ordering::Relaxed);
        }
        let sp = t.guest_sp.load(Ordering::Relaxed);
        let release = t.guest_release.load(Ordering::Relaxed);
        if sp != 0 && !release.is_null() {
            // SAFETY: `set_guest_stack` stored a `&'static GuestRelease`.
            let release = unsafe { &*release };
            let range = t.guest_stack.load(Ordering::Relaxed);
            let (lo, top) = ((range >> 32) as u32, range as u32);
            // SAFETY: `sp` points at the guest `__stack_pointer` of the task's
            // instance, which outlives the task. The thread cannot run while
            // COMPACTING, and taking COMPACTING acquired its last write.
            let sp = unsafe { (sp as *const i32).read_volatile() } as u32;
            // Nothing grows into [lo, sp) until the thread runs again.
            if lo < sp && sp <= top {
                let bytes = release(lo, sp);
                exec.guest_bytes_released.fetch_add(bytes as u64, Ordering::Relaxed);
            }
        }
        if !t.state.end_compact() {
            exec.schedule_woken(t);
        }
    }
}

/// After the owner's poll: give up the chain members. A parked, un-notified
/// member goes idle; a notified one, or one whose fiber finished while handed
/// to (its next poll returns the result), is queued.
fn release_chain(ctx: &WorkerCtx) {
    ctx.chain_ready.borrow_mut().clear();
    let mut chain = ctx.chain.borrow_mut();
    if chain.is_empty() {
        return;
    }
    ctx.exec.chained[ctx.id].store(false, Ordering::Relaxed);
    for t in chain.drain(..) {
        t.chain_worker.store(NO_WORKER, Ordering::Relaxed);
        // SAFETY: still owned by this worker; the Context borrows the waker, drop it first.
        let parked = unsafe {
            *t.handoff_cx.get() = None;
            *t.handoff_waker.get() = None;
            (*t.green.get()).is_some_and(|g| g.is_parked())
        };
        t.idle_pass.store(ctx.exec.pass.load(Ordering::Relaxed), Ordering::Relaxed);
        if parked {
            if t.state.park() {
                continue;
            }
        } else {
            t.state.reschedule();
        }
        if ctx.requeue_global.get() == Arc::as_ptr(&t) {
            ctx.exec.preempted.push(t);
        } else {
            ctx.local.push(t);
        }
    }
    drop(chain);
    if !ctx.local.is_empty()
        || !ctx.exec.injector.is_empty()
        || !ctx.exec.preempted.is_empty()
        || !ctx.exec.preempted_short.is_empty()
    {
        ctx.exec.wake_one();
    }
}

pub struct Executor {
    shared: Arc<Shared>,
    /// Whether the threads run; set once `waiting` was started.
    started: AtomicBool,
    waiting: Mutex<Option<Waiting>>,
}

/// What an executor needs to start its threads.
struct Waiting {
    locals: Vec<Worker<Arc<Task>>>,
    compact_every: Option<Duration>,
    on_start: Option<OnStart>,
}

/// Called with the executor when its threads start.
pub type OnStart = Box<dyn FnOnce(Arc<Executor>) + Send>;

impl Executor {
    /// `compact_every`: how often the compactor looks for parked tasks to
    /// compact; `None` turns compaction off.
    /// How many OS threads run tasks.
    pub fn workers(&self) -> usize {
        self.shared.stealers.len()
    }

    /// Ends the worker threads once they find no task (queued tasks run
    /// first), and the compactor. Tasks parked for good stay where they are.
    pub fn shutdown(&self) {
        self.shared.idle.close();
    }

    /// Worker threads still running.
    pub fn live_workers(&self) -> usize {
        self.shared.live_workers.load(Ordering::SeqCst)
    }

    pub fn new(workers: usize, compact_every: Option<Duration>) -> Arc<Self> {
        let ex = Self::on_demand(workers, compact_every, None);
        ex.start();
        ex
    }

    /// An executor whose threads start with the first `spawn`: a program that
    /// makes no threads does not pay for them. `on_start` runs right after.
    pub fn on_demand(workers: usize, compact_every: Option<Duration>, on_start: Option<OnStart>) -> Arc<Self> {
        let locals: Vec<Worker<Arc<Task>>> = (0..workers).map(|_| Worker::new_fifo()).collect();
        let shared = Arc::new(Shared {
            injector: Injector::new(),
            preempted: Preempted::default(),
            preempted_short: Preempted::default(),
            stealers: locals.iter().map(Worker::stealer).collect(),
            runnext: (0..workers).map(|_| RunNext::default()).collect(),
            stats: (0..workers).map(|_| WorkerStats::default()).collect(),
            threads: (0..workers).map(|_| AtomicUsize::new(0)).collect(),
            blocked_on: Mutex::new(Vec::new()),
            polling: (0..workers).map(|_| AtomicBool::new(false)).collect(),
            chained: (0..workers).map(|_| AtomicBool::new(false)).collect(),
            idle: Idle::new(workers),
            tasks: compact_every.map(|_| Mutex::new(Vec::new())),
            pass: AtomicU32::new(0),
            compactions: AtomicU64::new(0),
            restores: AtomicU64::new(0),
            guest_bytes_released: AtomicU64::new(0),
            gc_pauses: AtomicUsize::new(0),
            live_workers: AtomicUsize::new(0),
            in_place: AtomicUsize::new(0),
            refuse: AtomicU32::new(0),
            lazy_wake: AtomicBool::new(false),
            lazy_alone: AtomicBool::new(false),
            deferred: AtomicBool::new(false),
            batch_since: (0..workers).map(|_| AtomicU64::new(0)).collect(),
            prompt_after: AtomicU64::new(u64::MAX),
            early: AtomicBool::new(false),
            epoch: Instant::now(),
            io: std::sync::OnceLock::new(),
            #[cfg(target_os = "linux")]
            alarm: std::sync::OnceLock::new(),
        });
        let waiting = Mutex::new(Some(Waiting { locals, compact_every, on_start }));
        Arc::new(Self { shared, started: AtomicBool::new(false), waiting })
    }

    #[cold]
    fn start(&self) {
        // A second spawner waits here until the threads exist.
        let mut waiting = self.waiting.lock().unwrap();
        let Some(Waiting { locals, compact_every, on_start }) = waiting.take() else { return };
        let shared = &self.shared;
        if let Some(every) = compact_every {
            let exec = shared.clone();
            std::thread::Builder::new()
                .name("greent-compactor".into())
                .spawn(move || {
                    while !exec.idle.is_closed() {
                        std::thread::sleep(every);
                        compact_idle(&exec);
                    }
                })
                .expect("spawn compactor");
        }
        for (id, local) in locals.into_iter().enumerate() {
            let exec = shared.clone();
            std::thread::Builder::new()
                .name(format!("greent-worker-{id}"))
                .spawn(move || worker_loop(id, exec, local))
                .expect("spawn worker");
        }
        if let Some(f) = on_start {
            f(Arc::new(Self { shared: shared.clone(), started: AtomicBool::new(true), waiting: Mutex::new(None) }));
        }
        self.started.store(true, Ordering::Release);
    }

    /// Signals every worker polling a task: green threads running wasm there
    /// give up their worker (`preempt`, docs/10). A worker in host code or
    /// between tasks ignores the signal. Nothing is sent to a worker while no
    /// task waits for it: a yield would only resume the same thread, and costs
    /// two signals.
    #[cfg(unix)]
    /// Lets a task that goes to an empty runnext skip waking a sleeping
    /// worker: the running thread usually blocks soon and this worker runs it.
    /// The caller must call `tick` periodically, which wakes one if the task
    /// still waits (a thread that runs on without blocking or preemption).
    pub fn defer_wakes(&self) {
        self.shared.lazy_wake.store(true, Ordering::Relaxed);
    }

    /// `defer_wakes`, but only once no other worker was awake for a while (one
    /// connection to a server, say), and then for tasks that run longer.
    pub fn defer_wakes_when_alone(&self) {
        self.shared.lazy_alone.store(true, Ordering::Relaxed);
        self.defer_wakes();
    }

    /// Lets a task woken by a thread outside the workers (I/O) stop one that
    /// used up a time slice before and has now run for `after`, if no worker
    /// is free and few tasks wait, instead of waiting for `preempt_running`.
    pub fn preempt_for_wakes(&self, after: Duration) {
        self.shared.prompt_after.store(after.as_nanos() as u64, Ordering::Relaxed);
    }

    /// Lets thieves take tasks from another worker's local queue without the
    /// `LOCAL_QUEUE_GRACE`, and the one it runs next after a shorter wait: for
    /// tasks that do not wait for each other, such as requests, waiting only
    /// delays them and costs CPU time.
    pub fn steal_early(&self) {
        self.shared.early.store(true, Ordering::Relaxed);
    }

    /// Has idle workers wait for I/O through `block_on`, so the task it wakes
    /// runs without waking another thread, and busy ones look for I/O with
    /// `poll` now and then. The caller must call `io_tick` periodically.
    pub fn drive_io(&self, block_on: BlockOn, poll: PollIo) {
        let set = self.shared.io.set(Io {
            block_on,
            poll,
            long: AtomicUsize::new(0),
            ticked: self.shared.stats.iter().map(|_| AtomicU64::new(0)).collect(),
            held: AtomicBool::new(false),
            worker: AtomicUsize::new(0),
            waker: Mutex::new(None),
            want: AtomicBool::new(true),
            give_up: AtomicBool::new(false),
            thread: std::sync::OnceLock::new(),
            releases: AtomicU64::new(0),
            seen: AtomicU64::new(0),
            late: AtomicUsize::new(0),
        });
        assert!(set.is_ok(), "drive_io called once");
        let exec = self.shared.clone();
        let _ = self.shared.idle.on_wake.set(Box::new(move |id| {
            let io = exec.io.get().expect("set above");
            std::sync::atomic::fence(Ordering::SeqCst);
            if io.worker.load(Ordering::SeqCst) == id + 1 {
                io.wake();
            }
        }));
        let exec = self.shared.clone();
        let thread = std::thread::Builder::new().name("greent-io".into()).spawn(move || {
            IO_THREAD.with(|t| t.set(true));
            let io = exec.io.get().expect("set above");
            loop {
                while !io.want.swap(false, Ordering::Acquire) {
                    std::thread::park();
                }
                if !io.held.swap(true, Ordering::SeqCst) {
                    io.drive(|| io.give_up.swap(false, Ordering::Acquire));
                    io.release();
                    // A worker that went to sleep before the release did not
                    // take over: either it sees the release, or this sees it.
                    std::sync::atomic::fence(Ordering::SeqCst);
                    if exec.idle.busy() == 0 && !io.held.load(Ordering::SeqCst) {
                        io.want.store(true, Ordering::Release);
                    }
                }
            }
        });
        let thread = thread.expect("spawn the I/O thread").thread().clone();
        let _ = self.shared.io.get().expect("set above").thread.set(thread);
    }

    /// For the ticker of an executor with `drive_io`, in place of sleeping for
    /// `period`: waits longer while at most one worker is awake and runs only
    /// tasks shorter than that. `quiet` is the ticker's, 0 at first.
    pub fn next_tick(&self, period: Duration, quiet: &mut u32) {
        #[cfg(target_os = "linux")]
        if self.wait_for_alarm(period, quiet) {
            return;
        }
        let _ = quiet;
        std::thread::sleep(period);
    }

    #[cfg(target_os = "linux")]
    fn wait_for_alarm(&self, period: Duration, quiet: &mut u32) -> bool {
        let s = &*self.shared;
        let Some(io) = s.io.get() else { return false };
        let calm = s.idle.busy() <= 1
            && io.long.load(Ordering::Relaxed) == 0
            && s.injector.is_empty()
            && s.preempted.is_empty()
            && s.preempted_short.is_empty();
        *quiet = if calm { quiet.saturating_add(1) } else { 0 };
        if *quiet < QUIET_TICKS {
            return false;
        }
        if s.alarm.get().is_none() {
            let Some(alarm) = Alarm::new() else { return false };
            let _ = s.alarm.set(alarm);
        }
        let alarm = s.alarm.get().expect("set above");
        let period = period.as_nanos() as u64;
        alarm.period.store(period, Ordering::Relaxed);
        // Also with every worker asleep: longer waits then let x86 CPUs sleep
        // more deeply, and the next request took up to 0.07 ms longer.
        alarm.set(period);
        alarm.on.store(true, Ordering::Relaxed);
        let rang = alarm.wait();
        alarm.on.store(false, Ordering::Relaxed);
        rang
    }

    /// For a ticker: has the I/O thread wait if nobody has since the last tick.
    pub fn io_tick(&self) {
        let Some(io) = self.shared.io.get() else { return };
        io.see_long(&self.shared);
        let n = io.releases.load(Ordering::Relaxed);
        if io.seen.swap(n, Ordering::Relaxed) == n && !io.held.load(Ordering::Relaxed) {
            io.call_thread();
        }
    }

    /// For a ticker: wakes a sleeper if a wake was deferred since the last
    /// tick and work is still visible.
    pub fn tick(&self) {
        let s = &*self.shared;
        if s.deferred.load(Ordering::Relaxed) && s.deferred.swap(false, Ordering::Relaxed) && s.has_visible_work() {
            s.wake_one();
        }
    }

    pub fn preempt_running(&self) {
        let s = &*self.shared;
        let queued = s.has_visible_work();
        for id in 0..s.threads.len() {
            let thread = s.threads[id].load(Ordering::Relaxed);
            if thread != 0
                && s.polling[id].load(Ordering::Relaxed)
                && (queued || s.chained[id].load(Ordering::Relaxed))
            {
                crate::preempt::signal(thread as libc::pthread_t);
            }
        }
    }

    /// `preempt_running`, for a ticker that calls only this: stops a task only
    /// once `ticks` of its ticks passed since the first that found it running.
    /// Tasks shorter than that finish in one go. Also lets preempted tasks that
    /// have waited for `MAX_WAIT_TICKS` take turns with the other work.
    #[cfg(unix)]
    pub fn preempt_long_running(&self, slices: &mut Slices, ticks: u32) {
        let s = &*self.shared;
        slices.0.resize(s.threads.len(), (0, 0));
        s.preempted_short.tick(&mut slices.1[0]);
        s.preempted.tick(&mut slices.1[1]);
        let queued = s.has_visible_work();
        for id in 0..s.threads.len() {
            let ran = slices.ticks(id, s.stats[id].runs.load(Ordering::Relaxed));
            let thread = s.threads[id].load(Ordering::Relaxed);
            if ran >= ticks
                && thread != 0
                && s.polling[id].load(Ordering::Relaxed)
                && (queued || s.chained[id].load(Ordering::Relaxed))
            {
                crate::preempt::signal(thread as libc::pthread_t);
            }
        }
    }

    /// Calls `f` with every thread that may be running wasm: those in
    /// `block_on` and the workers polling a task.
    #[cfg(unix)]
    pub fn each_running(&self, mut f: impl FnMut(libc::pthread_t)) {
        let s = &*self.shared;
        // None of them returns, and ends, before the lock is free.
        for thread in &*s.blocked_on.lock().unwrap() {
            f(*thread as libc::pthread_t);
        }
        for (thread, polling) in s.threads.iter().zip(&s.polling) {
            let thread = thread.load(Ordering::Relaxed);
            if thread != 0 && polling.load(Ordering::Relaxed) {
                f(thread as libc::pthread_t);
            }
        }
    }

    /// Signals every worker polling a task, whether or not other tasks wait:
    /// used while a stopped run still has green threads running wasm.
    #[cfg(unix)]
    pub fn preempt_all(&self) {
        let s = &*self.shared;
        for id in 0..s.threads.len() {
            let thread = s.threads[id].load(Ordering::Relaxed);
            if thread != 0 && s.polling[id].load(Ordering::Relaxed) {
                crate::preempt::signal(thread as libc::pthread_t);
            }
        }
    }

    /// Before a collection of a shared GC heap, with every green thread that
    /// uses it stopped: copies back every compacted fiber stack, whose frames
    /// the collection reads and updates, and compacts none until
    /// `resume_compaction`.
    pub fn pause_compaction(&self) {
        let s = &*self.shared;
        s.gc_pauses.fetch_add(1, Ordering::SeqCst);
        let Some(tasks) = &s.tasks else { return };
        let tasks: Vec<_> = tasks.lock().unwrap().iter().filter_map(Weak::upgrade).collect();
        for t in tasks {
            // SAFETY: the task's future, and so its fiber stack, is alive, and
            // the collection keeps every fiber suspended.
            if t.saved.take(|saved| unsafe { saved.restore() }) {
                s.restores.fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    pub fn resume_compaction(&self) {
        self.shared.gc_pauses.fetch_sub(1, Ordering::SeqCst);
    }

    pub fn stats(&self) -> ExecStats {
        let mut t = ExecStats::default();
        for s in &self.shared.stats {
            t.runs += s.runs.load(Ordering::Relaxed);
            t.migrations += s.migrations.load(Ordering::Relaxed);
            t.steals += s.steals.load(Ordering::Relaxed);
            t.sleeps += s.sleeps.load(Ordering::Relaxed);
            t.wakes_sent += s.wakes_sent.load(Ordering::Relaxed);
            t.handoffs += s.handoffs.load(Ordering::Relaxed);
        }
        t.compactions = self.shared.compactions.load(Ordering::Relaxed);
        t.restores = self.shared.restores.load(Ordering::Relaxed);
        t.guest_bytes_released = self.shared.guest_bytes_released.load(Ordering::Relaxed);
        t
    }

    pub fn spawn(&self, fut: impl Future<Output = ()> + Send + 'static) {
        if !self.started.load(Ordering::Acquire) {
            self.start();
        }
        let fut = boxed(&self.shared, fut);
        let spare = current_ctx()
            .filter(|ctx| Arc::ptr_eq(&ctx.exec, &self.shared))
            .and_then(|ctx| ctx.spare_tasks.borrow_mut().pop());
        let fresh = |fut| Task {
            state: TaskState::scheduled(),
            last_worker: AtomicUsize::new(usize::MAX),
            future: UnsafeCell::new(Some(fut)),
            exec: self.shared.clone(),
            green: UnsafeCell::new(None),
            green_tag: UnsafeCell::new(0),
            handoff_waker: UnsafeCell::new(None),
            handoff_cx: UnsafeCell::new(None),
            chain_worker: AtomicUsize::new(NO_WORKER),
            stack_hint: AtomicUsize::new(0),
            idle_pass: AtomicU32::new(0),
            preemptions: AtomicU32::new(0),
            listed: AtomicBool::new(false),
            guest_stack: AtomicU64::new(0),
            guest_sp: AtomicUsize::new(0),
            worker_slot: AtomicPtr::new(std::ptr::null_mut()),
            guest_release: AtomicPtr::new(std::ptr::null_mut()),
            saved: SavedStack::new(),
        };
        let task = match spare {
            Some(mut t) => {
                *Arc::get_mut(&mut t).expect("a spare task has no other holder") = fresh(fut);
                t
            }
            None => Arc::new(fresh(fut)),
        };
        self.shared.schedule_woken(task);
    }

    /// Runs `fut` on the calling (non-worker) thread until it completes.
    pub fn block_on<T>(&self, fut: impl Future<Output = T>) -> T {
        struct ThreadWaker(Thread, AtomicBool);
        impl Wake for ThreadWaker {
            fn wake(self: Arc<Self>) {
                self.1.store(true, Ordering::Release);
                self.0.unpark();
            }
        }
        let tw = Arc::new(ThreadWaker(std::thread::current(), AtomicBool::new(false)));
        let waker = Waker::from(tw.clone());
        let mut cx = Context::from_waker(&waker);
        let mut fut = std::pin::pin!(fut);
        #[cfg(unix)]
        // SAFETY: names the calling thread.
        let me = unsafe { libc::pthread_self() } as usize;
        #[cfg(unix)]
        self.shared.blocked_on.lock().unwrap().push(me);
        loop {
            if let Poll::Ready(v) = fut.as_mut().poll(&mut cx) {
                #[cfg(unix)]
                {
                    let mut threads = self.shared.blocked_on.lock().unwrap();
                    let i = threads.iter().position(|t| *t == me).expect("pushed above");
                    threads.swap_remove(i);
                }
                return v;
            }
            while !tw.1.swap(false, Ordering::Acquire) {
                std::thread::park();
            }
        }
    }
}

fn run_task(ctx: &WorkerCtx, task: Arc<Task>) {
    task.state.run();
    ctx.deferred_wake.set(false);
    let st = &ctx.exec.stats[ctx.id];
    inc(&st.runs);
    // Only the worker running the task writes `last_worker`, so no read-modify-write is needed.
    let last = task.last_worker.load(Ordering::Relaxed);
    if last != ctx.id {
        task.last_worker.store(ctx.id, Ordering::Relaxed);
        if last != usize::MAX {
            inc(&st.migrations);
        }
    }
    // Borrowed waker: no refcount traffic unless a future clones it to keep it.
    restore_stack(&ctx.exec, &task);
    let waker = waker_ref(&task);
    let mut cx = Context::from_waker(&waker);
    // SAFETY: this worker owns the RUNNING state, so nobody else touches the future.
    let slot = unsafe { &mut *task.future.get() };
    let fut = slot.as_mut().expect("a scheduled task still has its future");
    let me = Arc::as_ptr(&task);
    ctx.requeue_global.set(std::ptr::null());
    ctx.owner.set(me);
    ctx.owner_cx.set(Some(NonNull::from(&mut cx).cast()));
    ctx.current.set(me);
    write_worker(task.worker_slot.load(Ordering::Relaxed), ctx.id);
    ctx.handoffs.set(0);
    task.chain_worker.store(ctx.id, Ordering::Relaxed);
    ctx.exec.polling[ctx.id].store(true, Ordering::Relaxed);
    let ready = fut.as_mut().poll(&mut cx).is_ready();
    ctx.exec.polling[ctx.id].store(false, Ordering::Relaxed);
    // Mostly 0 already: the workers' entries share cache lines.
    if ctx.exec.batch_since[ctx.id].load(Ordering::Relaxed) != 0 {
        ctx.exec.batch_since[ctx.id].store(0, Ordering::Relaxed);
    }
    task.chain_worker.store(NO_WORKER, Ordering::Relaxed);
    if ctx.requeue_global.get() != me && task.preemptions.load(Ordering::Relaxed) != 0 {
        task.preemptions.store(0, Ordering::Relaxed);
    }
    ctx.owner.set(std::ptr::null());
    ctx.owner_cx.set(None);
    ctx.current.set(std::ptr::null());
    release_chain(ctx);
    if ctx.deferred_wake.get()
        && let Some(at) = ctx.deferred_at.take()
    {
        let eager = if ctx.exec.lazy_alone.load(Ordering::Relaxed) {
            let n = if at.elapsed() > ALONE_LIMIT { ctx.waited.get() + 1 } else { 0 };
            ctx.waited.set(n % ALONE_WAITED);
            n == ALONE_WAITED
        } else {
            at.elapsed() > DEFER_LIMIT
        };
        if eager {
            ctx.eager_wakes.set(EAGER_WAKES);
        }
    }
    if ready {
        let fut = slot.take().expect("a finished task had its future");
        recycle_future(ctx, fut);
        task.state.finish();
        let mut task = task;
        // Nobody else holds it (no waker, no list): it can be the next spawn.
        if Arc::get_mut(&mut task).is_some() && ctx.spare_tasks.borrow().len() < SPARES {
            ctx.spare_tasks.borrow_mut().push(task);
        }
        return;
    }
    task.idle_pass.store(ctx.exec.pass.load(Ordering::Relaxed), Ordering::Relaxed);
    if task.state.park() {
        return;
    }
    // Woken while running: a self-wake from a yield, or a notify that raced the park.
    if ctx.requeue_global.get() == me {
        let n = task.preemptions.load(Ordering::Relaxed) + 1;
        task.preemptions.store(n, Ordering::Relaxed);
        if n >= LONG_PREEMPTIONS
            && let Some(io) = ctx.exec.io.get()
        {
            io.long.store(LONG_TICKS, Ordering::Relaxed);
        }
        if n < LONG_PREEMPTIONS && ctx.exec.prompt_after.load(Ordering::Relaxed) != u64::MAX {
            ctx.exec.preempted_short.push(task);
        } else {
            ctx.exec.preempted.push(task);
        }
        ctx.exec.wake_one();
    } else {
        ctx.local.push(task);
    }
}

fn steal_into(ctx: &WorkerCtx, src: impl Fn(&Worker<Arc<Task>>) -> Steal<Arc<Task>>) -> Option<Arc<Task>> {
    loop {
        match src(&ctx.local) {
            Steal::Success(t) => return Some(t),
            Steal::Empty => return None,
            Steal::Retry => {}
        }
    }
}

fn find_task(ctx: &WorkerCtx, tick: u32, steal: bool) -> Option<Arc<Task>> {
    let exec = &ctx.exec;
    let runnext = &exec.runnext[ctx.id];
    if !ctx.took_due.replace(false)
        && let Some(t) = exec.preempted_short.take_due().or_else(|| exec.preempted.take_due())
    {
        ctx.took_due.set(true);
        return Some(note_preempted(ctx, t));
    }
    if !exec.preempted_short.is_empty() {
        let now = exec.epoch.elapsed().as_nanos() as u64;
        if now - ctx.short_at.get() >= SHORT_EVERY {
            ctx.short_at.set(now);
            if let Some(t) = take_preempted(ctx) {
                return Some(t);
            }
        }
    }
    if tick % FAIRNESS_INTERVAL == 0 {
        if let Some(t) = take_preempted(ctx) {
            return Some(t);
        }
        if let Some(t) = steal_into(ctx, |l| exec.injector.steal_batch_and_pop(l)) {
            return Some(t);
        }
        if let Some(t) = ctx.local.pop() {
            if let Some(next) = runnext.take() {
                ctx.local.push(next);
            }
            return Some(t);
        }
    }
    if let Some(t) = runnext.take() {
        return Some(t);
    }
    if let Some(t) = ctx.local.pop() {
        return Some(t);
    }
    if let Some(t) = steal_into(ctx, |l| exec.injector.steal_batch_and_pop(l)) {
        return Some(t);
    }
    // Before stealing: a steal can wait `LOCAL_QUEUE_GRACE` per victim, and a
    // preempted green thread is often the one another thread waits for.
    if let Some(t) = take_preempted(ctx) {
        return Some(t);
    }
    if !steal {
        return None;
    }
    let n = exec.stealers.len();
    let early = exec.early.load(Ordering::Relaxed);
    let next_grace = if early { RUNNEXT_GRACE_EARLY } else { RUNNEXT_GRACE };
    let t = (1..n)
        .find_map(|i| {
            let victim = &exec.stealers[(ctx.id + i) % n];
            if victim.is_empty() || (!early && spin_for(LOCAL_QUEUE_GRACE, || victim.is_empty())) {
                return None;
            }
            steal_into(ctx, |l| victim.steal_batch_and_pop(l))
        })
        .or_else(|| (1..n).find_map(|i| exec.runnext[(ctx.id + i) % n].steal(next_grace)));
    if t.is_some() {
        inc(&exec.stats[ctx.id].steals);
    }
    t
}

fn take_preempted(ctx: &WorkerCtx) -> Option<Arc<Task>> {
    let t = ctx.exec.preempted_short.take().or_else(|| ctx.exec.preempted.take())?;
    Some(note_preempted(ctx, t))
}

/// Notes that this worker continues a preempted task (`Shared::take_batch`).
fn note_preempted(ctx: &WorkerCtx, t: Arc<Task>) -> Arc<Task> {
    let exec = &ctx.exec;
    if exec.prompt_after.load(Ordering::Relaxed) != u64::MAX {
        exec.batch_since[ctx.id].store(exec.epoch.elapsed().as_nanos() as u64, Ordering::Relaxed);
    }
    t
}

fn worker_loop(id: usize, exec: Arc<Shared>, local: Worker<Arc<Task>>) {
    exec.idle.register(id);
    #[cfg(unix)]
    // SAFETY: plain query of the calling thread.
    exec.threads[id].store(unsafe { libc::pthread_self() } as usize, Ordering::Relaxed);
    let ctx = Rc::new(WorkerCtx {
        id,
        exec: exec.clone(),
        local,
        driving: Cell::new(false),
        got: Cell::new(false),
        requeue_global: Cell::new(std::ptr::null()),
        owner: Cell::new(std::ptr::null()),
        owner_cx: Cell::new(None),
        current: Cell::new(std::ptr::null()),
        chain: RefCell::new(Vec::with_capacity(HANDOFF_LIMIT as usize)),
        chain_ready: RefCell::new(std::collections::VecDeque::with_capacity(HANDOFF_LIMIT as usize)),
        handoffs: Cell::new(0),
        deferred_wake: Cell::new(false),
        alone: Cell::new(0),
        not_alone: Cell::new(0),
        waited: Cell::new(0),
        deferred_at: Cell::new(None),
        eager_wakes: Cell::new(0),
        short_at: Cell::new(0),
        took_due: Cell::new(false),
        spare_tasks: RefCell::new(Vec::new()),
        spare_futures: RefCell::new(SpareBlocks::default()),
    });
    CURRENT.with(|c| c.set(Rc::as_ptr(&ctx)));
    let mut tick: u32 = 0;
    let mut spinning = false;
    let mut events = Counters(&exec.stats[id], &ctx);
    exec.live_workers.fetch_add(1, Ordering::SeqCst);
    loop {
        tick = tick.wrapping_add(1);
        if tick % POLL_IO_EVERY == 0
            && let Some(io) = exec.io.get()
            && io.long.load(Ordering::Relaxed) == 0
            && !io.held.swap(true, Ordering::SeqCst)
        {
            (io.poll)();
            io.release();
        }
        let Some(t) = exec.idle.next_task_or_closed(
            id,
            &mut spinning,
            SPIN_ROUNDS,
            |first, steal| find_task(&ctx, if first { tick } else { 1 }, steal),
            || exec.has_visible_work(),
            &mut events,
        ) else {
            break;
        };
        #[cfg(target_os = "linux")]
        if let Some(alarm) = exec.alarm.get() {
            alarm.task_starts(&exec);
        }
        run_task(&ctx, t);
    }
    exec.live_workers.fetch_sub(1, Ordering::SeqCst);
}

/// Counts a worker's sleeps and the wakes it sends.
struct Counters<'a>(&'a WorkerStats, &'a WorkerCtx);

impl idle::Events for Counters<'_> {
    fn parking(&mut self) {
        inc(&self.0.sleeps);
    }
    fn woke_one(&mut self) {
        inc(&self.0.wakes_sent);
    }
    fn spin(&self, rounds: u32) -> u32 {
        // A worker that is alone keeps the longer spin: with one connection
        // the shorter one was slower on Neoverse N2.
        let exec = &self.1.exec;
        if exec.io.get().is_some() && exec.idle.busy() > 1 { SPIN_ROUNDS_IO } else { rounds }
    }
    fn wait(&mut self, woken: &crate::sync::AtomicBool) -> idle::Wait {
        let ctx = self.1;
        let Some(io) = ctx.exec.io.get() else { return idle::Wait::Park };
        if io.held.swap(true, Ordering::SeqCst) {
            return idle::Wait::Park;
        }
        ctx.got.set(false);
        ctx.driving.set(true);
        ctx.exec.idle.last.store(ctx.id + 1, Ordering::Relaxed);
        io.worker.store(ctx.id + 1, Ordering::SeqCst);
        // Pairs with the fence in `drive_io`'s `on_wake`.
        std::sync::atomic::fence(Ordering::SeqCst);
        let begin = Instant::now();
        io.drive(|| ctx.got.get() || woken.load(Ordering::Acquire));
        // With one connection there is nobody the I/O waited for.
        let late = ctx.got.get() && ctx.alone.get() < ALONE_WAKES && begin.elapsed() < LATE_IO;
        io.worker.store(0, Ordering::SeqCst);
        ctx.exec.idle.last.store(0, Ordering::Relaxed);
        ctx.driving.set(false);
        io.release();
        // Others run tasks too: more I/O is likely before this worker is back.
        let me = usize::from(woken.load(Ordering::Relaxed));
        let turns = if late { LATE_TURNS } else { io.late.load(Ordering::Relaxed) };
        if turns > 0 {
            io.late.store(turns - 1, Ordering::Relaxed);
        }
        if io.long.load(Ordering::Relaxed) > 0 && (turns > 0 || ctx.exec.idle.busy() > me) {
            io.call_thread();
        }
        if ctx.got.get() { idle::Wait::Found } else { idle::Wait::Woken }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn a_wake_stops_the_task_that_ran_longest_once() {
        let ex = Executor::on_demand(3, None, None);
        let s = &ex.shared;
        // No worker polls a preempted task.
        assert_eq!(s.take_batch(1000, 50), None);
        s.batch_since[1].store(900, Ordering::Relaxed);
        s.batch_since[2].store(800, Ordering::Relaxed);
        // The oldest one has not run for long enough.
        assert_eq!(s.take_batch(849, 50), None);
        assert_eq!(s.take_batch(960, 50), Some(2));
        assert_eq!(s.take_batch(960, 50), Some(1));
        assert_eq!(s.take_batch(960, 50), None);
    }

    #[test]
    fn slices_count_the_ticks_of_one_task() {
        let mut s = Slices(vec![(0, 0); 2], Default::default());
        // The first tick that finds a task running does not count.
        assert_eq!([s.ticks(0, 5), s.ticks(0, 5), s.ticks(0, 5)], [0, 1, 2]);
        // Workers are apart, and the next task begins anew.
        assert_eq!(s.ticks(1, 5), 0);
        assert_eq!([s.ticks(0, 6), s.ticks(0, 6)], [0, 1]);
    }

    #[test]
    fn preempted_tasks_are_due_after_the_longest_wait() {
        let (q, mut before) = (Preempted::default(), Default::default());
        q.push(1);
        for _ in 0..MAX_WAIT_TICKS {
            q.tick(&mut before);
            assert_eq!(q.take_due(), None);
        }
        q.push(2);
        q.tick(&mut before);
        assert_eq!([q.take_due(), q.take_due()], [Some(1), None]);
        // One taken before it was due does not make a later one due.
        assert_eq!(q.take(), Some(2));
        q.push(3);
        (0..MAX_WAIT_TICKS).for_each(|_| q.tick(&mut before));
        assert_eq!(q.take_due(), None);
        q.tick(&mut before);
        assert_eq!(q.take_due(), Some(3));
    }

    /// Polls by tasks that never let the only worker's queue run empty until
    /// `preempted` tasks, each preempted `times` times, have finished.
    /// `ticks`: with a tick every ms, as `preempt_long_running` has.
    fn polls_until_done(preempted: usize, times: u32, ticks: bool) -> u32 {
        let ex = Executor::new(1, None);
        ex.preempt_for_wakes(Duration::from_secs(1));
        let (left, polls) = (Arc::new(AtomicUsize::new(preempted)), Arc::new(AtomicU32::new(0)));
        let (tx, rx) = std::sync::mpsc::channel();
        for _ in 0..4 {
            let (left, polls, tx) = (left.clone(), polls.clone(), tx.clone());
            ex.spawn(std::future::poll_fn(move |cx| {
                if left.load(Ordering::Relaxed) == 0 {
                    let _ = tx.send(());
                    return Poll::Ready(());
                }
                polls.fetch_add(1, Ordering::Relaxed);
                std::thread::sleep(Duration::from_millis(1));
                cx.waker().wake_by_ref();
                Poll::Pending
            }));
        }
        for _ in 0..preempted {
            let (left, mut n) = (left.clone(), 0);
            ex.spawn(std::future::poll_fn(move |cx| {
                if n == times {
                    left.fetch_sub(1, Ordering::Relaxed);
                    return Poll::Ready(());
                }
                n += 1;
                yield_to_global();
                cx.waker().wake_by_ref();
                Poll::Pending
            }));
        }
        let mut before = <[std::collections::VecDeque<u64>; 2]>::default();
        let start = Instant::now();
        while rx.recv_timeout(Duration::from_millis(1)).is_err() {
            assert!(start.elapsed() < Duration::from_secs(60), "the tasks did not finish");
            if ticks {
                ex.shared.preempted_short.tick(&mut before[0]);
                ex.shared.preempted.tick(&mut before[1]);
            }
        }
        polls.load(Ordering::Relaxed)
    }

    #[test]
    fn tasks_preempted_once_do_not_wait_behind_a_steady_load() {
        // One every 3 ms, not one every 61 polls of about 1 ms.
        let n = polls_until_done(20, 1, false);
        assert!(n < 300, "{n} polls");
        // A long one still gives way to the others.
        let n = polls_until_done(1, 8, false);
        assert!(n > 200, "{n} polls");
    }

    #[test]
    fn preempted_tasks_take_turns_after_the_longest_wait() {
        // 320 waits of about 50 ms, 40 at a time, not one task every 61 polls.
        let n = polls_until_done(40, 8, true);
        assert!(n < 4000, "{n} polls");
    }

    /// Tasks that wait for I/O: one at a time (an idle worker takes over the
    /// wait) and more than there are workers.
    #[test]
    fn idle_workers_wait_for_io() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let io = runtime.handle().clone();
        let ex = Executor::new(3, None);
        ex.defer_wakes_when_alone();
        let runtime = Arc::new(runtime);
        let poll = runtime.clone();
        ex.drive_io(
            Box::new(move |fut| runtime.block_on(fut)),
            Box::new(move || poll.block_on(tokio::task::yield_now())),
        );
        let stop = Arc::new(AtomicBool::new(false));
        let ticker = std::thread::spawn({
            let (ex, stop) = (ex.clone(), stop.clone());
            move || {
                let mut quiet = 0;
                while !stop.load(Ordering::Relaxed) {
                    ex.next_tick(Duration::from_millis(1), &mut quiet);
                    ex.io_tick();
                    ex.tick();
                }
            }
        });
        for pairs in [1, 2, 8] {
            let (tx, rx) = std::sync::mpsc::channel();
            for _ in 0..pairs {
                let (mut a, mut b) = {
                    let _in_tokio = io.enter();
                    tokio::net::UnixStream::pair().unwrap()
                };
                ex.spawn(async move {
                    let mut x = [0];
                    while b.read_exact(&mut x).await.is_ok() {
                        b.write_all(&[x[0].wrapping_add(1)]).await.unwrap();
                    }
                });
                let tx = tx.clone();
                ex.spawn(async move {
                    let mut x = [0];
                    for _ in 0..2000 {
                        a.write_all(&x).await.unwrap();
                        a.read_exact(&mut x).await.unwrap();
                    }
                    tx.send(x[0]).unwrap();
                });
            }
            for _ in 0..pairs {
                let last = rx.recv_timeout(Duration::from_secs(60)).expect("a task was not woken");
                assert_eq!(last, (2000 % 256) as u8);
            }
        }
        // A task that blocks its worker, with the ticker waiting for longer
        // than a tick: another worker still runs the one it queued.
        for idle in [0, 50, 250] {
            std::thread::sleep(Duration::from_millis(idle));
            let (tx, rx) = std::sync::mpsc::channel();
            let (done, blocked) = std::sync::mpsc::channel::<()>();
            let ex2 = ex.clone();
            ex.spawn(async move {
                ex2.spawn(async move { tx.send(()).unwrap() });
                let _ = blocked.recv_timeout(Duration::from_secs(5));
            });
            rx.recv_timeout(Duration::from_secs(2)).expect("the ticker did not notice a long task");
            drop(done);
        }
        stop.store(true, Ordering::Relaxed);
        ticker.join().unwrap();
    }
}
