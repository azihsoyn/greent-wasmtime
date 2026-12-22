//! The CPU that Cranelift orders instructions for (docs/12).
//!
//! In code that mostly computes, such as hashes and ciphers, the order that is
//! fastest on Neoverse N2 is slower than the usual one on V3, and the other way
//! around. The code does the same in every order and runs on every CPU, so a
//! wrong guess costs time only.

#[cfg(feature = "compiler")]
use wasmtime::Config;

/// The CPU to order instructions for ([`Options::cpu`](crate::Options::cpu),
/// `GREENT_CPU`); it matters on arm64 only.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cpu {
    /// The CPU greent runs on. Code that is precompiled, and may run on
    /// another one, gets `Generic`.
    #[default]
    Host,
    /// An order that no CPU measured is slower with.
    Generic,
    NeoverseN2,
    NeoverseV3,
}

impl std::str::FromStr for Cpu {
    type Err = std::io::Error;

    fn from_str(s: &str) -> Result<Cpu, Self::Err> {
        Ok(match s {
            "host" => Cpu::Host,
            "generic" => Cpu::Generic,
            "neoverse-n2" => Cpu::NeoverseN2,
            "neoverse-v3" => Cpu::NeoverseV3,
            _ => {
                return Err(std::io::Error::other(format!(
                    "GREENT_CPU must be host, generic, neoverse-n2 or neoverse-v3, got {s}"
                )));
            }
        })
    }
}

impl Cpu {
    /// `GREENT_CPU`, or the default.
    pub fn from_env() -> wasmtime::Result<Cpu> {
        match std::env::var("GREENT_CPU") {
            Ok(v) => Ok(v.parse()?),
            Err(_) => Ok(Cpu::default()),
        }
    }

    /// Makes Cranelift order instructions for this CPU.
    #[cfg(feature = "compiler")]
    pub fn configure(self, config: &mut Config) {
        let cpu = match if self == Cpu::Host { host() } else { self } {
            Cpu::NeoverseN2 => "neoverse_n2",
            Cpu::NeoverseV3 => "neoverse_v3",
            // Cranelift's default.
            Cpu::Host | Cpu::Generic => return,
        };
        // SAFETY: the setting changes the order of instructions, not what the code does.
        unsafe { config.cranelift_flag_set("schedule_for", cpu) };
    }
}

/// The CPU greent runs on, `Generic` if it is not one of the others.
#[cfg(feature = "compiler")]
fn host() -> Cpu {
    static HOST: std::sync::OnceLock<Cpu> = std::sync::OnceLock::new();
    *HOST.get_or_init(|| {
        if !cfg!(all(target_arch = "aarch64", target_os = "linux")) {
            return Cpu::Generic;
        }
        // The kernel's copy of the CPU's id register. It is missing in some
        // sandboxes.
        std::fs::read_to_string("/sys/devices/system/cpu/cpu0/regs/identification/midr_el1")
            .ok()
            .and_then(|s| u64::from_str_radix(s.trim().trim_start_matches("0x"), 16).ok())
            .map_or(Cpu::Generic, by_midr)
    })
}

/// The CPU with this MIDR_EL1: the implementer is in bits 24 to 31, the part
/// number in bits 4 to 15.
#[cfg(feature = "compiler")]
fn by_midr(midr: u64) -> Cpu {
    const ARM: u64 = 0x41;
    const MICROSOFT: u64 = 0x6d;
    match (midr >> 24 & 0xff, midr >> 4 & 0xfff) {
        // Microsoft's is the Azure Cobalt 100, made of Neoverse N2 cores.
        (ARM | MICROSOFT, 0xd49) => Cpu::NeoverseN2,
        (ARM, 0xd84) => Cpu::NeoverseV3,
        _ => Cpu::Generic,
    }
}

#[cfg(all(test, feature = "compiler"))]
mod tests {
    use super::*;

    #[test]
    fn cpus_by_id() {
        assert_eq!(by_midr(0x410f_d490), Cpu::NeoverseN2);
        assert_eq!(by_midr(0x6d0f_d490), Cpu::NeoverseN2);
        assert_eq!(by_midr(0x410f_d840), Cpu::NeoverseV3);
        assert_eq!(by_midr(0x411f_d841), Cpu::NeoverseV3);
        // Neoverse N1, and Apple's.
        assert_eq!(by_midr(0x413f_d0c1), Cpu::Generic);
        assert_eq!(by_midr(0x611f_0221), Cpu::Generic);
    }

    #[test]
    fn names() {
        assert_eq!("neoverse-v3".parse::<Cpu>().unwrap(), Cpu::NeoverseV3);
        assert_eq!("host".parse::<Cpu>().unwrap(), Cpu::default());
        assert!("n2".parse::<Cpu>().is_err());
        // What this machine is; the CI log shows it.
        println!("host: {:?}", host());
    }
}
