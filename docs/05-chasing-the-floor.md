# 限界まで速くする（2026-11-30）

`04` の時点（tokio + wasmtime 51 そのまま）から、wasmtime の上で削れるところを削った。計測は Apple M5 Pro。この回はほかのプロセス（仮想マシン、ウイルス対策ソフトのスキャンなど）で load average が 5〜12 あったので、比べる 2 つは必ず同じ回の中で交互に測った（`scripts/bench.py --bin A --bin B`）。

## 結果（この回の最初と最後、同じ回の中で 9 回の中央値）

| 負荷 | ワーカー | 最初 | 最後 |
| --- | --- | --- | --- |
| WAT pingpong（park 約 20 万回） | 1 | 68.9ms | 34.0ms |
| | 4 | 15.6ms | 9.4ms |
| | 16 | 6.5ms | 6.2ms |
| std pingpong | 1 | 76.2ms | 44.0ms |
| | 16 | 9.7ms | 6.7ms |
| spawn 1 万本（全部立ててから join） | 1 | 146ms | 90ms |
| | 16 | 83ms | 47ms |
| spawnloop（1,000 本立てて join を 50 回） | 1 | 353ms | 31ms（1 本 0.6µs） |

## 効いたもの（効いた順）

| 変更 | 効果 | 場所 |
| --- | --- | --- |
| 終わったスレッドの Store + Instance を次の spawn で使い回す | spawnloop 約 11 倍。wasi-threads のモジュールではスレッドごとの状態は `__stack_pointer` / `__tls_base` だけで、どちらも `wasi_thread_start` が設定し直すので安全 | `src/runtime.rs` |
| ファイバーのスタックを OS に返さず使い回す（`Config::with_host_stack`） | spawn 1 万本 167 → 58ms。毎回の mmap / mprotect / munmap がほぼ半分を占めていた | `src/stack_cache.rs` |
| tokio をやめて Go 型のスケジューラにする（runnext、FIFO のローカルキュー、グローバルキュー、spin しているワーカーがいれば起こさない） | park 1 回 約 17% 減（ワーカー 1 本） | `src/executor.rs` |
| wasmtime に `Caller::block_on_poll` を足し、wait を同期のホスト関数にする（async のホスト関数は呼ぶたびに Future を Box に 2 回包む） | ワーカー 1 本で約 15% 減 | `patches/wasmtime-main-block-on-poll.patch` |
| park の表のロックを `parking_lot` に | ワーカー 16 本で約 20% 減 | `src/parker.rs` |
| 起こすための channel を作らず、スレッドごとの札（128 バイトに揃えた）を使い回す | 数 % | `src/parker.rs` |
| 借用の waker（参照カウントに触らない） | 数 % | `src/executor.rs` |
| WAT のベンチマークの番の値を 128 バイト間隔に（4 バイト間隔で 30 組が同じキャッシュラインを取り合っていた） | ベンチマークの直し。16 本の数字が 9.0 → 6.4ms | `guests/wat/pingpong.wat` |

## 効かなかったもの

| 試したこと | 結果 |
| --- | --- |
| wasmtime の pooling allocator | spawn が遅くなった（100 → 218ms）。macOS では返した枠を mmap で上書きして捨て、使うときにページフォールトする |
| wasmtime の設定（バックトレース、巻き戻し情報、スタックの大きさ、`concurrency_support`） | どれもノイズの範囲 |
| ファイバーの切り替えの最後の `ret` を `br x30` に（CPU の戻り先予測の外れを避けるつもり） | 変わらず |
| tokio の `global_queue_interval` | 変わらず。LIFO slot を切ると大きく遅くなる |

## park 1 回の床

ワーカー 1 本で park 1 回 約 170〜180ns。組の数を 1 にしても（スレッド 2 本、全部キャッシュに載る）約 200ns → 今は 170ns 前後で、メモリではなく処理の値段。内訳（`sample`、その関数自身の時間）:

| 分類 | 割合 |
| --- | --- |
| ファイバーの切り替え（`wasmtime_fiber_switch` ほか） | 約 39% |
| wasmtime の枠組み（`catch_unwind_and_record_trap`、`BlockingContext`、`resume_fiber`、TLS の出し入れ） | 約 30% |
| greent（Parker、スケジューラ、ホスト関数） | 約 25% |
| wasm のコード本体 | 約 3% |
| malloc / free | 約 0% |

park 1 回では必ずファイバーの切り替えが 2 回起きる（待つスレッド → ワーカーのスタック → 起こされたスレッド）。これを 1 回にするには、待つスレッドのファイバーから起こされたスレッドのファイバーへ直接飛ぶ必要がある。wasmtime はファイバーを再開するたびにワーカー側のスタックで Store ごとの状態をスレッドローカルに出し入れしていて（`resume_fiber` の `Restore`）、直接飛ぶとこの出し入れと async の Future のモデルの両方が崩れる。wasmtime の上ではここが実質的な限界。

## この先の選択肢

1. wasmtime を深く fork して、ファイバーどうしの直接の切り替えを作る（park の 3〜4 割が対象。作り直す範囲が広く、壊れやすい）
2. wasmtime をやめて自前の実行系にする（park は数十 ns にできるが、JIT を書かない限り計算は遅くなる）
3. Linux で測る（macOS 固有の値段: pthread mutex、mmap の挙動、malloc。Docker の Linux で比べられる）


## 空のワーカーを起こすのを遅らせる（2026-12-13）

タスクを起こしたり新しく作ったりすると、そのタスクは今のワーカーの `runnext` に入り、眠っているワーカーを 1 本起こしていた（Go の `ready` と `newproc` の `wakep` と同じ）。起こされたワーカーは、空いているワーカーが盗めるようにするためのもの。しかし、作ったスレッドをすぐ join する（Ayu の HTTP サーバーはリクエストごとにこうする）・通知してすぐ終わる、という場合は、今のスレッドがすぐ止まり、同じワーカーが `runnext` のタスクを走らせる。起こされたワーカーは仕事を見つけられずにまた眠る。

空の `runnext` に入れるときは起こさないようにした（眠っているワーカーがいて、探している途中のワーカーがいないときだけ。全員が仕事中なら、起こす相手がいないので前のままにする）。同じワーカーに続けて仕事が来れば（`runnext` が埋まっていれば）今までどおり起こす。今のスレッドが 5 µs より長く走り続けた場合（子を 1 本作って自分も計算してから join する、など）は、そのワーカーは次の 64 回をすぐ起こす。それでも待っているタスクは、ティッカーが次の tick で眠っているワーカーを起こして渡す（`Executor::defer_wakes` と `tick`。ティッカーの無い使い方では遅らせない）。`GREENT_LAZY_WAKE=false` で前のとおり毎回起こす。

Apple M5 Pro、ワーカー 4 本:

| 測ったもの | 前 | 後 |
| --- | --- | --- |
| 作ってすぐ join（1 回） | 590〜605 ns | 402〜409 ns |
| 50 µs 眠ってから作って join を 5 万回: 起こした回数 | 約 50,000 | 260〜520 |
| 同じ: CPU 時間 | 0.81〜1.15 秒 | 0.61〜0.72 秒 |
| 子を作り、自分も計算してから join（1 回） | 11.2〜11.7 µs | 11.4〜11.7 µs |
| cbench pingpong 100 1000 / mandel 8 本 | 4.0〜4.6 / 50〜51 ms | 3.6〜4.3 / 50〜52 ms |
| QuickJS の Worker 1,000 個の起動 | 35.6〜47.2 ms | 33.5〜35.6 ms |

5 µs の判定を入れる前は、子を作って計算してから join する形が直列になり 11.6 → 20.8 µs だった。
