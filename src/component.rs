//! Components (WASI 0.2 and 0.3): run on one thread with Wasmtime's own WASI
//! (`wasmtime-wasi`). Components cannot share memory, so wasi-threads, and
//! with it greent's M:N scheduling, do not apply to them.

use wasmtime::component::{Component, Linker, ResourceTable};
use wasmtime::{Config, Engine, Store};
use wasmtime_wasi::{FsPerms, I32Exit, WasiCtx, WasiCtxView, WasiView};

/// What the command line gives a component.
#[derive(Default)]
pub struct ComponentArgs {
    pub dirs: Vec<(String, String)>,
    pub env: Vec<(String, String)>,
    /// The program name first, as for a module.
    pub args: Vec<String>,
    /// Bytes each memory may grow to.
    pub max_memory_size: Option<usize>,
}

struct Host {
    ctx: WasiCtx,
    table: ResourceTable,
    limits: wasmtime::StoreLimits,
}

impl WasiView for Host {
    fn ctx(&mut self) -> WasiCtxView<'_> {
        WasiCtxView { ctx: &mut self.ctx, table: &mut self.table }
    }
}

/// Runs the component's `wasi:cli/run` and returns the exit code: the WASI 0.3
/// one if the component exports it, else the WASI 0.2 one.
pub fn run(bytes: &[u8], args: &ComponentArgs) -> wasmtime::Result<i32> {
    let mut config = Config::new();
    config.wasm_component_model(true).wasm_component_model_async(true);
    let engine = Engine::new(&config)?;
    let component = Component::new(&engine, bytes)?;
    let mut linker = Linker::new(&engine);
    // A 0.3 program built by Rust's wasm32-wasip2 target imports 0.2 too.
    wasmtime_wasi::p2::add_to_linker_async(&mut linker)?;
    wasmtime_wasi::p3::add_to_linker(&mut linker)?;
    let mut wasi = WasiCtx::builder();
    wasi.inherit_stdio().args(&args.args).envs(&args.env);
    for (host, guest) in &args.dirs {
        wasi.preopened_dir(host, guest, FsPerms::ReadWrite)?;
    }
    let mut limits = wasmtime::StoreLimitsBuilder::new();
    if let Some(bytes) = args.max_memory_size {
        limits = limits.memory_size(bytes);
    }
    let mut store = Store::new(&engine, Host { ctx: wasi.build(), table: ResourceTable::new(), limits: limits.build() });
    if args.max_memory_size.is_some() {
        store.limiter(|host| &mut host.limits);
    }
    // wasmtime-wasi's host functions run on tokio.
    let result = wasmtime_wasi::runtime::in_tokio(async {
        let instance = linker.instantiate_async(&mut store, &component).await?;
        if let Ok(command) = wasmtime_wasi::p3::bindings::Command::new(&mut store, &instance) {
            store.run_concurrent(async |store| command.wasi_cli_run().call_run(store).await).await?
        } else {
            wasmtime_wasi::p2::bindings::Command::new(&mut store, &instance)?
                .wasi_cli_run()
                .call_run(&mut store)
                .await
        }
    });
    match result {
        Ok(Ok(())) => Ok(0),
        Ok(Err(())) => Ok(1),
        Err(e) => match e.downcast_ref::<I32Exit>() {
            Some(exit) => Ok(exit.0),
            None => Err(e),
        },
    }
}
