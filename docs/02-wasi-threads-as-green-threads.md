# wasi-threads をグリーンスレッドの土台にする（2026-11-30）

## 方針

最初のメモでは「ゲスト向け ABI（spawn / yield / chan_send / chan_recv / sleep）を自前で定義し、シャドウスタックと `__tls_base` を自分で切り替える」としていた。代わりに wasi-threads の仕組みにそのまま乗る。

- スレッド 1 本 = Store 1 個 + Instance 1 個 = tokio タスク 1 個。全 Instance が同じ SharedMemory を import する
- `__stack_pointer` と `__tls_base` は Instance ごとの global なので、スレッドごとに別々になる。スタックと TLS の確保は wasi-libc の `pthread_create` が行い、`wasi_thread_start` が global に設定する。自前で切り替える必要は無い
- `memory.atomic.wait32/64` と `notify` はロード時に書き換え、ホスト関数 `mnwasm.wait32 / wait64 / notify` の呼び出しにする（`src/rewrite.rs`）。待つスレッドはワーカーを止めず、Future として park する（`src/parker.rs`）
- その結果、ゲストの `std::thread` / `Mutex` / `mpsc` / `join` が書き換えずに動く。独自 ABI の spawn は `wasi.thread-spawn`、chan は std の mpsc、yield は `sched_yield` が担う
- プリエンプトしたスレッドは tokio の inject queue（グローバルキュー）に戻す（`src/sched.rs`、`01-wasmtime-status.md` の probe_balance）

### 書き換えの中身

- import を 3 個足すので、定義済みの関数の番号は 3 ずれる。`wasm_encoder::reencode::Reencode` の `function_index` で振り直す（call / export / element / start / 名前セクションのすべてに効く）
- アドレスのオペランドはスタックの一番下にあり、memarg の offset を足せない。offset を最後の引数（i32 の定数）として積み、ホスト側で足す
- 値の比較と待ち行列への登録を、notify と同じロックの中で行う。ゲストが値を書き換えてから notify するので、取りこぼさない

### 実装した wasi p1

`args_get` / `args_sizes_get` / `environ_get` / `environ_sizes_get`（空）/ `clock_time_get` / `fd_write`（stdout・stderr）/ `proc_exit` / `sched_yield`。Rust の std スレッドを使うプログラムが要求するのはこれだけだった。どのスレッドの trap や `proc_exit` でもプロセス全体が終わる（wasi-threads の仕様どおり）。`_start` が返ったら、ほかのスレッドが走っていても終わる。

## 計測（Apple M5 Pro 18 コア、`scripts/run.sh`、ゲストのスタックは 64KiB）

ゲストは `guests/stress`。比較の「ネイティブ」は同じプログラムを macOS ネイティブでビルドしたもの（OS スレッドを 1:1 で使う）。

### spawn N（N 本立てて Mutex を 1 回ずつ取り、join）

| N | ワーカー 1 | ワーカー 8 | ネイティブ |
| --- | --- | --- | --- |
| 1,000 | 21ms | 9ms | — |
| 10,000 | 170ms | 74ms | 366ms |

10,000 本のとき最大 RSS は約 350MB。全スレッドが同時に生きているわけではないので、1 本あたりのメモリはまだ測れていない。

### pingpong（100 組が容量 0 の channel で 1,000 往復。park 約 20 万回）

| ワーカー | 1 | 2 | 4 | 8 | ネイティブ |
| --- | --- | --- | --- | --- | --- |
| 経過時間 | 85ms | 117ms | 176ms | 332ms | 285ms |

park と notify の数はすべて一致した（取りこぼし無し）。ワーカー 1 本ならネイティブの 3 倍以上速いが、**ワーカーを増やすほど遅くなる**。

### cpu（64 本が計算だけを 5,000 万回ずつ）

| ワーカー | 1 | 2 | 4 | 8 | 16 |
| --- | --- | --- | --- | --- | --- |
| 経過時間 | 386ms | 192ms | 98ms | 51ms | 27ms |

ワーカーの数にほぼ比例して速くなる（16 本で 14 倍）。ネイティブ（190ms）とは比べられない。wasm 版は 1 コアで 3.2G 回を 386ms で回していて、前の結果に依存する掛け算の連鎖としては速すぎるので、LLVM がループを変形したとみられる。

## 次に調べること

1. **pingpong がワーカーを増やすほど遅くなる原因**。候補は (a) Parker の単一 Mutex の取り合い (b) notify で起きたタスクを暇なワーカーが盗みに来るときの、OS スレッドを起こすコスト（tokio は暇なワーカーがいるとタスクを積むたびに起こす）(c) ワーカーをまたいだキャッシュの移動。Go も同じ問題を抱えていて、起こしたゴルーチンを今の P の `runnext` に置き、spinning する M の数を絞って和らげている
2. 全スレッドが同時に生きている状態での 1 本あたりのメモリ（ホスト側: Store + Instance + ファイバーのスタック、ゲスト側: スタック + TLS）。ファイバーのスタックの既定は `Config::async_stack_size`
3. 共有メモリの上限（このゲストは 16,384 ページ = 1GiB）に、ゲストのスタックの合計が収まる必要がある。64KiB なら約 1 万 6 千本が上限
