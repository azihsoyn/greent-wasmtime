//! `greent-tsc <in.ts> [-o out.wasm] [--wat] [--strict]`: compiles typed
//! TypeScript to a WebAssembly module that `greent` runs. Without `--strict`, a
//! statement of JavaScript that cannot be compiled ends the program when it
//! gets there.

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut input = None;
    let mut output = None;
    let (mut wat, mut strict) = (false, false);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "-o" => output = it.next().cloned(),
            "--wat" => wat = true,
            "--strict" => strict = true,
            _ if input.is_none() => input = Some(a.clone()),
            _ => return usage(),
        }
    }
    let Some(input) = input else { return usage() };
    let source = match std::fs::read_to_string(&input) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("greent-tsc: {input}: {e}");
            return ExitCode::FAILURE;
        }
    };
    let result = if wat {
        greent_tsc::compile_to_wat(&input, &source).map(String::into_bytes)
    } else {
        let load = |path: &std::path::Path| std::fs::read_to_string(path).ok();
        let made = if strict { greent_tsc::compile_with(&input, &source, &load).map(|b| (b, Vec::new())) } else { greent_tsc::compile_leniently(&input, &source, &load) };
        made.map(|(bytes, stops)| {
            stops.iter().for_each(|e| eprintln!("warning: the program ends if it gets here: {e}"));
            bytes
        })
    };
    let bytes = match result {
        Ok(b) => b,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let output = output.unwrap_or_else(|| {
        let stem = input.strip_suffix(".ts").unwrap_or(&input);
        format!("{stem}.{}", if wat { "wat" } else { "wasm" })
    });
    if let Err(e) = std::fs::write(&output, bytes) {
        eprintln!("greent-tsc: {output}: {e}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn usage() -> ExitCode {
    eprintln!("usage: greent-tsc <in.ts> [-o out.wasm] [--wat] [--strict]");
    ExitCode::FAILURE
}
