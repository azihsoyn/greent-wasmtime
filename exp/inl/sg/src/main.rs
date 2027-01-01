// sg WASM...: instructions each Sightglass benchmark executes between bench.start and bench.end.
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use wasmtime::*;
use wasmtime_wasi::{WasiCtxBuilder, p1, p1::WasiP1Ctx, FsPerms};
use wasmtime_wasi::{ResourceTable, WasiCtx, WasiCtxView, WasiView, p2};
struct Ctx { ctx: WasiCtx, table: ResourceTable }
impl WasiView for Ctx { fn ctx(&mut self) -> WasiCtxView<'_> { WasiCtxView { ctx: &mut self.ctx, table: &mut self.table } } }
fn component(e: &Engine, bytes: &[u8], mut b: WasiCtxBuilder, cwasm: Option<&str>) -> Result<()> {
    let c = match cwasm { Some(f) => unsafe { component::Component::deserialize_file(e, f)? }, None => component::Component::new(e, bytes)? };
    if std::env::var_os("SG_BASE").is_some() { let r = c.image_range(); eprintln!("BASE {} {}", r.start as usize, r.end as usize); }
    let mut l = component::Linker::<Ctx>::new(e);
    p2::add_to_linker_sync(&mut l)?;
    let mut i = l.instance("bench")?;
    i.func_wrap("start", |_, ()| { usage(); perf("enable\n"); Ok(T[0].store(insns(), SeqCst)) })?;
    i.func_wrap("end", |_, ()| { T[1].store(insns(), SeqCst); perf("disable\n"); Ok(usage()) })?;
    let mut s = Store::new(e, Ctx { ctx: b.build(), table: ResourceTable::new() });
    let cmd = p2::bindings::sync::Command::instantiate(&mut s, &c, &l)?;
    let _ = cmd.wasi_cli_run().call_run(&mut s)?;
    Ok(())
}
static C: [AtomicU64; 2] = [AtomicU64::new(0), AtomicU64::new(0)];
static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static T: [AtomicU64; 2] = [AtomicU64::new(0), AtomicU64::new(0)];
// Linux: nanoseconds instead of the instructions and cycles of the macOS version.
fn insns() -> u64 {
    static ZERO: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    let t = ZERO.get_or_init(std::time::Instant::now).elapsed().as_nanos() as u64 + 1;
    C[N.fetch_add(1, SeqCst).min(1)].store(t, SeqCst);
    t
}
// SG_USAGE: page faults and microseconds in the kernel so far, on stderr.
fn usage() {
    if std::env::var_os("SG_USAGE").is_some() {
        // SAFETY: getrusage fills in the zeroed struct.
        let u = unsafe { let mut u: libc::rusage = std::mem::zeroed(); libc::getrusage(libc::RUSAGE_SELF, &mut u); u };
        eprintln!("USAGE {} {}", u.ru_minflt, u.ru_stime.tv_sec as i64 * 1_000_000 + u.ru_stime.tv_usec as i64);
    }
}
// perf stat --control: count only between bench.start and bench.end.
fn perf(cmd: &str) {
    use std::{fs::File, io::{Read, Write}, sync::OnceLock};
    static F: OnceLock<Option<(File, File)>> = OnceLock::new();
    let f = F.get_or_init(|| {
        let (c, a) = (std::env::var_os("PERF_CTL")?, std::env::var_os("PERF_ACK")?);
        Some((File::options().write(true).open(c).unwrap(), File::open(a).unwrap()))
    });
    if let Some((c, a)) = f {
        (&*c).write_all(cmd.as_bytes()).unwrap();
        assert!((&*a).read(&mut [0; 8]).unwrap() > 0);
    }
}
fn main() -> Result<()> {
    let mut c = Config::new();
    c.wasm_exceptions(true).wasm_gc(true).wasm_function_references(true);
    // SG_INLINE: inline within the module, as greent does for modules with GC types.
    if std::env::var_os("SG_INLINE").is_some() { c.compiler_inlining(wasmtime::Inlining::Yes); }
    // SG_CLIF=DIR: write the optimized CLIF of each function there.
    if let Ok(d) = std::env::var("SG_CLIF") { c.emit_clif(std::path::Path::new(&d)); }
    // SAFETY: only the order of instructions changes.
    for f in std::env::var("SG_FLAGS").unwrap_or_default().split(',').filter(|f| !f.is_empty()) { unsafe { c.cranelift_flag_enable(f) }; }
    if let Ok(cpu) = std::env::var("SG_CPU") { unsafe { c.cranelift_flag_set("schedule_for", &cpu) }; }
    if let Ok(t) = std::env::var("SG_TARGET") { c.target(&t)?; }
    let e = Engine::new(&c)?;
    e.set_dense_memories(std::env::var_os("SG_DENSE").is_some());
    // COMPILE_TO=FILE: compile the one program given and write its code there;
    // CWASM=FILE: run that code instead of compiling.
    if let Ok(out) = std::env::var("COMPILE_TO") {
        let bytes = std::fs::read(std::env::args().nth(1).unwrap())?;
        let code = if bytes[4] != 1 || bytes[6] != 0 { e.precompile_component(&bytes)? } else { e.precompile_module(&bytes)? };
        std::fs::write(out, code)?;
        return Ok(());
    }
    let cwasm = std::env::var("CWASM").ok();
    // COMPILE=N: only compile, N times on one thread; the cheapest one's instructions and cycles.
    if let Ok(n) = std::env::var("COMPILE") {
        let e = Engine::new(Config::new().wasm_exceptions(true).wasm_gc(true).wasm_function_references(true).parallel_compilation(false))?;
        for f in std::env::args().skip(1) {
            let bytes = std::fs::read(&f)?;
            let (mut bi, mut bc) = (u64::MAX, u64::MAX);
            for _ in 0..n.parse::<u32>()? {
                let get = || { let t = insns(); (t, t) };
                let a = get();
                if bytes[4] != 1 || bytes[6] != 0 { e.precompile_component(&bytes)?; } else { e.precompile_module(&bytes)?; }
                let b = get();
                bi = bi.min(b.0 - a.0); bc = bc.min(b.1 - a.1);
            }
            println!("{f} {bi} {bc}");
        }
        return Ok(());
    }
    for f in std::env::args().skip(1) {
        let mut words = f.split('@');
        let f = words.next().unwrap().to_string();
        let args: Vec<&str> = words.collect();
        let bytes = std::fs::read(&f)?;
        let dir = std::path::Path::new(&f).parent().unwrap();
        let mut b = WasiCtxBuilder::new();
        b.preopened_dir(dir, ".", FsPerms::ReadOnly)?;
        // SG_STDOUT: the program's output goes to ours, to check it.
        if std::env::var_os("SG_STDOUT").is_some() { b.inherit_stdout(); }
        if !args.is_empty() {
            b.arg("prog");
            b.args(&args);
        }
        let r = if bytes[4] != 1 || bytes[6] != 0 {
            component(&e, &bytes, b, cwasm.as_deref())
        } else {
            let m = match &cwasm { Some(f) => unsafe { Module::deserialize_file(&e, f)? }, None => Module::new(&e, &bytes)? };
            if std::env::var_os("SG_BASE").is_some() { let r = m.image_range(); eprintln!("BASE {} {}", r.start as usize, r.end as usize); }
            let mut l: Linker<WasiP1Ctx> = Linker::new(&e);
            p1::add_to_linker_sync(&mut l, |c| c)?;
            l.func_wrap("bench", "start", || { usage(); perf("enable\n"); T[0].store(insns(), SeqCst) })?;
            l.func_wrap("bench", "end", || { T[1].store(insns(), SeqCst); perf("disable\n"); usage() })?;
            let mut s = Store::new(&e, b.build_p1());
            l.instantiate(&mut s, &m).and_then(|i| {
                let start = i.get_typed_func::<(), ()>(&mut s, "_start")?;
                if !args.is_empty() { T[0].store(insns(), SeqCst); }
                let r = start.call(&mut s, ());
                if !args.is_empty() { r?; T[1].store(insns(), SeqCst); return Ok(()); }
                r
            })
        };
        let n = T[1].swap(0, SeqCst).saturating_sub(T[0].swap(0, SeqCst));
        if n == 0 { println!("{f} 0 {}", r.err().map_or(String::new(), |x| format!("{x:?}").replace('\n', " "))); } else { println!("{f} {n} {}", C[1].load(SeqCst) - C[0].load(SeqCst)); }
    }
    Ok(())
}
