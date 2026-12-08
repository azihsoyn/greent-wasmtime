# zstd の差の内訳と prefetch（2026-12-04）

## 目的

LLVM でコンパイルしても、zstd `-T1` はネイティブの 1.5〜1.7 倍のサイクル数がかかっていた（docs/12 の「CI のランナーで」）。命令数の比（1.16〜1.29 倍）よりずっと大きい。どこでサイクル数が増えているかを調べた。

## 測り方

`scripts/profile-ci.py` を GitHub のランナーで動かす（`.github/workflows/bench-llvm.yml` を `mode: profile` で手で回す）。

- `perf stat` で、キャッシュのミスや分岐の予測ミスの数を版ごとに数える。
- `perf record` で、関数ごとのサイクル数と命令数を取る。greent の関数名は perf map から引く。
  - `--features perf-map` を付けてビルドし、`GREENT_PERF_MAP=true` で動かすと、greent が `/tmp/perf-<pid>.map` を書く（Wasmtime の `ProfilingStrategy::PerfMap`）。LLVM でコンパイルした関数も名前付きで載る。
- ネイティブは、wasm では使えないものを外した版も作って比べる。prefetch を外した版（`-DNO_PREFETCH`）、SIMD を外した版（`-DZSTD_NO_INTRINSICS`）、両方外した版。
- プロファイル、perf map、コンパイルしたコードは artifact に残す。

ランナーの CPU は回すたびに変わる。x86_64 では性能カウンタを使えない CPU（Xeon 8370C、EPYC 9V74）に当たることがあり、そのときはプロファイルを取れない。

## 差の内訳

Neoverse N2 で、zstd `-T1`（1 回ずつ）:

| | サイクル数 | 命令数 | L1 データキャッシュのミス |
| --- | --- | --- | --- |
| ネイティブ | 3.22G | 7.44G | 44M |
| ネイティブ、prefetch なし | 4.35G（1.35 倍） | 6.84G | 123M |
| ネイティブ、SIMD なし | 3.38G（1.05 倍） | 7.89G | 44M |
| ネイティブ、両方なし | 4.60G（1.43 倍） | 7.29G | 124M |
| greent Cranelift | 5.73G（1.78 倍） | 10.73G | 125M |
| greent LLVM | 5.11G（1.59 倍） | 8.64G | 124M |

- どの版も、サイクル数の 93〜96% が `ZSTD_RowFindBestMatch_noDict_5_6` に入る。
- ネイティブから prefetch を外すだけで、L1 のミスが wasm 版と同じ数になり、1.35 倍遅くなる。zstd はハッシュ表の行を `PREFETCH_L1`（`__builtin_prefetch`）で先読みする。wasm には先読みの命令がないので、clang は wasm に変換するときにこれを捨てる。
- SIMD の分は 5% だけだった。
- ネイティブと LLVM の差 1.89G サイクルのうち、約 73%（1.38G）は prefetch と SIMD が使えない分で、コード生成の差は約 27%（0.51G）だった。

## greent.prefetch

ゲストがインポートできる先読みのヒント `greent.prefetch`（`(i32) -> ()`）を足した。

このインポートは greent 独自の拡張で、WebAssembly にも WASI にも無い。WebAssembly には先読みの命令が無い。[WebAssembly/design#1364](https://github.com/WebAssembly/design/issues/1364) で 2020 年に求められたが、今も open のままで提案になっていない。`greent.prefetch` をインポートするゲストは、ほかのランタイムでは、埋め込む側がこのインポートを定義したときだけインスタンス化できる。

- ゲスト: `guests/include/greent-prefetch.h` を `-include` で読ませると、`__builtin_prefetch` がこのインポートの呼び出しになる。ゲストのソースは変えなくてよい。zstd は `guests/zstd/build.sh` が `out/zstd-prefetch.wasm` も作る。
- LLVM（`crates/greent-llvm`）: 直接の呼び出しを、線形メモリの基底 + アドレスへの `llvm.prefetch`（読み込み、最も高い局所性）1 個にする。arm64 では `prfm pldl1keep, [x19, w2, uxtw]` の 1 命令になる。
- Cranelift: 直接の呼び出しを、LLVM と同じ先読みの `prefetch` 命令にする（下の「Cranelift での先読み」。2026-12-08 までは何も出していなかった）。インポートが `greent.prefetch` かどうかは `Module::is_greent_prefetch`（`patches/wasmtime-greent-prefetch.patch`）で見る。
- ホスト: 何もしない関数を定義する。`call_indirect` や `ref.func` から呼ばれたときだけ使われる。
- ほかのランタイム: 埋め込む側が、何もしない関数としてこのインポートを定義する必要がある。`wasmtime run` などの CLI は、そのままではモジュールを受け付けない。

### なぜ安全か

- 先読みの命令（arm64 の `prfm`、x86_64 の `prefetcht0`）は、どのアドレスでも例外を起こさない。割り当てられていないアドレスでも同じ。レジスタもメモリも変えず、キャッシュに載るかどうかが変わるだけである。そのため、アドレスの範囲は検査しない。
- アドレスは基底 + 32 ビットの符号なし整数なので、基底から 4GiB の範囲に収まる。
- `guests/wat/prefetch.wat` で、メモリの中のアドレスと、範囲外のアドレス（`0x7fffffff`、`-1`）で、直接と表を通して呼び、落ちないことと、前後の値が壊れないことを確かめる（`scripts/check.sh`）。

## 結果

7 回の中央値（`scripts/bench-ci.py`）。zstd `-T1`、ネイティブとのサイクル数の比:

| | x86_64（Xeon 6975P-C） | arm64（Neoverse N2） |
| --- | --- | --- |
| Cranelift | 1.85 倍 | 1.68 倍 |
| LLVM | 1.70 倍 | 1.54 倍 |
| LLVM、prefetch あり | 1.38 倍 | 1.17 倍 |

- 時間の比は、x86_64 で 1.65 倍から 1.35 倍、arm64 で 1.53 倍から 1.18 倍になった。`-T8` でも同じくらい縮む。
- L1 データキャッシュのミスは、ネイティブと同じ数（42M）まで減った。
- 命令数は、prefetch の分だけ増える（arm64 で 8.64G → 9.28G、x86_64 で 9.52G → 10.31G）。ネイティブでも prefetch を外すと 0.6G 減る。
- `scripts/check.sh` は、Apple M5 Pro で既定と `GREENT_LLVM=true` の両方とも 176 件通った。

## x86_64 に残る差（2026-12-04 に追加）

x86_64 では、prefetch を入れても命令数がネイティブの 1.40 倍ある（arm64 では 1.25 倍）。理由を調べた。

- SIMD ではない。x86_64 で SIMD を外したネイティブ（7.67G 命令、2.53G サイクル）と比べても、LLVM は命令数 1.34 倍、サイクル数 1.33 倍になる。arm64 で同じように比べると 1.18 倍と 1.11 倍。
- arm64 では、ホットな関数の 3 つのループ（候補を集める、候補の先頭 4 バイトを比べる、ハッシュ表を更新する）の命令数が、ネイティブとほぼ同じだった（18 と 19、12 と 14、34 と 38）。`profile-ci.py` が命令ごとの割合を出す。
- x86_64 では、同じループが gcc の 9 命令に対して 15 命令、27 命令に対して 37 命令になる。増えるのは次の 2 つ。
  - アドレスの計算。ネイティブは `movl (%r11,%rdx,4)` や `cmpl -0x3(%rax,%rdi)` のように 1 つのアドレス指定にまとめる。wasm のアドレスは 32 ビットで一周するので、`leal` で 32 ビットの足し算をしてから基底に足す必要がある。arm64 は 64 ビットへの拡張をアドレス指定の中で行える（`[x8, w9, uxtw]`）ので差が小さい。
  - ループの中でのスタックからの読み戻し。生きている値が多いことによる。
- 試したが効かなかったもの（どれも測るための実験で、取り込んでいない）:
  - フレームポインタと r15 を LLVM に使わせる: zstd のサイクル数は ±2%。
  - レジスタ割り当ての設定（`-regalloc=pbqp`、`-split-spill-mode=speed` など）: 良くならなかった。
  - すべてのロードに付けている `llvm.fake.use` を外す（ロードを `cmp` にまとめられるようになる）: zstd は変わらず、QuickJS で約 1%。結果を捨てるロードのトラップを守れなくなるので採らない。
- 32 ビットの足し算を 64 ビットのアドレス指定にまとめると、ポインタから引く計算（wasm では一周する足し算になる）を含む正しいプログラムの結果が変わる。結果が変わらないと言えるのは負の定数を足す場合だけで、ホットなループで 1 命令ほどしか減らない。

x86_64 に残る差の大半は wasm32 のアドレスの決まりから来ていて、コンパイラ側で安全に縮められる部分は小さい。

## Cranelift での先読み（2026-12-08）

`patches/wasmtime-cranelift-prefetch.patch` で、Cranelift の IR に `prefetch` 命令を足した。`prefetch flags, p, offset` は、トラップしないヒント。

- aarch64: `prfm pldl1keep`（64 ビットの `ldr`/`ldur` の符号化で opc = 0b10）。`[x1, w0, uxtw]` などロードと同じアドレス指定がすべて使える。
- x86_64: `prefetcht0`（`0F 18 /1`）。アセンブラに、メモリのオペランドだけを取る形を足した。
- riscv64、s390x、Pulley: 何も出さない。
- インタプリタは読み飛ばす。ロードのアドレスを探す解析も読み飛ばす（ロードと同じ形式だが結果がない）。
- Wasmtime は `greent.prefetch` の直接の呼び出しを、メモリ 0 の先頭にゼロ拡張したアドレスを足した位置の `prefetch` にする。LLVM と同じく範囲の検査はしない。先頭に 32 ビットのアドレスを足しても先頭から 4 GiB 以内に収まり、先読みはどのアドレスでも例外を起こさないため。
- filetest（`isa/{aarch64,x64,riscv64,s390x}/prefetch.clif`、`runtests/prefetch.clif`）で、符号化を Capstone で確かめ、0、-1、割り当てのないアドレスで先読みを実行する。

zstd のレベル 12 で Wasmtime の Rust ソース（約 120 MB）を圧縮。Apple M5 Pro、交互に 9 回の中央値、ネイティブに対する時間の比:

| | `-T1` | `-T8` |
| --- | --- | --- |
| Cranelift | 1.42 倍 | 1.54 倍 |
| Cranelift で先読みあり | 1.30 倍 | 1.29 倍 |
| LLVM | 1.26 倍 | 1.39 倍 |
| LLVM で先読みあり | 1.18 倍 | 1.19 倍 |

先読みありの Cranelift の `-T8` は、先読みなしの LLVM より速い。

Cranelift の命令そのものは greent に依存しない。[bytecodealliance/wasmtime#13075](https://github.com/bytecodealliance/wasmtime/issues/13075) で Cranelift への先読みの命令が求められていて、メンテナが PR を歓迎すると答えている。greent に固有なのは、`greent.prefetch` をこの命令に変える部分だけ。

## 残り

- prefetch を使うゲストは、`greent-prefetch.h` を付けてビルドし直す必要がある。
