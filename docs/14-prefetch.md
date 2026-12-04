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

- ゲスト: `guests/include/greent-prefetch.h` を `-include` で読ませると、`__builtin_prefetch` がこのインポートの呼び出しになる。ゲストのソースは変えなくてよい。zstd は `guests/zstd/build.sh` が `out/zstd-prefetch.wasm` も作る。
- LLVM（`crates/greent-llvm`）: 直接の呼び出しを、線形メモリの基底 + アドレスへの `llvm.prefetch`（読み込み、最も高い局所性）1 個にする。arm64 では `prfm pldl1keep, [x19, w2, uxtw]` の 1 命令になる。
- Cranelift（`patches/wasmtime-greent-prefetch.patch`）: Cranelift には先読みの命令がないので、直接の呼び出しを何も出さないようにする。インポートが `greent.prefetch` かどうかは `Module::is_greent_prefetch` で見る。
- ホスト: 何もしない関数を定義する。`call_indirect` や `ref.func` から呼ばれたときだけ使われる。
- ほかのランタイムでは、何もしない関数をこのインポートに渡せば動く。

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

## 残り

- x86_64 では、命令数がネイティブの 1.40 倍ある（arm64 では 1.25 倍）。`ZSTD_RowFindBestMatch` の機械語をネイティブと比べる。
- prefetch を使うゲストは、`greent-prefetch.h` を付けてビルドし直す必要がある。
