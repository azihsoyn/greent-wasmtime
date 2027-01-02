//! M:N green-thread runtime for wasi-threads guests on Wasmtime + tokio.

pub mod cpu;
pub mod embed;
pub mod executor;
pub mod guest_stack;
pub mod idle;
#[cfg(feature = "night")]
pub mod night;
pub mod parker;
#[cfg(unix)]
pub mod preempt;
/// See `embed::Options::quick_start`.
#[cfg(all(unix, feature = "compiler"))]
mod hot;
pub mod rewrite;
pub mod runnext;
pub mod runtime;
pub mod saved_stack;
pub mod sched;
pub mod stack_cache;
pub mod stack_delta;
pub mod sync;
pub mod task_state;
pub mod timer;
#[cfg(feature = "tsc")]
pub mod typed_ts;
#[cfg(feature = "typescript")]
pub mod ts;
pub mod waiter;

/// The patched Wasmtime greent runs on; embedders use this one.
pub use wasmtime;
/// greent's WASI preview 1 (`WasiCtxBuilder` for [`embed::run`]).
pub use greent_wasi;
pub use embed::{
    Aside, ConfigHook, Embedder, End, ExecutorKind, GlobalIndex, Globals, Host, InstanceGlobals, OnTrap, Options, Outcome, Program, RunHandle, Stopped,
    Trapped, block_on, blocking, blocking_briefly, run,
};
