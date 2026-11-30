# Wasmtime の機能の現状（2026-11-30, wasmtime 51.0.0）

crate のソース（`~/.cargo/registry/src/*/wasmtime-51.0.0`）と `examples/probe_preempt.rs` の実行で確かめた。

## 各機能

| 機能 | 現状 | 根拠 |
| --- | --- | --- |
| async（ファイバー） | 常に有効。`Config::async_support` は非推奨で効果なし。`TypedFunc::call_async` / `Linker::instantiate_async` / `func_wrap_async` で使う | `src/config.rs:429`, `src/runtime/func/typed.rs:137` |
| epoch interruption | `Config::epoch_interruption(true)` ＋ `Store::epoch_deadline_callback` から `UpdateDeadline::Yield(n)` を返す。`YieldCustom(n, future)` で yield の仕方を差し替えられる。`Store::epoch_deadline_async_yield_and_update` もある（`store/async_.rs` にある。当初 `store.rs` だけを検索して「実体が無い」と誤記していた） | `src/runtime/store.rs:389`, `:1192`, `src/runtime/store/async_.rs:141` |
| threads（atomic 命令・shared 属性） | 既定で有効（tier 2）。Pulley では使えない | `src/config.rs:1040`, `:2516` |
| SharedMemory | `Config::shared_memory(true)` を明示しないと作れない（既定 false）。`SharedMemory` は `Clone` で、`Linker::define` で複数の Store に import させられる | `src/config.rs:3490`, `src/runtime/memory.rs:1149` |
| Wasm stack switching 提案 | x86_64 の Linux / macOS だけ。aarch64 では使えない | `src/config.rs:2526` |
| エラー型 | `call_async` などは anyhow ではなく独自の `wasmtime::Error` を返す。anyhow の関数では `?` で変換する | `wasmtime-internal-core-51.0.0/src/error/error.rs:425` |

## 動かして確かめたこと（probe_preempt）

条件: tokio multi-thread のワーカー 2 本、ゲスト 8 本（ゲスト 1 本 = Store 1 個 = tokio タスク 1 個）、1ms ごとに epoch を進める、500ms 走らせる。ゲストはホスト関数を呼ばず、共有メモリの自分の欄を atomic に加算し続ける。

- shared memory を import した `Store` を `tokio::spawn` に渡せる（`Send` を満たす）
- 1 つの Module から 8 個の Store / Instance を作り、同じ SharedMemory を共有できる。ホストからの atomic 書き込み（停止フラグ）もゲストに見える
- ホスト関数を呼ばない無限ループでも、epoch の `Yield` で 8 本すべてが進む（＝プリエンプションが効く）
- **ゲストはワーカー間を移らなかった**（各ゲストが見た OS スレッドは 1 本だけ）。ワーカー A に 6 本、B に 2 本と偏ったまま最後まで変わらず、B の 2 本は A の 6 本の約 3 倍進んだ

```
guest 0..4: iterations≈7.6M  yields≈73
guest 5,6 : iterations≈22M   yields≈213
guest 7   : iterations≈6.3M  yields=61
```

## グローバルキューに戻すと偏りが消える（probe_balance）

`UpdateDeadline::Yield` は同じワーカーに戻る。tokio はワーカーが暇にならないと work stealing しないので、全ワーカーが忙しいと偏りが固定される。Go はプリエンプトしたゴルーチンをグローバルの実行キューに入れて均している（`runtime/proc.go` の `gopreempt_m` → `goschedImpl` → `globrunqput`）。

同じことを tokio でやるには、`YieldCustom` に「最初の poll で waker を専用スレッド（ワーカー以外）に送って Pending を返す」Future を渡す。tokio はワーカー以外から wake されたタスクを inject queue（グローバルキュー）に入れる。

条件は probe_preempt と同じ（ワーカー 2 本、ゲスト 8 本、500ms）で、5 回ずつ。

| 方式 | 偏り（最大/最小） | ワーカーを移った回数 | 全体の処理量 |
| --- | --- | --- | --- |
| local（`Yield`） | 1.80〜3.58 | 0 | 89.3〜89.5M |
| global（`YieldCustom` ＋専用スレッドで wake） | 1.12〜1.30 | 233〜272 | 89.2〜91.1M |

1ms ごとの切り替えなら、専用スレッドを経由するコストは処理量に表れない。切り替えをもっと細かくしたときのコストは未計測。

## `memory.atomic.wait` はワーカーごと止まる（probe_atomic_wait）

ワーカー 1 本、ゲスト 2 本。ゲスト 1 が 300ms の `memory.atomic.wait32` をすると、そのあいだ同じワーカーのゲスト 0 は約 250ms 完全に止まった（ゲスト 0 の進み: 基準 150.6M → 60.0M）。wait は epoch でも割り込めない。

wasi-libc の pthread mutex（スレッドセーフな malloc が使う）は `atomic.wait` を使うので、そのままではワーカーを止める。ゲストのロックは、wait の代わりにホスト関数（park / yield）を呼ぶ形にする必要がある。

## 残っている課題

- 手元に wasm32 のターゲットと wasm-tools が無い。C / Rust のゲストに進む前に `rustup target add wasm32-wasip1-threads` などが要る
- 専用スレッドを経由する wake のコストを、切り替えの間隔を縮めて測る
