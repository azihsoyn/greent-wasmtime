# NightMonkey on greent

SpiderMonkey built for wasm with [NightMonkey](https://github.com/bytecodealliance/nightmonkey)'s
compiler hooks. The shell asks greent to compile its JavaScript to wasm while
it runs (`env.night_compile`, `--features night`, [docs/en/18](../../docs/en/18-javascript-compiled-at-run-time.md)).

## Build

1. SpiderMonkey: a checkout of `https://github.com/bytecodealliance/firefox.git`
   at `bb93a54a5cfce0401bade5dd3fa2b6e27e9bc63b` (the commit StarlingMonkey
   uses). On macOS apply `firefox-macos-ld.patch`: Apple's current linker no
   longer prints what configure looks for to recognise ld64.
2. Build it with NightMonkey's `spidermonkey/mozconfig` plus, on macOS:

   ```
   ac_add_options --with-sysroot=<wasi-sdk>/share/wasi-sysroot
   ac_add_options --host=aarch64-apple-darwin
   ac_add_options --disable-bootstrap
   ```

   and drop `--disable-stdcxx-compat` (Linux only). `CC`, `CXX` and `AR` are
   wasi-sdk's `clang`, `clang++` and `llvm-ar`; `llvm-readelf` must be on `PATH`.
3. NightMonkey at `c8ced515870d4f0470f6cf5a8ce7639846ec5e33` with
   `late-compile.patch` applied:

   ```
   cmake -S <nightmonkey> -B <build> -DSPIDERMONKEY_DIST=<firefox>/obj-nightmonkey-sm/dist -DCMAKE_BUILD_TYPE=Release
   cmake --build <build> --target js-inproc
   ```

   Inside a StarlingMonkey checkout, set `RUSTUP_TOOLCHAIN=stable`: its
   `rust-toolchain.toml` pins a Rust too old for the runner's Wasmtime.

## Run

```
cargo build --release --features night
target/release/greent --dir . <build>/bin/js-inproc --night-late program.js
```

`--night-late` (from `late-compile.patch`) runs the program's top level,
records the heap it built, has greent compile every script, then calls the
program's global `main()`. NightMonkey's own `--night-inprocess` compiles
before the top level runs, when no object exists yet to predict types from.
