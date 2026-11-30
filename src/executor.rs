//! A work-stealing executor specialised for green threads, modelled on Go's scheduler.
//!
//! - A woken task goes to the waking worker's `runnext` slot (runs as soon as the
//!   current task parks), so a handoff between two green threads stays on one core.
//! - A preempted task goes to the global queue so busy workers even out.
//! - Every `FAIRNESS_INTERVAL` ticks a worker looks at the global queue first and
//!   runs its local queue before `runnext`, so a pair of threads handing off
//!   through `runnext` cannot starve the rest.
//! - Idle workers steal, spin briefly, then sleep. As in Go (`wakep`), a sleeper is
//!   woken only when no worker is already spinning, and a spinner that finds work
//!   hands the searching role to a newly woken worker.
//! - Fiber handoff (patched wasmtime): when a green thread blocks, its fiber can
//!   switch straight to another green thread's parked fiber (`pick_handoff`)
//!   instead of returning to this worker. Every task resumed that way joins the
//!   owner's "chain" and stays owned by this worker (RUNNING / NOTIFIED, never
//!   queued) until the owner's poll returns, because only then has the resumer
//!   frame on this worker's stack gone away.

use std::cell::{Cell, RefCell, UnsafeCell};
use std::future::Future;
use std::pin::Pin;
use std::ptr::NonNull;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, AtomicUsize, Ordering, fence};
use std::sync::{Arc, Mutex, OnceLock};
use std::task::{Context, Poll, Wake, Waker};

use futures_task::{ArcWake, waker_ref};
use std::thread::Thread;

use crossbeam_deque::{Injector, Steal, Stealer, Worker};
use wasmtime::HandoffTarget;

/// Same as tokio and Go (`schedtick % 61`).
const FAIRNESS_INTERVAL: u32 = 61;
/// Handoffs per owner poll before falling back to a normal suspension, so a
/// chain of threads passing work around cannot starve this worker's queue.
const HANDOFF_LIMIT: u32 = FAIRNESS_INTERVAL;
/// Rounds of re-checking every queue before a worker sleeps; avoids a sleep/wake
/// syscall pair when work shows up within a few microseconds.
const SPIN_ROUNDS: u32 = 64;

const IDLE: u8 = 0;
const SCHEDULED: u8 = 1;
const RUNNING: u8 = 2;
const NOTIFIED: u8 = 3;
const DONE: u8 = 4;

type BoxFuture = Pin<Box<dyn Future<Output = ()> + Send>>;

/// Cache-line aligned: `state` is CASed on every wake and handoff, and tasks
/// owned by different workers must not share a line. Unaligned, which tasks
/// ended up adjacent depended on allocation order, so unrelated code changes
/// swung 16-worker pingpong by up to 40%.
#[repr(align(128))]
struct Task {
    state: AtomicU8,
    /// Worker that last ran the task, for the migration counter.
    last_worker: AtomicUsize,
    /// Only the worker that moved `state` to RUNNING touches the future.
    future: UnsafeCell<Option<BoxFuture>>,
    exec: Arc<Shared>,
    /// The green thread's store while its fiber may be a handoff target. Written
    /// by the task's own poll (`set_green`), read by the worker that owns it.
    green: UnsafeCell<Option<HandoffTarget>>,
    /// Context to resume this task's fiber with by handoff. Set while the task is
    /// in a chain; its waker holds an `Arc<Task>` (a cycle), dropped on release.
    handoff_waker: UnsafeCell<Option<Waker>>,
    handoff_cx: UnsafeCell<Option<Context<'static>>>,
    /// Worker whose chain (or poll) holds this task, `NO_WORKER` otherwise; lets
    /// a wake on that worker queue it for a handoff without scanning the chain.
    chain_worker: AtomicUsize,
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
        let mut s = this.state.load(Ordering::Acquire);
        loop {
            let next = match s {
                IDLE => SCHEDULED,
                RUNNING => NOTIFIED,
                _ => return,
            };
            match this.state.compare_exchange_weak(s, next, Ordering::AcqRel, Ordering::Acquire) {
                Ok(_) if next == SCHEDULED => return this.exec.schedule_woken(this.clone()),
                Ok(_) => return note_chain_notified(this),
                Err(actual) => s = actual,
            }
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
}

#[derive(Default)]
struct Sleeper {
    /// Set by the worker itself before it can ever go idle.
    thread: OnceLock<Thread>,
    woken: AtomicBool,
}

struct Shared {
    injector: Injector<Arc<Task>>,
    stealers: Vec<Stealer<Arc<Task>>>,
    sleepers: Vec<Sleeper>,
    stats: Vec<WorkerStats>,
    /// Ids of sleeping workers; `idle_count` mirrors its length for a lock-free check.
    idle: Mutex<Vec<usize>>,
    idle_count: AtomicUsize,
    /// Workers currently searching for work (Go's `nmspinning`).
    spinning: AtomicUsize,
}

impl Shared {
    fn schedule_woken(self: &Arc<Self>, task: Arc<Task>) {
        let local = match current_ctx().filter(|ctx| Arc::ptr_eq(&ctx.exec, self)) {
            Some(ctx) => {
                if let Some(prev) = ctx.runnext.replace(Some(task)) {
                    ctx.local.push(prev);
                }
                Ok(!ctx.local.is_empty())
            }
            None => Err(task),
        };
        match local {
            // Only surplus work beyond the runnext slot is worth waking a sleeper for.
            Ok(surplus) => {
                if surplus {
                    self.wake_one();
                }
            }
            Err(task) => {
                self.injector.push(task);
                self.wake_one();
            }
        }
    }

    /// Wakes a sleeper as the new spinner, unless someone is already spinning.
    fn wake_one(&self) {
        // Pairs with the fence in `sleep`: either we see the sleeper, or it sees our push.
        fence(Ordering::SeqCst);
        if self.spinning.load(Ordering::Relaxed) != 0 || self.idle_count.load(Ordering::Relaxed) == 0 {
            return;
        }
        if self.spinning.compare_exchange(0, 1, Ordering::AcqRel, Ordering::Relaxed).is_err() {
            return;
        }
        let id = {
            let mut idle = self.idle.lock().unwrap();
            let Some(id) = idle.pop() else {
                self.spinning.fetch_sub(1, Ordering::AcqRel);
                return;
            };
            self.idle_count.store(idle.len(), Ordering::Relaxed);
            id
        };
        if let Some(ctx) = current_ctx() {
            inc(&ctx.exec.stats[ctx.id].wakes_sent);
        }
        let s = &self.sleepers[id];
        s.woken.store(true, Ordering::Release);
        s.thread.get().expect("idle worker registered its thread").unpark();
    }

    fn has_visible_work(&self) -> bool {
        !self.injector.is_empty() || self.stealers.iter().any(|s| !s.is_empty())
    }
}

fn inc(c: &AtomicU64) {
    c.store(c.load(Ordering::Relaxed) + 1, Ordering::Relaxed);
}

struct WorkerCtx {
    id: usize,
    exec: Arc<Shared>,
    local: Worker<Arc<Task>>,
    runnext: Cell<Option<Arc<Task>>>,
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
}

thread_local! {
    /// This worker's context; set once when the worker starts and never freed
    /// while the thread runs. A raw pointer: no RefCell/Rc work on hot paths.
    static CURRENT: Cell<*const WorkerCtx> = const { Cell::new(std::ptr::null()) };
}

/// The calling worker's context, if this is an mnwasm worker thread.
fn current_ctx() -> Option<&'static WorkerCtx> {
    // SAFETY: the context outlives its worker thread's loop, which never ends.
    CURRENT.with(|c| unsafe { c.get().as_ref() })
}

/// Called from inside a task's poll: when the task returns Pending after waking
/// itself, put it on the global queue instead of the local one. False when not
/// running on an mnwasm worker (the caller must requeue some other way).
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
/// clear its store as a handoff target. No-op off mnwasm workers.
pub fn set_green(target: Option<HandoffTarget>) {
    if let Some(ctx) = current_ctx() {
        let owner = ctx.owner.get();
        if !owner.is_null() {
            // SAFETY: the owner is being polled by this worker, which owns it.
            unsafe { *(*owner).green.get() = target };
        }
    }
}

/// Called from a blocking fiber: picks a green thread whose fiber is parked
/// and that this worker may run, claims it, and returns its store and the
/// Context to resume it with. `None` means: suspend normally.
pub fn pick_handoff() -> Option<(HandoffTarget, NonNull<Context<'static>>)> {
    let ctx = current_ctx()?;
    let owner = ctx.owner.get();
    if owner.is_null() || ctx.handoffs.get() >= HANDOFF_LIMIT {
        return None;
    }
    let picked = claim_runnext(ctx).or_else(|| claim_notified(ctx))?;
    ctx.handoffs.set(ctx.handoffs.get() + 1);
    inc(&ctx.exec.stats[ctx.id].handoffs);
    Some(picked)
}

/// The runnext task, if it is a green thread with a parked fiber.
fn claim_runnext(ctx: &WorkerCtx) -> Option<(HandoffTarget, NonNull<Context<'static>>)> {
    let t = ctx.runnext.take()?;
    // SAFETY: a task in this worker's runnext is SCHEDULED and owned by it.
    let target = unsafe { *t.green.get() }.filter(|g| unsafe { g.is_parked() });
    let Some(target) = target else {
        ctx.runnext.set(Some(t));
        return None;
    };
    if t.state.compare_exchange(SCHEDULED, RUNNING, Ordering::AcqRel, Ordering::Acquire).is_err() {
        ctx.runnext.set(Some(t));
        return None;
    }
    // SAFETY: the task is now RUNNING and owned by this worker.
    let cx = unsafe {
        let waker = &mut *t.handoff_waker.get();
        let w: &'static Waker = &*(waker.insert(futures_task::waker(t.clone())) as *const Waker);
        NonNull::from((*t.handoff_cx.get()).insert(Context::from_waker(w)))
    };
    ctx.current.set(Arc::as_ptr(&t));
    t.chain_worker.store(ctx.id, Ordering::Relaxed);
    ctx.chain.borrow_mut().push(t);
    Some((target, cx))
}

/// A task in the chain (or its owner) notified on this worker while its fiber
/// was parked, in notification order.
fn claim_notified(ctx: &WorkerCtx) -> Option<(HandoffTarget, NonNull<Context<'static>>)> {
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
        if task.state.compare_exchange(NOTIFIED, RUNNING, Ordering::AcqRel, Ordering::Acquire).is_err() {
            continue;
        }
        ctx.current.set(t);
        let cx = if t == owner {
            ctx.owner_cx.get().expect("owner context set while polling")
        } else {
            // SAFETY: set when the task joined the chain; valid until release.
            unsafe { (*task.handoff_cx.get()).as_mut().map(NonNull::from).expect("chain member has a context") }
        };
        return Some((target, cx));
    }
    None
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
    for t in chain.drain(..) {
        t.chain_worker.store(NO_WORKER, Ordering::Relaxed);
        // SAFETY: still owned by this worker; the Context borrows the waker, drop it first.
        let parked = unsafe {
            *t.handoff_cx.get() = None;
            *t.handoff_waker.get() = None;
            (*t.green.get()).is_some_and(|g| g.is_parked())
        };
        if parked && t.state.compare_exchange(RUNNING, IDLE, Ordering::AcqRel, Ordering::Acquire).is_ok() {
            continue;
        }
        t.state.store(SCHEDULED, Ordering::Release);
        if ctx.requeue_global.get() == Arc::as_ptr(&t) {
            ctx.exec.injector.push(t);
        } else {
            ctx.local.push(t);
        }
    }
    drop(chain);
    if !ctx.local.is_empty() || !ctx.exec.injector.is_empty() {
        ctx.exec.wake_one();
    }
}

pub struct Executor {
    shared: Arc<Shared>,
}

impl Executor {
    pub fn new(workers: usize) -> Arc<Self> {
        let locals: Vec<Worker<Arc<Task>>> = (0..workers).map(|_| Worker::new_fifo()).collect();
        let shared = Arc::new(Shared {
            injector: Injector::new(),
            stealers: locals.iter().map(Worker::stealer).collect(),
            sleepers: (0..workers).map(|_| Sleeper::default()).collect(),
            stats: (0..workers).map(|_| WorkerStats::default()).collect(),
            idle: Mutex::new(Vec::with_capacity(workers)),
            idle_count: AtomicUsize::new(0),
            spinning: AtomicUsize::new(0),
        });
        for (id, local) in locals.into_iter().enumerate() {
            let exec = shared.clone();
            std::thread::Builder::new()
                .name(format!("mnwasm-worker-{id}"))
                .spawn(move || worker_loop(id, exec, local))
                .expect("spawn worker");
        }
        Arc::new(Self { shared })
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
        t
    }

    pub fn spawn(&self, fut: impl Future<Output = ()> + Send + 'static) {
        let task = Arc::new(Task {
            state: AtomicU8::new(SCHEDULED),
            last_worker: AtomicUsize::new(usize::MAX),
            future: UnsafeCell::new(Some(Box::pin(fut))),
            exec: self.shared.clone(),
            green: UnsafeCell::new(None),
            handoff_waker: UnsafeCell::new(None),
            handoff_cx: UnsafeCell::new(None),
            chain_worker: AtomicUsize::new(NO_WORKER),
        });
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
        loop {
            if let Poll::Ready(v) = fut.as_mut().poll(&mut cx) {
                return v;
            }
            while !tw.1.swap(false, Ordering::Acquire) {
                std::thread::park();
            }
        }
    }
}

fn run_task(ctx: &WorkerCtx, task: Arc<Task>) {
    task.state.store(RUNNING, Ordering::Release);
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
    ctx.handoffs.set(0);
    task.chain_worker.store(ctx.id, Ordering::Relaxed);
    let ready = fut.as_mut().poll(&mut cx).is_ready();
    task.chain_worker.store(NO_WORKER, Ordering::Relaxed);
    ctx.owner.set(std::ptr::null());
    ctx.owner_cx.set(None);
    ctx.current.set(std::ptr::null());
    release_chain(ctx);
    if ready {
        *slot = None;
        task.state.store(DONE, Ordering::Release);
        return;
    }
    if task.state.compare_exchange(RUNNING, IDLE, Ordering::AcqRel, Ordering::Acquire).is_ok() {
        return;
    }
    // Woken while running: a self-wake from a yield, or a notify that raced the park.
    task.state.store(SCHEDULED, Ordering::Release);
    if ctx.requeue_global.get() == me {
        ctx.exec.injector.push(task);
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

fn find_task(ctx: &WorkerCtx, tick: u32) -> Option<Arc<Task>> {
    let exec = &ctx.exec;
    if tick % FAIRNESS_INTERVAL == 0 {
        if let Some(t) = steal_into(ctx, |l| exec.injector.steal_batch_and_pop(l)) {
            return Some(t);
        }
        if let Some(t) = ctx.local.pop() {
            if let Some(next) = ctx.runnext.take() {
                ctx.local.push(next);
            }
            return Some(t);
        }
    }
    if let Some(t) = ctx.runnext.take() {
        return Some(t);
    }
    if let Some(t) = ctx.local.pop() {
        return Some(t);
    }
    if let Some(t) = steal_into(ctx, |l| exec.injector.steal_batch_and_pop(l)) {
        return Some(t);
    }
    let n = exec.stealers.len();
    let t = (1..n).find_map(|i| steal_into(ctx, |l| exec.stealers[(ctx.id + i) % n].steal_batch_and_pop(l)));
    if t.is_some() {
        inc(&exec.stats[ctx.id].steals);
    }
    t
}

fn worker_loop(id: usize, exec: Arc<Shared>, local: Worker<Arc<Task>>) {
    exec.sleepers[id].thread.set(std::thread::current()).expect("worker thread registered once");
    let ctx = Rc::new(WorkerCtx {
        id,
        exec: exec.clone(),
        local,
        runnext: Cell::new(None),
        requeue_global: Cell::new(std::ptr::null()),
        owner: Cell::new(std::ptr::null()),
        owner_cx: Cell::new(None),
        current: Cell::new(std::ptr::null()),
        chain: RefCell::new(Vec::with_capacity(HANDOFF_LIMIT as usize)),
        chain_ready: RefCell::new(std::collections::VecDeque::with_capacity(HANDOFF_LIMIT as usize)),
        handoffs: Cell::new(0),
    });
    CURRENT.with(|c| c.set(Rc::as_ptr(&ctx)));
    let workers = exec.sleepers.len();
    let mut tick: u32 = 0;
    let mut spinning = false;
    loop {
        tick = tick.wrapping_add(1);
        if let Some(t) = find_task(&ctx, tick) {
            stop_spinning(&exec, &mut spinning);
            run_task(&ctx, t);
            continue;
        }
        // Go caps spinners at half the busy workers so idle cores don't burn CPU.
        if !spinning {
            let busy = workers - exec.idle_count.load(Ordering::Relaxed);
            if 2 * exec.spinning.load(Ordering::Relaxed) < busy {
                exec.spinning.fetch_add(1, Ordering::AcqRel);
                spinning = true;
            }
        }
        let spun = if spinning {
            (0..SPIN_ROUNDS).find_map(|_| {
                std::hint::spin_loop();
                find_task(&ctx, 1)
            })
        } else {
            None
        };
        if let Some(t) = spun {
            stop_spinning(&exec, &mut spinning);
            run_task(&ctx, t);
            continue;
        }
        if spinning {
            exec.spinning.fetch_sub(1, Ordering::AcqRel);
        }
        spinning = sleep(id, &exec);
    }
}

/// A spinner that found work stops searching; if it was the last one, wake a
/// sleeper to take over in case more work is queued (Go's `resetspinning`).
fn stop_spinning(exec: &Shared, spinning: &mut bool) {
    if !*spinning {
        return;
    }
    *spinning = false;
    if exec.spinning.fetch_sub(1, Ordering::AcqRel) == 1 && exec.has_visible_work() {
        exec.wake_one();
    }
}

/// Returns true when woken by `wake_one`, which counted this worker as spinning.
fn sleep(id: usize, exec: &Shared) -> bool {
    {
        let mut idle = exec.idle.lock().unwrap();
        idle.push(id);
        exec.idle_count.store(idle.len(), Ordering::Relaxed);
    }
    // Pairs with the fence in `wake_one`.
    fence(Ordering::SeqCst);
    if exec.has_visible_work() {
        let mut idle = exec.idle.lock().unwrap();
        if let Some(pos) = idle.iter().position(|&i| i == id) {
            idle.swap_remove(pos);
            exec.idle_count.store(idle.len(), Ordering::Relaxed);
            return false;
        }
        // A waker already popped us; fall through to consume its wake.
    }
    inc(&exec.stats[id].sleeps);
    let me = &exec.sleepers[id];
    while !me.woken.swap(false, Ordering::Acquire) {
        std::thread::park();
    }
    true
}
