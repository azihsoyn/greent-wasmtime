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
    /// TCP and UDP sockets on the host's network.
    pub inherit_network: bool,
    pub allow_ip_name_lookup: bool,
    /// Resources the guest may hold at once (WASI's and the async ABI's).
    pub max_resources: Option<usize>,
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
    // shared-everything-threads' thread.spawn-ref / spawn-indirect run as
    // cooperative threads of the component's store (docs/17).
    config
        .wasm_component_model_threading(true)
        .wasm_shared_everything_threads(true)
        .wasm_threads(true)
        .wasm_function_references(true)
        .wasm_gc(true);
    let engine = Engine::new(&config)?;
    let component = Component::new(&engine, bytes)?;
    let mut linker = Linker::new(&engine);
    // A 0.3 program built by Rust's wasm32-wasip2 target imports 0.2 too.
    wasmtime_wasi::p2::add_to_linker_async(&mut linker)?;
    wasmtime_wasi::p3::add_to_linker(&mut linker)?;
    let mut wasi = WasiCtx::builder();
    wasi.inherit_stdio().args(&args.args).envs(&args.env);
    if args.inherit_network {
        // TCP and UDP are off by default; the Wasmtime CLI turns both on too.
        wasi.inherit_network().allow_tcp(true).allow_udp(true);
    }
    wasi.allow_ip_name_lookup(args.allow_ip_name_lookup);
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
    if let Some(max) = args.max_resources {
        store.data_mut().table.set_max_capacity(max);
        if let Some(table) = store.concurrent_resource_table() {
            table.set_max_capacity(max);
        }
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
