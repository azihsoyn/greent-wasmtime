"""Puts the change in regalloc2 behind GREENT_CRANELIFT_REGALLOC_USES, to time both with one binary."""
p = "regalloc2/src/ion/process.rs"
s = open(p).read()
a = "    let x = (num_uses as f32 / FEW_USES).max(1.0);\n"
assert s.count(a) == 1
s = s.replace(a, """    extern crate std;
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if !*ON.get_or_init(|| std::env::var("GREENT_CRANELIFT_REGALLOC_USES").as_deref() != Ok("0")) {
        return 1.0;
    }
""" + a)
open(p, "w").write(s)
