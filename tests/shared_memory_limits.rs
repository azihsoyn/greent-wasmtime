//! `memory.grow` on a shared memory asks the growing store's limiter, as for
//! a memory the store owns (patches/wasmtime-shared-memory-limits.patch):
//! greent shares every memory, so otherwise a store's memory limit would not
//! apply. Both with and without the pinned store context (which has its own
//! `memory.grow` path for shared memories), and with sync and async limiters.

use greent_wasmtime::wasmtime::{
    Config, Engine, Linker, Module, ResourceLimiterAsync, Result, Store, StoreLimits, StoreLimitsBuilder,
};

const PAGE: usize = 64 * 1024;
/// Two pages: the memory starts with one, so one more fits.
const LIMIT: usize = 2 * PAGE;
const GROW: &str = r#"(module
  (memory (export "memory") 1 16 shared)
  (func (export "grow") (param i32) (result i32) (memory.grow (local.get 0))))"#;

fn engine(pinned: bool) -> Engine {
    let mut config = Config::new();
    config.wasm_threads(true).shared_memory(true).pinned_store_context(pinned);
    Engine::new(&config).unwrap()
}

/// The results of growing by 1, 1 and 0 pages.
async fn grows<T: Send>(engine: &Engine, store: &mut Store<T>) -> Result<Vec<i32>> {
    let module = Module::new(engine, GROW)?;
    let instance = Linker::new(engine).instantiate_async(&mut *store, &module).await?;
    let grow = instance.get_typed_func::<i32, i32>(&mut *store, "grow")?;
    let mut results = Vec::new();
    for delta in [1, 1, 0] {
        results.push(grow.call_async(&mut *store, delta).await?);
    }
    Ok(results)
}

#[tokio::test]
async fn a_sync_limit_applies_to_shared_memories() {
    for pinned in [false, true] {
        let engine = engine(pinned);
        let mut store: Store<StoreLimits> = Store::new(&engine, StoreLimitsBuilder::new().memory_size(LIMIT).build());
        store.limiter(|limits| limits);
        assert_eq!(grows(&engine, &mut store).await.unwrap(), [1, -1, 2], "pinned: {pinned}");
    }
}

#[tokio::test]
async fn a_sync_limit_that_traps_on_failure_traps() {
    for pinned in [false, true] {
        let engine = engine(pinned);
        let limits = StoreLimitsBuilder::new().memory_size(LIMIT).trap_on_grow_failure(true).build();
        let mut store: Store<StoreLimits> = Store::new(&engine, limits);
        store.limiter(|limits| limits);
        let error = grows(&engine, &mut store).await.unwrap_err();
        let message = format!("{error:?}");
        assert!(message.contains(&format!("forcing trap when growing memory to {}", LIMIT + PAGE)), "pinned: {pinned}: {message}");
    }
}

struct AsyncLimit(usize);

#[async_trait::async_trait]
impl ResourceLimiterAsync for AsyncLimit {
    async fn memory_growing(&mut self, _current: usize, desired: usize, _maximum: Option<usize>) -> Result<bool> {
        tokio::task::yield_now().await;
        Ok(desired <= self.0)
    }

    async fn table_growing(&mut self, _current: usize, _desired: usize, _maximum: Option<usize>) -> Result<bool> {
        Ok(true)
    }
}

#[tokio::test]
async fn an_async_limit_applies_to_shared_memories() {
    for pinned in [false, true] {
        let engine = engine(pinned);
        let mut store = Store::new(&engine, AsyncLimit(LIMIT));
        store.limiter_async(|limit| limit);
        assert_eq!(grows(&engine, &mut store).await.unwrap(), [1, -1, 2], "pinned: {pinned}");
    }
}
