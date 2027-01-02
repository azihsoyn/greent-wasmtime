# ライブラリとして組み込む（2026-12-06）

## 目的

Ayu の CLI（`ayu run`）が、スレッドを使う Ayu のモジュールを greent で動かせるようにする。そのために、greent をライブラリとして呼べる API（`greent_wasmtime::embed`、`src/embed.rs`）を足した。

Ayu のモジュール（ayu-lang SPEC §8.4）は次のものを使う。
- 共有メモリの import `env.memory`、`wasi.thread-spawn`、export `wasi_thread_start`
- スレッドごとの mutable global（そのためスレッドごとにインスタンスを作る）
- Wasm の例外
- 組み込む側が定義する host import `ayu:*`
- 入口の export `main`、引数を取る別の export（テストなど）

CLI（`src/main.rs`）も同じ `Program` / `Options` を使うようにした。Engine を設定する経路は 1 つで、CLI の動きと環境変数は変わらない。

## API

```rust
use greent_wasmtime::{Embedder, End, Host, OnTrap, Options, Program, RunHandle, run, block_on, blocking};
use greent_wasmtime::wasmtime;            // パッチを当てた Wasmtime（組み込む側もこれを使う）
use greent_wasmtime::greent_wasi::WasiCtxBuilder;

let program = Program::new(&Options::default(), &wasm)?;   // wasm は WAT でもよい
let out = run(&program, Arc::new(MyEmbedder), main_state, WasiCtxBuilder::new(), "main", &[])?;
```

| 名前 | 内容 |
| --- | --- |
| `Options` | ワーカー数、tick、LLVM、キャッシュ、`Tuning` など。`Default` は CLI の既定値（ワーカー数は CPU の数）。`Options::from_env()` は CLI と同じ `GREENT_*` 環境変数を読む |
| `Program::new(&options, wasm)` | atomic 命令の書き換え（`rewrite`）、CLI と同じ Engine の設定、`Module` のコンパイル、シグナルによるプリエンプションの登録を行う。`engine()` と `module()` で中身を取れる。同じ `Program` で `run` を何度でも（同時にも）呼べる |
| `trait Embedder` | 組み込む側の host 関数と、スレッドごとの状態（`type Thread`） |
| `run(&program, embedder, main, wasi, entry, args)` | export `entry` を新しいインスタンスで、メインスレッド（tid 0）として呼ぶ。`Outcome { results, main, end, run }` を返す |
| `Host::thread::<T>()` / `tid()` / `memory()` / `run_handle()` | host 関数の中から、そのスレッドの状態、tid、共有メモリ、実行のハンドルを取る |
| `block_on(&mut caller, fut)` | そのグリーンスレッドだけを止めて `fut` を待つ。ワーカーはその間ほかのスレッドを動かす |
| `blocking(&mut caller, f)` | `f` を OS スレッドのプール（greent-wasi のもの）で動かし、終わるまでそのグリーンスレッドだけを止める |
| `blocking_briefly(&mut caller, f)` | ふつうは 1 ms よりずっと短い `f`（ファイルの読み込みなど）をワーカーの上でそのまま動かす。ほかにワーカーが残らないとき（ワーカーが 1 個のときも）と、1 ms 以上かかった呼び出しの後の 64 回は、`blocking` と同じになる。M5 Pro では、キャッシュにある 4 KiB の読み込みが 11 µs から 0.5 µs、256 KiB が 28 µs から 14 µs になった |
| `RunHandle::stop()` | 実行中のすべてのスレッドを止める（後述） |
| `RunHandle::call_aside(state, entry, args)` | 同じモジュールの新しいインスタンスで、同じ共有メモリに対して export を呼ぶ。`call_aside_async` は Future を返す |

`Embedder` の関数:

| 関数 | 呼ばれる時 |
| --- | --- |
| `link(&mut Linker<Host>)` | greent 自身の定義（WASI、wasi-threads、`ayu:*`）の後。`allow_shadowing` を有効にしてあるので、greent の定義を上書きできる |
| `started(&RunHandle)` | 実行の準備ができて、入口を呼ぶ前。ハンドルを保存しておけば、ほかの OS スレッドから止めたり `call_aside` したりできる |
| `spawn(&mut parent, tid) -> Option<Thread>` | 親スレッドの `wasi.thread-spawn` の中。子の状態を返す。`None` なら spawn は -1 を返す |
| `thread_trapped(&mut thread, &SharedMemory, &Error) -> OnTrap` | spawn したスレッドがトラップした時（`proc_exit` と停止は除く）。既定は `OnTrap::Exit` |
| `thread_done(thread)` | spawn したスレッドが終わった時（戻った、トラップした、止められた、のどれでも） |

## git の依存として使う（2026-12-13）

greent は Wasmtime が手を入れた wasm-tools（wasmparser の `WaitqueueNew`、`GlobalType.thread_local` など）を前提にしている。greent の `Cargo.toml` はそれを `[patch.crates-io]` で差し替えているが、`[patch]` は依存する側のクレートには効かない。組み込む側は同じ差し替えを自分の `Cargo.toml` に書く。

向け先は greent のリポジトリではなく、vendor のリポジトリ（greent-wasmtime-vendor）にする。cargo は git の依存の中でパッケージを探すとき、サブモジュール（`vendor/wasmtime-src`）の中に入らないので、greent のリポジトリを指すと「wasm-encoder というパッケージは無い」になる。

`<G>` は使う greent のコミット、`<V>` はそのコミットが指す vendor のコミット（`git ls-tree <G> vendor/wasmtime-src` の 3 列目）。2 つは必ず組で上げる。

```toml
[dependencies]
greent-wasmtime = { git = "https://github.com/azihsoyn/greent-wasmtime", rev = "<G>", default-features = false }

[patch.crates-io]
json-from-wast = { git = "https://github.com/azihsoyn/greent-wasmtime-vendor", rev = "<V>" }
wasm-encoder = { git = "https://github.com/azihsoyn/greent-wasmtime-vendor", rev = "<V>" }
wasm-smith = { git = "https://github.com/azihsoyn/greent-wasmtime-vendor", rev = "<V>" }
wasmparser = { git = "https://github.com/azihsoyn/greent-wasmtime-vendor", rev = "<V>" }
wasmprinter = { git = "https://github.com/azihsoyn/greent-wasmtime-vendor", rev = "<V>" }
wast = { git = "https://github.com/azihsoyn/greent-wasmtime-vendor", rev = "<V>" }
wit-component = { git = "https://github.com/azihsoyn/greent-wasmtime-vendor", rev = "<V>" }
regalloc2 = { git = "https://github.com/azihsoyn/greent-wasmtime-vendor", rev = "<V>" }
```

`regalloc2` は、コンパイルしたコードの速さだけに関わる。この行が無くても動き、crates.io のレジスタ割り当てが使われる（[12](12-llvm-backend.md)）。

使わないクレートについて「patch was not used in the crate graph」と警告が出るが、害は無い。greent 4733192 と vendor 998c072 の組で、`default-features = false` と `features = ["compiler", "perf-map"]` の両方の `cargo check` が通ることを確かめた。

## スレッドの状態は型を消して持つ

`Host` は組み込む側の状態を `Box<dyn Any + Send>` で持つ。`Host::thread::<T>()` はそれを `T` にダウンキャストする。型が違えば、型の名前を付けて panic する。`Embedder` の関連型は内部のアダプタ（オブジェクト安全なトレイト）で包む。そのため greent の `Linker<Host>` と greent-wasi はジェネリックにならず、CLI の経路も変わらない。

メインスレッドの状態は `run` の引数で渡し、`Outcome::main` で返ってくる。spawn したスレッドの状態は `spawn` で作られ、`thread_done` に渡される。

## 終わり方

`run` は次のどれかで戻る。どの場合も、メインスレッドが終わるまで待ってから戻る。

| `End` | 条件 | ほかのスレッド |
| --- | --- | --- |
| `Returned` | 入口が戻った。`results` に戻り値が入る | 動き続ける。止めるには `outcome.run.stop()` |
| `Exit(code)` | どれかのスレッドが `proc_exit` を呼んだ | 止める |
| `Trap(error)` | メインスレッドがトラップした、または spawn したスレッドがトラップして `thread_trapped` が `Exit` を返した | 止める |
| `Stopped` | `RunHandle::stop()` が呼ばれた | 止める |

最初に起きた理由が勝つ。入口が戻った後に別のスレッドが `proc_exit` を呼ぶかトラップして `Exit` になった場合も、残りのスレッドを止める。CLI は入口が戻るとプロセスを終えるので、この区別は CLI では見えない。CLI の spawn したスレッドのトラップは、これまでどおりプログラムを終える（`thread_trapped` は無い）。

## 停止

`stop()` は止めるフラグを立て、待っているスレッドをすべて起こす。

- `memory.atomic.wait` で待っているスレッドは、parker の全シャードから取り出して起こす（`Parker::wake_all`）。起きたスレッドはフラグを見て `Stopped` でトラップする。待つ側はシャードのロックの中で値を比べる時にフラグも見るので、`stop()` と同時に待ち始めたスレッドも取りこぼさない。
- `block_on`（WASI の `poll_oneoff` や `fd_read` などを含む）で止まっているスレッドは、`tokio::sync::Notify` で起こす。これは組み込んだ実行だけで、CLI では使わない（I/O を待つたびに Notify のロックを取らないため）。
- wasm を実行中のスレッドは、次のプリエンプションでトラップする。epoch のコールバックが `Stopped` を返す。epoch のチェックがあるコード（`async_preemption: false`）では、チェックの所でトラップする。シグナルによるプリエンプション（既定）では、greent がスレッドを止まった場所から wasm のトラップとして再開する。Wasmtime が wasm のフォールトを扱うのと同じで、wasm のフレームを飛ばして wasm に入った所に戻る（docs/10）。どちらでも wasm の呼び出しは `Stopped` で戻り、ほかのスレッドと同じ終わり方をする（`thread_done`、Store とファイバーのスタックの解放）。
- 止めた後、greent は wasm を実行中のスレッドが残っている間、tick ごとにすべてのワーカーへシグナルを送る。通常のティッカーは、ほかに待っているタスクがある時しか送らないため。
- `wasi.thread-spawn`、`sched_yield`、待ちから戻った時も、フラグを見て `Stopped` でトラップする。

`stop()` は何度呼んでもよく、どの OS スレッドからでも、host 関数の中からでも呼べる。

## call_aside

`ayu_ready` のような、`main` の実行中に別に呼ぶ関数のための API。同じモジュールの新しいインスタンスを作り、同じ共有メモリに対して export を呼ぶ。新しいインスタンスの global は初期値になる。

- 専用のグリーンスレッドで動く。`call_aside` は呼んだ OS スレッドを止めて結果を待つ。host 関数の中からは `block_on(&mut caller, run.call_aside_async(...))` を使う（`call_aside` はワーカーを止めてしまう）。
- 引数の状態は、そのグリーンスレッドの `Host::thread` になり、結果と一緒に返ってくる。
- トラップは結果のエラーになり、実行は終わらない（`thread_trapped` も呼ばない）。
- 実行が止められた後は `Stopped` のエラーになる。`run` が戻った後でも、止められていなければ呼べる。

## 事前コンパイルと小さい組み込み（2026-12-07）

- `Program::precompile(&options, wasm)` は、書き換えた module をコンパイルして、バイト列を返す。`Program::from_precompiled(&options, bytes)`（unsafe）は、それをコンパイルせずに読み込む。バイト列は、greent の目印、書き換えの結果（置き換えた atomics の数、インスタンスを使い回せるか、例外を使うか）、Wasmtime の serialize の結果の順に並ぶ。Wasmtime は、互換のない設定で作ったコードを拒む。信頼できない入力を渡してはいけない（中の機械語がそのまま動く）。
- feature（既定は `cli`、全部入り）:

| feature | 中身 |
| --- | --- |
| `compiler` | Cranelift。`Program::new` と `Program::precompile` |
| `cache` | Wasmtime のコンパイル結果のディスクキャッシュ（`Options::cache`） |
| `wat` | WAT のテキストも受け付ける |
| `typescript` | `greent.strip_types`（swc） |
| `tokio-executor` | `GREENT_EXECUTOR=tokio` |
| `cli` | 上のすべて。`greent` コマンドに要る |

- `default-features = false` で、事前コンパイルしたものを動かすだけの組み込みにできる。最小の埋め込み（`from_precompiled` と `run`）の実行ファイルは、strip と thin LTO で 2.7 MB（全部入りで `Program::new` を使うと 16.8 MB）。

## Ayu の要望で足したもの（2026-12-07）

- `Embedder::spawn(parent, tid, start_arg)`: `thread-spawn` に渡された引数も受け取る。
- `Embedder::thread_trapped(thread, &Trapped)`: `Trapped` に、メモリ、エラー、`start_arg`、トラップしたインスタンスの export されたグローバル（名前と値、greent が足した `__greent*` は除く）が入る。Ayu は失敗した場所をグローバルに持つ。インスタンスを共有しているスレッドでは、スレッドごとのグローバルは Store の中にあって export として読めないので、空になる（例外を使うモジュールは共有しない）。
- `Outcome::trap_globals`: `End::Trap` のとき、run を終わらせたトラップのインスタンスのグローバル。
- `RunHandle::call_aside` は `Aside { result, thread, trap_globals }` を返す。
- `RunHandle::notify(addr, count)`: ホストから guest の待ちを起こす。greent は待ちを自分の parker で持つので、`SharedMemory::atomic_notify` では起きない。
- `RunHandle::memory()`、`RunHandle::wait_for_threads(timeout)`（止めた後などに、起動したスレッドの終わりを待つ）、`RunHandle::live_stores()`（生きている Store の数。テストと診断用）、`Host::thread_ref::<T>()`。
- `Options::configure`: Engine の `Config` に最後に手を入れる関数（`wasm_backtrace_max_frames` など）。
- `RunHandle::wake_all()`（guest からは import `greent.wake_all: () -> i32`）: `memory.atomic.wait` で寝ている green thread を全部起こす（notify と同じく 0 を返す。止めはしない）。寝ていないスレッドには「許可」を残し、次の wait がすぐ 0 を返す。世代のカウンタを上げてから parker の各区画を起こし、wait は値の比較と同じロックの中で世代を見るので、wait に入りかけたスレッドも取りこぼさない。Ayu は、キャンセルのフラグを立ててから呼ぶことで、wait の 10 ms のタイムアウトをやめられる。費用は、普段の wait 1 回あたり十数命令（待ちと起こしだけのベンチで命令数 +1%）。
- `Program::precompile_for(&options, wasm, target)`: 別のマシン向けに事前コンパイルする（`target` は `x86_64-unknown-linux-gnu` のようなターゲットの三つ組。Cranelift で、LLVM は使えない）。ホストと違うアーキテクチャには `cross` feature（Cranelift の全バックエンド）が要る。読み込む側は、同じ `Options` で `from_precompiled` を使う。CPU の機能はホストのものしか調べないので、別のマシン向けは各アーキテクチャの基本の命令だけを使う。例外は Apple Silicon（`aarch64-apple-*`）で、どの CPU も持つ LSE のアトミック命令を使う。
- `Embedder::instantiated(thread, &mut InstanceGlobals)`: 新しいインスタンスが動き出す前に、export されたグローバルを読み書きする（`get` / `set`）。Ayu は実行時に選ぶモードをこれで設定する。main、call_aside、自分のインスタンスを持つ起動スレッド（使い回したインスタンスでは、グローバルを初期値に戻した後）で呼ぶ。インスタンスを共有するスレッドでは呼ばない。エラーはそのスレッドの失敗になる。
  - `InstanceGlobals::index(name)` で `GlobalIndex` を取り、`get_at` / `set_at` に渡す。番号はプログラムのどのインスタンスでも、どの実行でも同じなので、名前は一度だけ引いて番号を持っておく。export されたグローバルが違うモジュールでは使えない（`get_at` は `None`、`set_at` はエラー）。起動のたびにグローバルを 2 つ設定すると、名前で（`get` で確かめてから `set`）150〜190 ns、番号で 65〜70 ns かかった（`cargo run --release --example probe_instantiated`、ワーカー 1 本、2 万回起動）。
- `Program` を drop すると、実行器のワーカーは、仕事が見つからなくなった時点で終わる（積まれた仕事は走り切る）。いつまでも待っている green thread は、そのまま残る。

## ワーカーごとのキャッシュのための global（2026-12-12）

Ayu はメモリ確保のキャッシュをワーカー（OS スレッド）ごとに持つ。タスクごとに持つと、手元に置く量がタスクの数に比例するため。そのために、モジュールが次の 2 つの global（どちらも `mut i32`）を export すると、greent が扱う。

- `greent:worker`：M:N のエグゼキュータは、タスクを動かす直前にそのワーカーの番号（0 から）をここに書く。書くのは、poll するたびと、ファイバーの受け渡し（docs/06）でタスクを引き取るとき。wasm からは `global.get` 1 回で読める。インスタンスを共有していれば store context の slot、していなければインスタンスの global に書く。書く場所はスレッドが動き出すとき（main と call_aside はインスタンス化のあと）に `executor::set_worker_slot` で登録する。greent の外（tokio のエグゼキュータ、Wasmtime を直接使うとき）では書かれないので、Ayu は初期値を -1 にして、-1 のときはタスクごとのキャッシュを使う。
- `greent:no_preempt`：0 でないあいだは、シグナルでも epoch のチェックでも、スレッドを yield させない（epoch の callback が `Continue` を返す）。yield は、値が 0 に戻ったあとの次のティックまで遅れる。Ayu は確保・解放の入口で 1、出口で 0 にする。確保・解放はブロックも yield もせず、ホスト関数も呼ばない。そのあいだにスレッドが別のワーカーへ移らないので、読んだワーカー番号のキャッシュをロックなしで触れる。共有 GC ヒープの回収が待っているあいだも yield しないので、回収はその区間が終わってから次の止まり場所で止まるのを待つ。

`greent:no_preempt` を立てたあいだに `greent:worker` を読み、ホストに聞いた実際のワーカーと比べるテストを足した（`tests/embed.rs`、ワーカー 2 本に 9 本のスレッド、非同期プリエンプションと epoch の両方）。
- 立てたあいだも yield させるようにすると、食い違いが 71 回出る
- poll のたびの書き込みを外すと、食い違いが 95,802 回出る

## ソケットの準備を待つ（2026-12-13）

`embed::wait_ready(caller, fd, write, timeout)` は、`fd` が読める（`write` なら書ける）ようになるまで、呼んだグリーンスレッドだけを止めて true を返す。`timeout` が過ぎたら false を返す。ワーカーは止めない。待つのは greent-wasi の reactor（epoll / kqueue を待つスレッド 1 本）で、WASI のソケットと同じ仕組みである。`fd` は非ブロッキングにして、まず読み書きを試し、`WouldBlock` のときだけ待つ。true のあとでも `WouldBlock` になることがあるので、そのときはもう一度待つ。待ったことのある `fd` は、閉じる前に `embed::forget(fd)` を呼ぶ。止められたら `Stopped` でトラップする。

Ayu の `ayu:net` は、読み書きのたびに `blocking` でプールのスレッドに渡していた。1 回の I/O でスレッドの受け渡しが 2 回起き、Go と同じ負荷でリクエストあたりの CPU 時間が Ayu 112 µs、Go 23 µs だった。

`timeout` のタイマーは、準備より先に見る。reactor の待ちは、登録したあとに一度でも poll されると完了するので、タイマーで起こされたときに準備できたと見てしまうため。`tests/embed.rs` に、ワーカー 1 本で 5 本のスレッドが別のスレッドから 300 ms 後に届く 1 バイトを待って約 300 ms で終わることと、何も届かないソケットで false になることのテストを足した。順番を逆にすると、後者が true になって落ちる。

## 待つたびのシステムコールを無くした reactor（2026-12-13）

Ayu の `GET /health` のプロファイル（ワーカー 4 本、64 接続）では、ワーカーの時間の 8.5% が reactor のロック 1 本でのスピンだった。待つたびに、そのロックを持ったまま fd を poller に登録し（`kevent` / `epoll_ctl`）、起こしたあとに reactor のスレッドが削除していた。待ち 1 回でシステムコール 2 回である。ロックを分けるだけでは悪くなった。ワーカーと reactor のスレッドが 1 つの kqueue に同時に `kevent` を呼ぶようになり、1 往復のシステム時間が 17 µs から 25 µs に増えた。

今は、fd を最初に待つときに edge-triggered で登録し、`forget` まで残す。書き込みの待ちは、初めて書き込みで待つときに足す。待つときにシステムコールはしない。誰も待っていないときに来た edge は印として残し、次の待ちがそれを取ってすぐ返す。待っているスレッドを起こした edge は、そのスレッドたちが使ったことにするので、起こされた側は `WouldBlock` まで読み書きを繰り返す。1 つの fd を複数のグリーンスレッドで待つとき（accept のループ）、`WouldBlock` を受けてまだ待ち始めていないスレッドは、その edge では起こされない。起こされた側が `WouldBlock` まで accept する。時間切れで待ちをやめたときは、起こし先を一覧から外すので、あとの edge を使ってしまわない。待ちの一覧は fd ごとに 64 本に分けている。

`guests/net-echo` に 64 接続で 16 バイトの往復をさせた（C のクライアント、ワーカー 4 本、M5、128 万往復を交互に 3 回）。

| | 1 往復の CPU | user | system | 往復/秒 |
| --- | ---: | ---: | ---: | ---: |
| 前 | 20.1 µs | 4.0 秒 | 21.8 秒 | 171,000 |
| 後 | 15.6 µs | 4.4 秒 | 15.6 秒 | 186,000〜195,000 |

閉じる前の `forget` は前より大事になった。登録はそれまで残るので、呼ばないと同じ番号の新しい fd がそれを引き継いでしまう。`crates/greent-wasi/src/reactor.rs` の単体テストで、最初の待ちより前に来たデータ、誰も待っていないときの edge、起こされる場合、番号の使い回し、書き込みの追加、待ちをやめたスレッドを確かめている。

## メモリの上限（2026-12-10）

`Options::max_memory_size`（CLI の `--max-memory-size`）は、ゲストのメモリが伸びられるバイト数の上限である。どのスレッドからでも、超える `memory.grow` は -1 を返す。すべてのグリーンスレッドのストアにその大きさの `StoreLimits` を付ける。メモリは共有なので、どのストアもメモリ全体の大きさを見る。そのため、上限はスレッドごとではなくメモリ全体に効く（共有メモリを伸ばす時にストアの limiter に聞くのは `patches/wasmtime-shared-memory-limits.patch`）。メモリはストアより先に作るため、最初から上限を超えるモジュールは `run` がエラーを返す。`None`（既定）では limiter を付けない。

`Tuning::max_threads`（CLI の `--max-threads`、`GREENT_MAX_THREADS`）は、ゲストが同時に生かしておけるグリーンスレッドの数の上限である。超える `thread-spawn` は失敗を返す。待っているスレッドは 1 本あたり約 18 KiB のホストのメモリを使い、これは `max_memory_size` に数えない。既定の 0 は上限なしで、Wasmtime と同じである。動き出す前のスレッドもこの数に入るので、100 万本を一気に作るプログラムは上限を付けると途中で失敗する。同時に生成したスレッドが同じ時に検査を通ることがあり、上限を超える数はワーカー数までである。

## 制限

- `blocking` の `f` は止められない。`stop()` でグリーンスレッドはすぐにトラップするが、`f` は OS スレッドで最後まで動き、結果は捨てられる。
- `block_on` を使わずに長く戻らない host 関数の中にいるスレッドは、戻るまで止まらない。メインスレッドがそうなら、`run` も戻らない。
- シグナルによるプリエンプションで止めたスレッドは、Store、ファイバーのスタック、待ちの Future をプロセスが終わるまで持ち続ける。
- 例外のタグを持つモジュール（Ayu のモジュール）は、インスタンスを共有しない（docs/09）。スレッドごとの global があるモジュールは、インスタンスも再利用しない。
- `Val` の参照型（`funcref`、`externref` など）は、引数にも戻り値にも使えない。数値型だけを想定している。
- 実行ごとに共有の状態をリークする。グリーンスレッドの `Host` がそれを参照カウント無しで借りるため。共有の状態は、parker の 1,024 シャードなど約 130 KB と WASI のコンテキストのほかに、ゲストの共有メモリと、再利用のために残したインスタンスも持つ。そのため、ゲストが触ったメモリのページも返らない。16 MiB のメモリを埋めてスレッドを 4 本起こすモジュールを 1 つの `Program` で 200 回 `run` すると、RSS は 29 MB から 1.6〜2.4 GB まで増えた（2026-12-10）。1 プロセスで 1 回 `run` する使い方（`ayu run`）では問題にならない。何度も `run` する組み込みは、プロセスを分ける。
- `Program` は、最初の `run` で M:N のエグゼキュータを作る。そのワーカースレッドは、`Program` を drop しても止まらない（ティッカーは止まる）。シグナルによるプリエンプションを使う `Program` のコードも、シグナルハンドラがアドレスで判定するので解放しない。
- `run` は M:N のエグゼキュータだけで動く（`ExecutorKind::Tokio` は CLI だけ）。`run` を greent のグリーンスレッドの中から呼んではいけない。

## 性能

CLI の経路で増えたのは、待ちの比較と待ちから戻った時のフラグの読み込み 1 回ずつ、spawn での読み込み 1 回と分岐 1 つ、tick ごとのコールバックでの読み込み 1 回。parker と waiter には手を入れていない（`wake_all` を足しただけ）。

## テスト

`tests/embed.rs`。WAT のモジュールと小さい `Embedder` で次を確かめる。
- host 関数が `Host::thread` を読む。`spawn` が親から子の名前を付ける（"0.1"、"0.1.1"、"0.2"）。組み込む側の `ayu:clock.monotonic` が greent のものを上書きする
- `thread_trapped` が `Continue` なら、トラップしたスレッドだけが終わり、メインスレッドは普通に戻る。`Exit` なら `End::Trap` で終わり、待っていたメインスレッドも止まる
- `atomic.wait` で待つスレッドと、ループで回り続けるスレッド（メインスレッドを含む）がいる状態で、host 関数から `stop()` を呼ぶと、`run` がすぐに `End::Stopped` で戻り、全スレッドの `thread_done` が呼ばれ、全部の Store が解放される（`RunHandle::live_stores` が 0 になる）。シグナルによるプリエンプションと epoch のチェックの両方で
- メインスレッドが書いたメモリを、host 関数の中の `call_aside_async` と、外の OS スレッドからの `call_aside` で読む
- ワーカー 1 個で 5 本のスレッドが `blocking` で 300 ms 眠ると、全体が約 300 ms で終わる
- 引数と複数の戻り値を持つ入口、同じ `Program` での 2 回目の実行、無い入口のエラー

`tests/parker.rs` に `wake_all` のテストも足した。
