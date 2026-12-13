//! Wasm functions that a guest adds to itself while it runs: the host calls
//! of NightMonkey's in-process lane (a SpiderMonkey shell built for wasm that
//! compiles its JavaScript to wasm at run time).
//!
//! - `env.night_compile(req, req_len, resp) -> i32`: greent walks the guest's
//!   JS heap from the registration block, compiles its scripts with
//!   NightMonkey's compiler, and adds the bodies to the calling thread's
//!   function table.
//! - `env.wasm_add_funcs(blobs, lens, n, out) -> i32` and
//!   `env.wasm_add_funcs2(blobs, lens, n, externs, nextern, out) -> i32`: the
//!   guest's own function blobs (a functype then a code body), added the
//!   same way; `out` receives their table indices.
//! - `env.wasm_table_size() -> i32`: the size of table 0.
//!
//! The added functions form a new module instantiated in the caller's store.
//! It imports the guest's memories, tables and globals, which `edit` exports
//! under `__wjr_*` names when the module is loaded, so its code uses them at
//! the same indices. Table 0 is the C function pointer table: an added
//! function's pointer is its slot there. Every wasi thread has its own store
//! and table, so a function lands only in the thread that asked for it, as
//! a JS engine's code belongs to the thread (JSRuntime) that runs it.
//!
//! Ported from NightMonkey's `wasm-jit-runner` (Apache-2.0 WITH
//! LLVM-exception, https://github.com/bytecodealliance/nightmonkey).

use crate::runtime::Host;
use anyhow::{Context, bail, ensure};
use night_compiler::Options;
use night_compiler::source::SourceObjectId;
use night_compiler::wasm::inprocess::{HelperImportSpec, InprocOut, build_inprocess_batch, parse_sig_str};
use night_snapshot::{Registration, SliceMem, walk_compile_input};
use std::sync::mpsc;
use wasm_encoder::reencode::{Reencode, RoundtripReencoder};
use wasmparser::{Parser, Payload, TypeRef};
use wasmtime::{Caller, Extern, Func, Global, Instance, Linker, Module, Ref, SharedMemory, Table};

const MODULE: &str = "env";
const MEM_PREFIX: &str = "__wjr_mem";
const TABLE_PREFIX: &str = "__wjr_table";
const GLOBAL_PREFIX: &str = "__wjr_global";
/// The guest's allocator for what the compiler hands back (zeroed, 8-aligned, never freed).
const ALLOC_EXPORT: &str = "night_inproc_alloc";
const REQ_VERSION: u32 = 1;
const REQ_WORDS: u32 = 5;
const HELPER_WORDS: u32 = 3;
/// The compiler lowers nested blocks recursively; a large program overflows a default stack.
const COMPILE_STACK: usize = 256 << 20;

/// Whether `wasm` asks for these host calls: only such modules are edited.
pub fn wanted(wasm: &[u8]) -> bool {
    Parser::new(0).parse_all(wasm).any(|p| match p {
        Ok(Payload::ImportSection(r)) => r.into_imports().any(|i| {
            i.is_ok_and(|i| {
                i.module == MODULE && matches!(i.name, "night_compile" | "wasm_add_funcs" | "wasm_add_funcs2" | "wasm_table_size")
            })
        }),
        _ => false,
    })
}

/// Exports every memory, table and global as `__wjr_*<index>` and lifts the
/// tables' maximum, so added modules can import them and table 0 can grow.
pub fn edit(wasm: &[u8]) -> anyhow::Result<Vec<u8>> {
    let mut module = wasm_encoder::Module::new();
    let (mut n_mem, mut n_table, mut n_global) = (0u32, 0u32, 0u32);
    let mut exports_done = false;
    let mut reenc = RoundtripReencoder;
    let err = |e: wasm_encoder::reencode::Error| anyhow::anyhow!("re-encoding the module: {e:?}");
    let exports = |existing: &[(String, wasmparser::ExternalKind, u32)], n: (u32, u32, u32)| {
        use wasm_encoder::ExportKind as X;
        use wasmparser::ExternalKind as E;
        let mut sec = wasm_encoder::ExportSection::new();
        for (name, kind, index) in existing {
            let kind = match kind {
                E::Func | E::FuncExact => X::Func,
                E::Table => X::Table,
                E::Memory => X::Memory,
                E::Global => X::Global,
                E::Tag => X::Tag,
            };
            sec.export(name, kind, *index);
        }
        for i in 0..n.0 {
            sec.export(&format!("{MEM_PREFIX}{i}"), X::Memory, i);
        }
        for i in 0..n.1 {
            sec.export(&format!("{TABLE_PREFIX}{i}"), X::Table, i);
        }
        for i in 0..n.2 {
            sec.export(&format!("{GLOBAL_PREFIX}{i}"), X::Global, i);
        }
        sec
    };
    for payload in Parser::new(0).parse_all(wasm) {
        let payload = payload?;
        let raw = match &payload {
            Payload::CustomSection(r) => Some((0, r.range())),
            Payload::TypeSection(r) => Some((1, r.range())),
            Payload::FunctionSection(r) => Some((3, r.range())),
            Payload::MemorySection(r) => Some((5, r.range())),
            Payload::GlobalSection(r) => Some((6, r.range())),
            Payload::StartSection { range, .. } => Some((8, range.clone())),
            Payload::ElementSection(r) => Some((9, r.range())),
            Payload::CodeSectionStart { unchecked_range: r, .. } => Some((10, r.clone())),
            Payload::DataSection(r) => Some((11, r.range())),
            Payload::DataCountSection { range, .. } => Some((12, range.clone())),
            Payload::TagSection(r) => Some((13, r.range())),
            _ => None,
        };
        // A module without an export section gets one before the start section.
        if !exports_done && raw.as_ref().is_some_and(|(id, _)| *id >= 8) {
            module.section(&exports(&[], (n_mem, n_table, n_global)));
            exports_done = true;
        }
        match payload {
            Payload::ImportSection(reader) => {
                let mut sec = wasm_encoder::ImportSection::new();
                for imp in reader.into_imports() {
                    let imp = imp?;
                    match imp.ty {
                        TypeRef::Memory(_) => n_mem += 1,
                        TypeRef::Table(_) => n_table += 1,
                        TypeRef::Global(_) => n_global += 1,
                        _ => {}
                    }
                    let mut ty = reenc.entity_type(imp.ty).map_err(err)?;
                    if let wasm_encoder::EntityType::Table(t) = &mut ty {
                        t.maximum = None;
                    }
                    sec.import(imp.module, imp.name, ty);
                }
                module.section(&sec);
            }
            Payload::TableSection(reader) => {
                n_table += reader.count();
                let mut sec = wasm_encoder::TableSection::new();
                for table in reader {
                    let table = table?;
                    let mut ty = reenc.table_type(table.ty).map_err(err)?;
                    ty.maximum = None;
                    match table.init {
                        wasmparser::TableInit::RefNull => sec.table(ty),
                        wasmparser::TableInit::Expr(e) => sec.table_with_init(ty, &reenc.const_expr(e).map_err(err)?),
                    };
                }
                module.section(&sec);
            }
            Payload::ExportSection(reader) => {
                let existing = reader
                    .into_iter()
                    .map(|e| e.map(|e| (e.name.to_string(), e.kind, e.index)))
                    .collect::<Result<Vec<_>, _>>()?;
                module.section(&exports(&existing, (n_mem, n_table, n_global)));
                exports_done = true;
            }
            Payload::MemorySection(ref r) => {
                n_mem += r.count();
                let (id, range) = raw.unwrap();
                module.section(&wasm_encoder::RawSection { id, data: &wasm[range.start as usize..range.end as usize] });
            }
            Payload::GlobalSection(ref r) => {
                n_global += r.count();
                let (id, range) = raw.unwrap();
                module.section(&wasm_encoder::RawSection { id, data: &wasm[range.start as usize..range.end as usize] });
            }
            _ => {
                if let Some((id, range)) = raw {
                    module.section(&wasm_encoder::RawSection { id, data: &wasm[range.start as usize..range.end as usize] });
                }
            }
        }
    }
    if !exports_done {
        module.section(&exports(&[], (n_mem, n_table, n_global)));
    }
    Ok(module.finish())
}

pub fn add_to_linker(linker: &mut Linker<Host>) -> wasmtime::Result<()> {
    linker.func_wrap_async(MODULE, "night_compile", |mut caller: Caller<'_, Host>, (req, req_len, resp): (u32, u32, u32)| {
        Box::new(async move {
            Ok(match night_compile(&mut caller, req, req_len, resp).await {
                Ok(()) => 0,
                Err(e) => {
                    eprintln!("greent: night_compile failed: {e:#}");
                    1
                }
            })
        })
    })?;
    linker.func_wrap_async(
        MODULE,
        "wasm_add_funcs",
        |mut caller: Caller<'_, Host>, (blobs, lens, n, out): (u32, u32, i32, u32)| {
            Box::new(async move { Ok(report("wasm_add_funcs", add_funcs(&mut caller, blobs, lens, n, 0, 0, out).await)) })
        },
    )?;
    linker.func_wrap_async(
        MODULE,
        "wasm_add_funcs2",
        |mut caller: Caller<'_, Host>, (blobs, lens, n, externs, nextern, out): (u32, u32, i32, u32, i32, u32)| {
            Box::new(async move { Ok(report("wasm_add_funcs2", add_funcs(&mut caller, blobs, lens, n, externs, nextern, out).await)) })
        },
    )?;
    linker.func_wrap(MODULE, "wasm_table_size", |mut caller: Caller<'_, Host>| match table(&mut caller, 0) {
        Ok(t) => t.size(&caller) as i32,
        Err(e) => {
            eprintln!("greent: wasm_table_size failed: {e:#}");
            -1
        }
    })?;
    Ok(())
}

fn wt<T>(r: wasmtime::Result<T>, what: &str) -> anyhow::Result<T> {
    r.map_err(|e| anyhow::anyhow!("{what}: {e:?}"))
}

fn report(name: &str, r: anyhow::Result<()>) -> i32 {
    match r {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("greent: {name} failed: {e:#}");
            1
        }
    }
}

fn memory(caller: &mut Caller<'_, Host>) -> anyhow::Result<SharedMemory> {
    caller
        .get_export(&format!("{MEM_PREFIX}0"))
        .and_then(Extern::into_shared_memory)
        .context("the guest's memory 0 is not exported (greent edits modules that import env.night_compile)")
}

/// The guest's memory as bytes.
///
/// # Safety
///
/// Other guest threads may write the memory meanwhile; the caller reads only
/// what its own thread owns (its JS heap and its arguments), which stays put
/// while that thread is in this host call.
unsafe fn bytes(memory: &SharedMemory) -> &[u8] {
    let data = memory.data();
    // SAFETY: `UnsafeCell<u8>` has the layout of `u8`; see the function's contract.
    unsafe { std::slice::from_raw_parts(data.as_ptr().cast::<u8>(), data.len()) }
}

fn write(memory: &SharedMemory, addr: u32, src: &[u8]) -> anyhow::Result<()> {
    let data = memory.data();
    let dst = (addr as usize)
        .checked_add(src.len())
        .and_then(|end| data.get(addr as usize..end))
        .with_context(|| format!("guest write out of bounds at {addr:#x}"))?;
    for (d, s) in dst.iter().zip(src) {
        // SAFETY: a buffer the guest allocated for this call; its thread waits here.
        unsafe { *d.get() = *s };
    }
    Ok(())
}

fn read_u32(data: &[u8], addr: u32) -> anyhow::Result<u32> {
    let a = addr as usize;
    let b = data.get(a..a.checked_add(4).context("guest address overflows")?).with_context(|| format!("guest read out of bounds at {addr:#x}"))?;
    Ok(u32::from_le_bytes(b.try_into().unwrap()))
}

fn read_cstr(data: &[u8], addr: u32) -> anyhow::Result<String> {
    let tail = data.get(addr as usize..).with_context(|| format!("guest string out of bounds at {addr:#x}"))?;
    let len = tail.iter().position(|&b| b == 0).with_context(|| format!("unterminated guest string at {addr:#x}"))?;
    Ok(std::str::from_utf8(&tail[..len]).with_context(|| format!("guest string at {addr:#x} is not UTF-8"))?.to_string())
}

fn words(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}

fn table(caller: &mut Caller<'_, Host>, i: u32) -> anyhow::Result<Table> {
    caller.get_export(&format!("{TABLE_PREFIX}{i}")).and_then(Extern::into_table).with_context(|| format!("missing export {TABLE_PREFIX}{i}"))
}

/// The `__wjr_*` exports of one kind, in index order.
fn items<T>(caller: &mut Caller<'_, Host>, prefix: &str, get: impl Fn(Extern) -> Option<T>) -> Vec<T> {
    (0..).map_while(|i| caller.get_export(&format!("{prefix}{i}")).and_then(&get)).collect()
}

async fn guest_alloc(caller: &mut Caller<'_, Host>, size: u32) -> Result<u32, String> {
    let f = caller.get_export(ALLOC_EXPORT).and_then(Extern::into_func).ok_or_else(|| format!("the guest does not export `{ALLOC_EXPORT}`"))?;
    let f = f.typed::<u32, u32>(&*caller).map_err(|e| format!("`{ALLOC_EXPORT}` has the wrong type: {e}"))?;
    let addr = f.call_async(&mut *caller, size).await.map_err(|e| format!("`{ALLOC_EXPORT}` trapped: {e}"))?;
    if addr == 0 || addr % 8 != 0 {
        return Err(format!("`{ALLOC_EXPORT}({size})` returned {addr:#x}"));
    }
    Ok(addr)
}

struct Request {
    reg_addr: u32,
    helpers: Vec<HelperImportSpec>,
    options: Options,
}

fn read_request(data: &[u8], req: u32, req_len: u32) -> anyhow::Result<Request> {
    ensure!(req_len >= REQ_WORDS * 4, "request is {req_len} bytes, expected {}", REQ_WORDS * 4);
    let word = |i: u32| read_u32(data, req.wrapping_add(4 * i));
    let version = word(0)?;
    ensure!(version == REQ_VERSION, "request version {version}, greent speaks {REQ_VERSION}");
    let (reg_addr, helper_table, n_helpers, options) = (word(1)?, word(2)?, word(3)?, word(4)?);
    ensure!(n_helpers as usize <= data.len() / (HELPER_WORDS as usize * 4), "helper count {n_helpers} exceeds guest memory");
    let helpers = (0..n_helpers)
        .map(|i| {
            let entry = helper_table.checked_add(i * HELPER_WORDS * 4).context("helper table overflows")?;
            let name = read_cstr(data, read_u32(data, entry)?)?;
            let sig = parse_sig_str(&read_cstr(data, read_u32(data, entry + 8)?)?).map_err(|e| anyhow::anyhow!("helper `{name}`: {e}"))?;
            Ok(HelperImportSpec { name, sig, table_index: read_u32(data, entry + 4)? })
        })
        .collect::<anyhow::Result<_>>()?;
    let options = if options == 0 {
        Options::default()
    } else {
        Options::parse_str(&read_cstr(data, options)?).map_err(|e| anyhow::anyhow!("bad options: {e}"))?
    };
    Ok(Request { reg_addr, helpers, options })
}

fn compile_pool() -> Result<&'static rayon::ThreadPool, String> {
    static POOL: std::sync::OnceLock<Result<rayon::ThreadPool, String>> = std::sync::OnceLock::new();
    POOL.get_or_init(|| {
        rayon::ThreadPoolBuilder::new()
            .thread_name(|i| format!("night-compile-{i}"))
            .stack_size(COMPILE_STACK)
            .build()
            .map_err(|e| format!("building the compile pool: {e}"))
    })
    .as_ref()
    .map_err(Clone::clone)
}

async fn night_compile(caller: &mut Caller<'_, Host>, req_ptr: u32, req_len: u32, resp_ptr: u32) -> anyhow::Result<()> {
    let t0 = std::time::Instant::now();
    let stats = std::env::var_os("GREENT_NIGHT_STATS").is_some();
    let memory = memory(caller)?;
    let table_base = u32::try_from(table(caller, 0)?.size(&*caller)).context("table 0 over 4G entries")?;
    let (req, walk) = {
        // SAFETY: the request and this thread's JS heap (see `bytes`).
        let data = unsafe { bytes(&memory) };
        let req = read_request(data, req_ptr, req_len)?;
        let mem = SliceMem(data);
        let mut reg = Registration::read(&mem, req.reg_addr).context("reading the registration block")?;
        let walk = walk_compile_input(&mem, &mut reg).context("walking the JS heap")?;
        (req, walk)
    };
    let t_walk = t0.elapsed();
    let root: SourceObjectId = *walk.root_ids.first().context("no root script")?;

    // The compiler asks the guest for memory as it goes: it runs on its own
    // threads and each request comes back here, where the store is.
    let (size_tx, size_rx) = mpsc::channel::<u32>();
    let (addr_tx, addr_rx) = mpsc::channel::<Result<u32, String>>();
    let pool = compile_pool().map_err(anyhow::Error::msg)?;
    // The pool's closure must be Sync; only the one compiler thread receives.
    let addr_rx = std::sync::Mutex::new(addr_rx);
    let compiler = std::thread::spawn(move || {
        let out: Result<InprocOut, String> = pool.install(|| {
            build_inprocess_batch(&walk.source, root, &req.options, &req.helpers, table_base, &mut |size: u32| {
                size_tx.send(size).map_err(|_| "allocator channel closed".to_string())?;
                addr_rx.lock().unwrap().recv().map_err(|_| "allocator channel closed".to_string())?
            })
        });
        (out, walk)
    });
    while let Ok(size) = size_rx.recv() {
        if addr_tx.send(guest_alloc(caller, size).await).is_err() {
            break;
        }
    }
    let (out, walk) = compiler.join().unwrap_or_else(|_| std::process::abort());
    let out = out.map_err(|e| anyhow::anyhow!("compiling: {}", e.lines().next().unwrap_or("")))?;
    let t_compile = t0.elapsed();

    let base = add_bodies(caller, &out.blobs, &out.extern_table_indices).await?;
    ensure!(base == u64::from(table_base), "bodies landed at table[{base}], predicted {table_base}");
    let mut map = Vec::with_capacity(out.scripts.len() * 2);
    for &(sid, blob) in &out.scripts {
        let Some(&addr) = walk.script_addr.get(&sid) else {
            eprintln!("greent: night_compile: script source#{sid} has no heap address");
            continue;
        };
        map.extend([addr, table_base + blob]);
    }
    let env_len = u32::try_from(out.env_desc.len()).context("env_desc over 4 GiB")?;
    let env_addr = guest_alloc(caller, env_len).await.map_err(anyhow::Error::msg)?;
    write(&memory, env_addr, &out.env_desc)?;
    let map_addr = guest_alloc(caller, (map.len() * 4) as u32).await.map_err(anyhow::Error::msg)?;
    write(&memory, map_addr, &words(&map))?;
    let resp = [env_addr, env_len, map_addr, (map.len() / 2) as u32, out.blobs.len() as u32, table_base];
    write(&memory, resp_ptr, &words(&resp))?;
    if stats {
        eprintln!(
            "greent: night_compile: {} objects, {} bodies; walk {}ms, compile {}ms, total {}ms",
            walk.source.objects.len(),
            out.blobs.len(),
            t_walk.as_millis(),
            (t_compile - t_walk).as_millis(),
            t0.elapsed().as_millis()
        );
    }
    Ok(())
}

async fn add_funcs(caller: &mut Caller<'_, Host>, blobs: u32, lens: u32, n: i32, externs: u32, nextern: i32, out: u32) -> anyhow::Result<()> {
    ensure!(n >= 0 && nextern >= 0, "negative count");
    if n == 0 {
        return Ok(());
    }
    let memory = memory(caller)?;
    let (bodies, extern_indices) = {
        // SAFETY: arrays this thread passed (see `bytes`).
        let data = unsafe { bytes(&memory) };
        let at = |base: u32, i: u32| read_u32(data, base.checked_add(i.checked_mul(4).context("overflow")?).context("overflow")?);
        let bodies = (0..n as u32)
            .map(|i| {
                let (ptr, len) = (at(blobs, i)? as usize, at(lens, i)? as usize);
                Ok(data.get(ptr..ptr.checked_add(len).context("overflow")?).context("function blob out of bounds")?.to_vec())
            })
            .collect::<anyhow::Result<Vec<_>>>()?;
        let extern_indices = (0..nextern as u32).map(|i| at(externs, i)).collect::<anyhow::Result<Vec<_>>>()?;
        (bodies, extern_indices)
    };
    let base = add_bodies(caller, &bodies, &extern_indices).await?;
    let ptrs: Vec<u32> = (0..n as u64).map(|i| (base + i) as u32).collect();
    write(&memory, out, &words(&ptrs))
}

struct Body {
    params: Vec<wasm_encoder::ValType>,
    results: Vec<wasm_encoder::ValType>,
    code: Vec<u8>,
}

/// A blob: the functype tag 0x60, a functype, then a code body.
fn parse_body(bytes: &[u8]) -> anyhow::Result<Body> {
    let mut r = wasmparser::BinaryReader::new(bytes, 0);
    let tag = r.read_u8().context("empty function blob")?;
    ensure!(tag == 0x60, "a function blob starts with 0x60, not 0x{tag:02x}");
    let ty: wasmparser::FuncType = r.read().context("decoding the blob's functype")?;
    let enc = |t: &wasmparser::ValType| RoundtripReencoder.val_type(*t).map_err(|e| anyhow::anyhow!("valtype: {e:?}"));
    Ok(Body {
        params: ty.params().iter().map(enc).collect::<anyhow::Result<_>>()?,
        results: ty.results().iter().map(enc).collect::<anyhow::Result<_>>()?,
        code: bytes.get(r.current_position()..).filter(|b| !b.is_empty()).context("function blob has no code")?.to_vec(),
    })
}

fn ref_type(r: &wasmtime::RefType) -> anyhow::Result<wasm_encoder::RefType> {
    use wasm_encoder::{AbstractHeapType, HeapType};
    use wasmtime::HeapType as H;
    let ty = match r.heap_type() {
        H::Func | H::ConcreteFunc(_) | H::NoFunc => AbstractHeapType::Func,
        H::Extern | H::NoExtern => AbstractHeapType::Extern,
        other => bail!("unsupported heap type {other:?}"),
    };
    Ok(wasm_encoder::RefType { nullable: r.is_nullable(), heap_type: HeapType::Abstract { shared: false, ty } })
}

fn val_type(v: &wasmtime::ValType) -> anyhow::Result<wasm_encoder::ValType> {
    use wasm_encoder::ValType as E;
    use wasmtime::ValType as W;
    Ok(match v {
        W::I32 => E::I32,
        W::I64 => E::I64,
        W::F32 => E::F32,
        W::F64 => E::F64,
        W::V128 => E::V128,
        W::Ref(r) => E::Ref(ref_type(r)?),
    })
}

/// Compiles `bodies` as one module importing the guest's functions at
/// `extern_indices` of table 0 (as functions 0..), its memories, tables and
/// globals, instantiates it in the caller's store and appends the bodies to
/// table 0. Returns the first one's slot.
async fn add_bodies(caller: &mut Caller<'_, Host>, bodies: &[Vec<u8>], extern_indices: &[u32]) -> anyhow::Result<u64> {
    use wasm_encoder::{CodeSection, EntityType, ExportKind, ExportSection, FunctionSection, ImportSection, TypeSection};
    let funcs = bodies.iter().enumerate().map(|(i, b)| parse_body(b).with_context(|| format!("function blob {i}"))).collect::<anyhow::Result<Vec<_>>>()?;
    let mems: Vec<SharedMemory> = items(caller, MEM_PREFIX, Extern::into_shared_memory);
    let tables: Vec<Table> = items(caller, TABLE_PREFIX, Extern::into_table);
    let globals: Vec<Global> = items(caller, GLOBAL_PREFIX, Extern::into_global);
    let table0 = *tables.first().context("the guest has no table 0")?;

    let mut extern_funcs: Vec<Func> = Vec::with_capacity(extern_indices.len());
    let mut types = TypeSection::new();
    for (i, &idx) in extern_indices.iter().enumerate() {
        let f = match table0.get(&mut *caller, u64::from(idx)) {
            Some(Ref::Func(Some(f))) => f,
            _ => bail!("extern {i}: table[{idx}] holds no function"),
        };
        let ty = f.ty(&*caller);
        let params = ty.params().map(|p| val_type(&p)).collect::<anyhow::Result<Vec<_>>>()?;
        let results = ty.results().map(|r| val_type(&r)).collect::<anyhow::Result<Vec<_>>>()?;
        types.ty().function(params, results);
        extern_funcs.push(f);
    }
    for f in &funcs {
        types.ty().function(f.params.iter().copied(), f.results.iter().copied());
    }
    let n_extern = extern_funcs.len() as u32;
    let mut imports = ImportSection::new();
    let mut values: Vec<Extern> = Vec::new();
    let mut field = 0u32;
    let mut import = |sec: &mut ImportSection, ty: EntityType| {
        sec.import("e", &format!("i{field}"), ty);
        field += 1;
    };
    for (i, f) in extern_funcs.iter().enumerate() {
        import(&mut imports, EntityType::Function(i as u32));
        values.push(Extern::Func(*f));
    }
    for m in &mems {
        let ty = m.ty();
        let mt = wasm_encoder::MemoryType { minimum: 0, maximum: ty.maximum(), memory64: ty.is_64(), shared: true, page_size_log2: None };
        import(&mut imports, EntityType::Memory(mt));
        values.push(Extern::SharedMemory(m.clone()));
    }
    for t in &tables {
        let ty = t.ty(&*caller);
        let tt = wasm_encoder::TableType { element_type: ref_type(ty.element())?, table64: false, minimum: 0, maximum: None, shared: false };
        import(&mut imports, EntityType::Table(tt));
        values.push(Extern::Table(*t));
    }
    for g in &globals {
        let ty = g.ty(&*caller);
        let gt = wasm_encoder::GlobalType { val_type: val_type(ty.content())?, mutable: matches!(ty.mutability(), wasmtime::Mutability::Var), shared: false, thread_local: false };
        import(&mut imports, EntityType::Global(gt));
        values.push(Extern::Global(*g));
    }
    let mut func_sec = FunctionSection::new();
    let mut exports = ExportSection::new();
    let mut code = CodeSection::new();
    for (i, f) in funcs.iter().enumerate() {
        func_sec.function(n_extern + i as u32);
        exports.export(&format!("f{i}"), ExportKind::Func, n_extern + i as u32);
        code.raw(&f.code);
    }
    let mut module = wasm_encoder::Module::new();
    module.section(&types).section(&imports).section(&func_sec).section(&exports).section(&code);
    let module = wt(Module::new(caller.engine(), module.finish()), "compiling the added functions")?;
    let instance = wt(Instance::new_async(&mut *caller, &module, &values).await, "instantiating the added functions")?;

    let n = funcs.len() as u64;
    let base = wt(table0.grow_async(&mut *caller, n, Ref::Func(None)).await, "growing table 0")?;
    for i in 0..n {
        let f = instance.get_func(&mut *caller, &format!("f{i}")).context("added module lacks an export")?;
        wt(table0.set(&mut *caller, base + i, Ref::Func(Some(f))), "setting a table 0 slot")?;
    }
    Ok(base)
}
