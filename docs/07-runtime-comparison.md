# ほかのランタイムとの比較（2026-11-30）

同じ wasi-threads のゲストを、ネイティブ（同じソースを macOS 向けにビルド）、wasmtime 46.0.3（wasi-threads を公式にサポートした最後の版。wasm のスレッド 1 本 = OS スレッド 1 本）、greent で動かした。時間はゲスト自身が測った値で、モジュールのコンパイルと起動は含まない。3 つを 1 回ずつ交互に 5 回走らせた中央値（`scripts/compare-runtimes.py`）。Apple M5 Pro、ただし計測中の load average は 15〜28 と高かった。

wasmtime 46 と greent は、同じ Cranelift で wasm をコンパイルする。違うのはスレッドの作り方とスケジューラだけ。

| 負荷 | ネイティブ | wasmtime 46（1:1） | greent 6 ワーカー | greent 16 ワーカー |
| --- | --- | --- | --- | --- |
| Mandelbrot 1600x1200、8 スレッド | 201ms | 204ms | 489ms | 367ms |
| pingpong 100 組 × 1,000 往復 | 304〜381ms | 794〜809ms | 4.3ms | 4.4ms |
| spawn 2,000 本 | 29ms | 45〜46ms | 10.6ms | 11.4ms |
| spawn 10,000 本 | 356〜370ms | 219〜229ms | 48.7ms | 48.3ms |
| timeouts 50 組 × 200 回（200µs のタイムアウトが 100 回続くので約 20ms が下限） | 32.6ms | 77.9ms | 25.0ms | — |

- 待ちとスレッドの立ち上げが多い負荷では、greent が wasmtime（1:1）より 3〜180 倍速い。OS スレッドの切り替えとカーネルの futex を通らないため
- 計算だけの Mandelbrot では greent が 1.8〜2.4 倍遅い。原因は次の節

## 計算が遅い原因は epoch interruption（以前の説明の訂正）

`05` の後に Mandelbrot のデモを足したとき、「1 スレッドでネイティブより 1.86 倍遅いのは Cranelift と LLVM の差」と書いた（コミット `0b9e491` のメッセージ）。これは誤りだった。同じ Cranelift の wasmtime 46 はネイティブと同じ速さで計算する。

greent はプリエンプションのために `Config::epoch_interruption(true)` を使っている。これを有効にすると、Cranelift はすべてのループの頭と関数の入口に、期限との比較と分岐を入れる。Mandelbrot の内側のループは数命令しかないので、その分の負担が大きい。

| 実行（Mandelbrot、1 スレッド、3 回） | 描画時間 |
| --- | --- |
| ネイティブ | 1.58s |
| wasmtime 46 | 1.60〜1.61s |
| greent、epoch あり（既定） | 2.91〜2.96s |
| greent、epoch なし（`GREENT_EPOCH=false`） | 1.56〜1.61s |

epoch を切ると計算は wasmtime と同じ速さになるが、計算だけを続けるスレッドに割り込めなくなる（そのワーカーのほかのスレッドが待たされる）。

wasmtime では、この確認を安くする PR が進んでいる: [#12990 MMU-based epoch interruption](https://github.com/bytecodealliance/wasmtime/pull/12990)（[#1749](https://github.com/bytecodealliance/wasmtime/issues/1749) の実装）。ループの頭の確認を「特別なページを 1 回読む」だけにし、割り込みたいときはそのページを読めなくしてシグナルハンドラで切り替える。PR の計測では SpiderMonkey で負担が 14.4% → 2.8%。greent の Mandelbrot のような短いループでは今の方式の負担は 85% で、PR に足せる「最悪に近い場合」のデータになる。

## 比べていないもの

WAMR（iwasm、wasi-threads 対応）は、ビルドに必要な手順（venv に cmake を入れ、ソースを取ってきてビルド）が自動の安全確認で止められたので比べていない。この Mac で手軽に使える WAMR はインタプリタなので、計算の速さでは大きく差が付く。

## 割り込みなしのモードと、#12990 の MMU 方式（同じ日の続き）

### wasmtime が速いのは epoch を使っていないから

wasmtime 46 の CLI が Mandelbrot でネイティブと同じ速さなのは、既定で epoch interruption を有効にしていないから（#12990 とは関係ない）。PR #12990 のブランチ（wasmtime 50.0.0-dev）の CLI で、スレッドなしの Mandelbrot（`wasm32-wasip1`、`THREADS=0`）を比べると、epoch を有効にした wasmtime でも greent と同じだけ遅くなる。

| 実行（macOS、1 スレッド） | 描画時間 |
| --- | --- |
| 確認なし | 1.51〜1.56s |
| `-W epoch-interruption=y,timeout=600s` | 2.79〜2.84s（+83%） |

### 割り込みなしのモード（`GREENT_EPOCH=false`）

| 実行（Mandelbrot、8 スレッド、8 コア） | 描画時間 |
| --- | --- |
| ネイティブ | 219ms |
| wasmtime 46（1:1） | 236ms |
| greent 8 ワーカー、割り込みあり | 455ms |
| greent 8 ワーカー、割り込みなし | 225ms |

代わりに、計算だけを続けるスレッドに割り込めなくなる。ワーカー 1 本で、計算だけのスレッド（1e9 回のループ）と pingpong の組（1,000 往復）を同時に走らせる（`stress starve`）と:

| 実行 | pingpong が終わるまで |
| --- | --- |
| greent、割り込みあり | 1.3〜1.5ms |
| greent、割り込みなし | 127〜131ms（計算のスレッドが終わるまで待たされる） |
| wasmtime 46（1:1、OS が割り込む） | 5.7ms |

### #12990 の MMU 方式

MMU 方式は Linux（x86_64 / aarch64）専用で、macOS では `MMU interruption is supported only on x86_64 and aarch64 linux` で失敗する。Docker の Linux arm64 コンテナの中で PR をビルドして測った（`scripts/mmu/bench-in-linux.sh`）。

| 方式（Linux arm64 コンテナ、1 スレッド、3 回） | 描画時間 |
| --- | --- |
| 確認なし | 1.58〜1.60s |
| epoch 方式 | 2.88〜2.92s（+83%） |
| MMU 方式 | 1.59〜1.62s（+1% 未満） |

短いループで epoch 方式の負担は 83%、MMU 方式では 1% 未満。greent に取り込めば、割り込みを保ったまま計算も wasmtime 並みにできる見込み。ただし MMU 方式は Linux だけで、PR は wasmtime 50.0.0-dev が土台（greent は 51.0.0 に Cranelift 以外のパッチを当てている）。
