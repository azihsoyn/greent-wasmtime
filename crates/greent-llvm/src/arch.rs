//! What differs between the targets: code is generated for the host, aarch64
//! or x86_64.

use llvm_sys::target_machine::LLVMCodeModel;

/// Trap instructions carry `TRAP_BASE + Trap` (`udf` on aarch64, `ud1` on
/// x86_64); other values are not ours.
pub const TRAP_BASE: u32 = 0x4700;

#[cfg(target_arch = "aarch64")]
mod imp {
    use super::*;
    use llvm_sys::target::*;

    pub const TRIPLE: &str = "aarch64-unknown-linux-gnu";
    /// x18 is the platform register on macOS; x21 holds the store context
    /// with the pinned register. LSE atomics avoid calls to helpers.
    /// Preemption by signal (docs/10) saves the 128-bit vector registers
    /// only, so no SVE or SME.
    pub const FEATURES: &[&str] = &[
        "+reserve-x18",
        "+reserve-x21",
        "+lse",
        "-outline-atomics",
        "-sve",
        "-sve2",
        "-sme",
    ];
    pub const PINNED_REG: &str = "x21";
    pub const SP: &str = "sp";
    /// Constants are read pc-relative right after the function.
    pub const CODE_MODEL: LLVMCodeModel = LLVMCodeModel::LLVMCodeModelTiny;
    /// As Cranelift's aarch64 backend assumes (`page_size_align_log2`).
    pub const HOST_PAGE_SIZE_LOG2: u8 = if cfg!(target_vendor = "apple") { 14 } else { 16 };
    /// aarch64-linux has no red zone.
    pub const NO_RED_ZONE: bool = false;
    /// `fmin` / `fmax` already return a quiet NaN.
    pub const QUIET_MIN_MAX: bool = false;

    pub fn init() {
        unsafe {
            LLVMInitializeAArch64TargetInfo();
            LLVMInitializeAArch64Target();
            LLVMInitializeAArch64TargetMC();
            LLVMInitializeAArch64AsmPrinter();
            // Inline assembly (`udf`) is assembled when the object is written.
            LLVMInitializeAArch64AsmParser();
        }
    }

    pub fn trap_asm(code: u32) -> String {
        format!("udf #{code}")
    }

    /// The offset of every instruction in `text`, with its trap.
    pub fn trap_sites(text: &[u8]) -> Result<Vec<(u32, Option<u32>)>, String> {
        Ok((0..text.len() & !3)
            .step_by(4)
            .map(|off| {
                let w = u32::from_le_bytes(text[off..off + 4].try_into().unwrap());
                // `udf #imm16` is `imm16` itself.
                (off as u32, (w >> 16 == 0).then_some(w))
            })
            .collect())
    }
}

#[cfg(target_arch = "x86_64")]
mod imp {
    use super::*;
    use llvm_sys::disassembler::*;
    use llvm_sys::target::*;

    pub const TRIPLE: &str = "x86_64-unknown-linux-gnu";
    /// r15 holds the store context with the pinned register. On macOS,
    /// preemption by signal (docs/10) saves xmm registers only, so no AVX;
    /// on Linux it saves the whole XSAVE area.
    pub const FEATURES: &[&str] =
        if cfg!(target_vendor = "apple") { &["+reserve-r15", "-avx"] } else { &["+reserve-r15"] };
    pub const PINNED_REG: &str = "r15";
    pub const SP: &str = "rsp";
    /// Constants and jump tables are read rip-relative from data placed after
    /// the function.
    pub const CODE_MODEL: LLVMCodeModel = LLVMCodeModel::LLVMCodeModelSmall;
    /// As Cranelift's x64 backend assumes (`page_size_align_log2`).
    pub const HOST_PAGE_SIZE_LOG2: u8 = 12;
    /// Preemption by signal saves registers right below the stack pointer
    /// (docs/10), where the System V red zone would be.
    pub const NO_RED_ZONE: bool = true;
    /// `llvm.minimum` / `llvm.maximum` become compares and blends, which
    /// return a signaling NaN operand as it is.
    pub const QUIET_MIN_MAX: bool = true;

    pub fn init() {
        unsafe {
            LLVMInitializeX86TargetInfo();
            LLVMInitializeX86Target();
            LLVMInitializeX86TargetMC();
            LLVMInitializeX86AsmPrinter();
            LLVMInitializeX86AsmParser();
            // To find where each instruction starts.
            LLVMInitializeX86Disassembler();
        }
    }

    /// `ud1 code(%rax), %eax`, written as bytes so that the encoding (with a
    /// 32-bit displacement) is fixed.
    pub fn trap_asm(code: u32) -> String {
        format!(".byte 0x0f, 0xb9, 0x80\n.long {code}")
    }

    /// The offset of every instruction in `text`, with its trap.
    pub fn trap_sites(text: &[u8]) -> Result<Vec<(u32, Option<u32>)>, String> {
        let triple = std::ffi::CString::new(TRIPLE).unwrap();
        let mut sites = Vec::new();
        unsafe {
            let dc = LLVMCreateDisasm(triple.as_ptr(), std::ptr::null_mut(), 0, None, None);
            if dc.is_null() {
                return Err("no disassembler".into());
            }
            let mut text_buf = [0 as std::ffi::c_char; 256];
            let mut off = 0;
            while off < text.len() {
                let rest = &text[off..];
                let len = LLVMDisasmInstruction(
                    dc,
                    rest.as_ptr().cast_mut(),
                    rest.len() as u64,
                    off as u64,
                    text_buf.as_mut_ptr(),
                    text_buf.len(),
                );
                if len == 0 {
                    LLVMDisasmDispose(dc);
                    return Err(format!("undecodable instruction at {off:#x}"));
                }
                let code = (rest.len() >= 7 && rest[..3] == [0x0f, 0xb9, 0x80])
                    .then(|| u32::from_le_bytes(rest[3..7].try_into().unwrap()));
                sites.push((off as u32, code));
                off += len;
            }
            LLVMDisasmDispose(dc);
        }
        Ok(sites)
    }
}

#[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
compile_error!("greent-llvm generates code for aarch64 and x86_64 only");

pub use imp::*;
