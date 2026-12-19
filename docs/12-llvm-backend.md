# wasm 関数を LLVM でコンパイルする（2026-12-03）

## 目的

計算の速さで、ネイティブとの残りの差のうち、コンパイラが原因の分を取る。

## 差の内訳

zstd 1.5.7 を 1 スレッドで動かし、時間を 3 通りで比べた。

- 入力: 8MiB のソースを 8 回、レベル 12 で圧縮する小さなハーネス。WASI は `fd_write` などだけを使う。
- 環境: Apple M5 Pro。15 回ずつ交互に測った中央値。
- 2 行目と 3 行目は同じ `.wasm`。

| | 時間 | 前の行との差 |
| --- | --- | --- |
| ネイティブ（clang `-O2`、SIMD の intrinsics なし） | 470ms | |
| 同じ wasm を wasm2c で C にし、clang `-O2` でコンパイル（LLVM） | 638ms | +36% |
| 同じ wasm を greent（Cranelift）で | 720ms | +13% |

- **+36% は wasm32 そのものの分**で、コンパイラを変えても残る。
  - `size_t` が 32 ビットなので、zstd は一致の長さを 4 バイトずつ数える（ネイティブは 8 バイトずつ）。
  - zstd が使える SIMD が無い。
  - アクセスのたびに線形メモリの先頭を足す。
  - wasm2c もガードページを使うので、境界検査はどちらにも無い。
- **+13% は Cranelift の分**。
  - greent の仕組み（epoch の検査、信号での割り込み、共有 Instance）は効いていない。外しても差はノイズの範囲だった。
  - 時間はほぼ全部ユーザーの CPU 時間で、wasm の時間の 84% が `ZSTD_RowFindBestMatch_noDict_5_6` だった。

## Cranelift を直す試み（採らなかった）

その関数を、LLVM（wasm2c 経由）と Cranelift の逆アセンブルで比べた。Cranelift だけに次のものがあった:

- ループの中での 64 ビット定数の作り直し
- 32 ビットの値のゼロ拡張し直し（`mov w9, w9`）
- 1 周に 2 回の分岐
- ループの中でのスタックへの出し入れ

2 つ直して、命令数（`/usr/bin/time -l` の instructions retired）と時間を測った。

| 変更 | 命令数 | 時間 |
| --- | --- | --- |
| 1 命令で作れない定数をループの外に置く | ほぼ同じ | 2% 遅い |
| 即値との足し算を使う所ごとに作り直すのをやめる | 4.5% 減 | 8% 遅い |

どちらも元に戻した。

- 命令ごとのサンプル数を見ると、時間の大半は、候補の番号を読む `ldr` と候補のデータを読む `ldr` の直後に付いていた。つまりキャッシュミスを待っている。
- 定数をループの外に置くと、その分レジスタが埋まって、別の値がスタックに出る。
- 残りの差は、ループの形とレジスタの割り当てから来ている。たとえば、wasm は終わりの判定に「1 足す前の値」を使うので、古い値と新しい値を同じレジスタにまとめられない。LLVM は判定の式を書き換えてこれを避けている。
- これを Cranelift で直すには、ループを変形する仕組みと regalloc2 に手を入れることになる。

## LLVM でコンパイルする仕組み

### Wasmtime 側（`patches/wasmtime-external-compiler.patch`）

- `ExternalFunctionCompiler` トレイトを足した（wasmtime-environ）。
  - 定義された wasm 関数の中身を受け取り、`ExternalCode` か `None` を返す。
  - `ExternalCode` は、機械語、`bl` の位置と呼び先、トラップする命令の位置と種類。
  - `Config::external_function_compiler` で渡す。
- Cranelift のコンパイラは、関数本体を検証してから、まず外部のコンパイラに渡す。
  - 検証には、元の検証器の資源を借りて使う。外部のコンパイラが断ったときは、Cranelift が元の検証器で翻訳する。
  - 外部のコンパイラは、検証に通った本体しか見ない（最初は検証を後に回していて、wast の不正な wasm で翻訳が panic した）。
  - `ExternalCode` が返ったら、`MachBufferFinalized::from_external` で Cranelift の `CompiledFunction` に包む。
  - リンク、トラップの表、関数の範囲（信号での割り込みが使う）は、Cranelift の関数と同じ扱いになる。
  - インライン化の対象にはしない。
- 外部のコンパイラを使うときは、wasm 関数の呼び出し規約を、Cranelift 独自の `Tail` から `SystemV`（aarch64 では AAPCS）に替える（`Tunables::external_wasm_abi`）。
  - LLVM のコードと Cranelift のコード（ほかの関数、トランポリン、builtin）が、互いに呼び合えるようにするためだ。
- `SystemV` の `try_call` で、例外の経路では全レジスタを壊れたものとして扱う（aarch64 と x86_64 の `get_regs_clobbered_by_call`）。
  - Wasmtime はトラップのとき、wasm のフレームを飛ばしてエントリのトランポリンに戻り、callee-saved レジスタを戻さない。
  - `Tail` ではこれが前提になっていた。`SystemV` に替えたままにすると、トラップの後でホストの Rust コードが壊れた x19 などを使って落ちた（`scripts/check.sh` の trap report）。
- Cranelift の `SystemV` には、`Tail` にしかない機能がある。
  - 末尾呼び出し（`return_call` など）と stack switching が無い（x86_64 の stack switching は i128 の引数で panic する）。そこで `Config::external_function_compiler` は `wasm_tail_call` と `wasm_stack_switching` を切る。あとで有効にすると、`Engine::new` がエラーを返す。
  - 信号を使わないトラップでは、スタックの検査が専用の規約で handler を呼ぶ。この構成（ゲストのデバッグを含む）では、呼び出し規約を `Tail` のままにし、外部のコンパイラを使わない。LLVM はどのみち、この構成の関数を引き受けない。
- Cranelift の NaN の正規化（`enable_nan_canonicalization`）を有効にしたときも、外部のコンパイラを使わない。

### greent 側（`crates/greent-llvm`）

`cargo build --features llvm`（LLVM 23 が要る。`LLVM_SYS_231_PREFIX`）でビルドし、`GREENT_LLVM=true` で使う。既定では使わない。

- 1 関数を 1 つの LLVM モジュールにする。
  - シグネチャ: `(呼ばれる側の vmctx, 呼ぶ側の vmctx, 引数...) -> 結果`
  - ローカルとブロックの値は alloca に置き、`default<O3>` の mem2reg などで SSA にする。
- 線形メモリ
  - 先頭の番地は関数の入口で一度だけ読む。動かないメモリに限る（`memory_may_move` なら Cranelift に回す）。
  - 境界は、Cranelift と同じくガードページに任せる。明示的な検査を省く条件は、Cranelift の `bounds_checks.rs` と同じにした（`Memory::can_elide_bounds_check` と、予約 + ガードがオフセットを覆うこと）。
    - 最初は予約とガードの大きさだけで決めていて、ページの小さいメモリ（custom-page-sizes の 1 バイトのページ）で検査が抜けていた。
  - 読んだ値を wasm が捨てる load も、`llvm.fake.use` で残す。LLVM は使われない load を消すので、範囲外でもトラップしなかった（wast の `no_dce` テスト）。inline asm で残す方法と違い、ループの外へ出す最適化は効いたままになる。
- vmctx の配置は `VMOffsets` と `PtrSize` から引く。
  - グローバル、取り込んだ関数、テーブル、`call_indirect`（遅延初期化と型の検査を含む）を扱う。
  - ピン留めしたレジスタ（x21）が指すスレッドごとのグローバルも扱う。
- builtin は、Cranelift と同じトランポリン（`WasmToBuiltinTrampoline`）を `bl` で呼ぶ。
  - `memory.grow`、`memory.copy`/`fill`、atomic の wait/notify、テーブルの遅延初期化が対象。
- トラップ
  - 明示的な検査は `udf #(0x4700 + トラップの番号)` にする。
  - 関数のすべての命令の位置をトラップの表に載せる。`udf` はその番号のトラップ、ほかはメモリの範囲外として載せる。ガードページに当たった読み書きを wasm のトラップとして扱うためだ。
- コード生成
  - ターゲットは `aarch64-unknown-linux-gnu` で、tiny コードモデルを使う（定数は pc 相対の `ldr`/`adr` で、関数のすぐ後ろに置く）。
  - CPU はホストのもの。
  - x18 と x21 は予約する（`+reserve-x18,+reserve-x21`）。atomics は LSE で、外部の関数を呼ばない。
  - `frame-pointer=all`、`no-builtins`、`disable-tail-calls` を付ける。
- ELF のオブジェクトから `.text` を取り出す。
  - 参照される読み取り専用データはその後ろに並べ、pc 相対の再配置を自分で解決する。
  - 呼び出しだけを `ExternalCode` に返す。
  - 知らない再配置や外部シンボルがあれば、その関数は Cranelift に回す。
- LLVM の IR 検査に通らない関数も Cranelift に回す。

**扱わないもの**: SIMD、参照型、データとエレメントのセグメント（`memory.init` など）、memory64、2 個以上の戻り値、epoch の検査（信号での割り込みでなく epoch を使う構成）、燃料、デバッグ、aarch64 と x86_64 以外。これらを使う関数は Cranelift がコンパイルする。末尾呼び出しと stack switching は、外部のコンパイラを使う Engine では使えない。

## なぜ安全か

1. **呼び出し規約が一致する**: LLVM（aarch64-linux）と Cranelift の `SystemV` は、どちらも AAPCS に従う（x86_64 は下の「x86_64」の節）。
   - レジスタ: x0-x7、v0-v7。
   - レジスタに載りきらない引数: 1 個につき 8 バイトの枠に置く。
   - 呼ばれた側が保存するレジスタ: x19-x28、d8-d15。
   - 結果の数が 2 以上の関数は、構造体の返し方が両者で違うので扱わない。
2. **ピン留めしたレジスタを壊さない**: x21 を予約するので、LLVM のコードは x21 を使わない。x21 をピン留めしたレジスタとして使う Cranelift のコードやトランポリンは、呼び出しの前後で同じ値を見る。
3. **信号での割り込み（docs/10）が同じように効く**:
   - LLVM の関数本体も関数の範囲の表に入る。
   - 割り込みは sp の下にレジスタを退避する。そこで、LLVM のコードが sp より下を使わないことを逆アセンブルで確かめた。zstd とハーネス、合わせて約 29 万行で、sp から負のオフセットへの読み書きは、sp を先に下げる `stp ..., [sp, #-16]!` を除いて 0 件だった。aarch64-linux にはレッドゾーンが無い。
4. **トラップ**:
   - ガードページに当たると、その命令の位置がトラップの表にあるので、Wasmtime はメモリの範囲外のトラップとして扱う。
   - 明示的な検査（ゼロ除算、整数の範囲外の変換、`unreachable`、テーブルの範囲外、型の不一致、スタックの上限、atomic の境界合わせ）は、それぞれの番号の `udf` で止まる。
   - 巻き戻しは上の 2 つ目の変更で正しくなった。
   - ただし、greent や LLVM の誤りで起きた不正なアクセスも、メモリの範囲外のトラップとして報告される。
   - LLVM は、別の番地への store より先に load を実行するよう並べ替えてよい。その load がトラップすると、トラップした後のメモリに、前にあるはずの store が抜けることがありうる。Cranelift はトラップしうるアクセスの順番を変えない。wast では起きていない。
5. **NaN のビット列**: LLVM は `x - 0.0`、`x * 1.0`、`x / 1.0` などを `x` に畳む。そのため signaling NaN が quiet にならずに返る（wasm の仕様では、結果は quiet bit の立った NaN でなければならない）。メモリの安全には関係しない。直すには LLVM の strict な浮動小数点モードが要り、浮動小数点の最適化がほとんど効かなくなる。
6. **フレームポインタ**: すべての関数がフレームレコードを作るので、トラップの時の backtrace と Wasmtime のスタックの走査は、今までどおりフレームをたどれる。

## 確かめたこと

- `scripts/check.sh`（175 件）は、次の 4 つの構成で全部通った。
  - 既定（Cranelift）
  - `GREENT_LLVM=true`
  - `GREENT_LLVM=true GREENT_SHARED_INSTANCE=false`
  - `GREENT_LLVM=true GREENT_ASYNC_PREEMPTION=false`（このときは全関数が Cranelift になる）
- zstd を `-T1` と `-T8` で圧縮した出力は、展開すると入力と一致した。
- zstd で Cranelift に回るのは、`memory.init` を使う起動時の 2 関数だけだった。
- `scripts/vendor-wasmtime.sh` で取り直した Wasmtime は、作業していた木と一致した（submodule のテストデータを除く）。
- Wasmtime の wast（仕様テスト、1,624 件）を LLVM で回した（`scripts/wasmtime-wast-llvm.sh`）。ピン留めしたレジスタを使う構成と使わない構成の両方で、全部通った。
  - LLVM がコンパイルした関数は 10,477 個。残りは SIMD・参照型・memory64・複数の戻り値などで Cranelift に回った。
  - 末尾呼び出しと stack switching を使うテストは、LLVM を使わずに回す。
  - `float_exprs.wast` は、上の NaN のビット列の違いで落ちる。そこで、LLVM を使うときは「落ちるはずのテスト」として扱う。signaling NaN を渡す assert を抜くと、残りは全部通った。
  - 最初に回したときは 24 件落ちた。原因は、上に書いた 4 つ（検証の順番、末尾呼び出しなど `SystemV` で使えない機能、消された load、ページの小さいメモリ）と NaN だった。
- `guests/wat/preempt-registers.wat` は v128 を使うので Cranelift がコンパイルする。そのため、LLVM のコードでのレジスタの退避と復元は、このテストでは確かめていない。

## x86_64（2026-12-03 に追加）

aarch64 と違う所は `crates/greent-llvm/src/arch.rs` にまとめた。コードはホストの命令セット向けに作る。

| | aarch64 | x86_64 |
| --- | --- | --- |
| ターゲットとコードモデル | `aarch64-unknown-linux-gnu`、tiny | `x86_64-unknown-linux-gnu`、small（rip 相対） |
| ピン留めしたレジスタ | x21（`+reserve-x21`。x18 も予約） | r15（`+reserve-r15`） |
| トラップの命令 | `udf #番号` | `ud1 番号(%rax), %eax`（バイト列で出す） |
| トラップの表に載せる命令の先頭 | 4 バイトごと | LLVM の逆アセンブラで拾う |
| ホストのページの大きさ | 16KB（macOS）、64KB | 4KB |

- 呼び出し規約: どちらも System V。x86_64 では、整数の引数は 6 個までレジスタ、残りは 1 個 8 バイトの枠。呼ばれた側が保存するレジスタは rbx、rbp、r12-r15。
- データ: x86_64 のジャンプ表は `.rodata` にあり、表の中身がコードを指す。データの側の再配置も解決する。
- レッドゾーン: x86_64 の System V には sp の下 128 バイトのレッドゾーンがある。信号での割り込みは sp の下に退避するので、`noredzone` で使わせない。
- `min` / `max`: x86_64 では `llvm.minimum` / `llvm.maximum` が比較と選択になり、signaling NaN をそのまま返す。結果に `llvm.canonicalize` を挟んで quiet にする（aarch64 の `fmin` / `fmax` は quiet にする）。

### 信号での割り込みとベクトルレジスタ（直した）

- 割り込みの退避は、x86_64 の Linux では 512 バイトの FXSAVE 領域（xmm0-15）だけだった。Cranelift は xmm より広いレジスタを使わないので、これで足りていた。
- LLVM は、ホストの CPU に AVX2 があると ymm（256 ビット）を使う。止めたグリーンスレッドの ymm の上半分が、その間に動いたほかのスレッドや glibc の `memcpy` に書き換えられた。rayon のゲストの答えが、時々ずれた。
- Linux の x86_64 では、カーネルが信号のフレームに置く XSAVE 領域を、`sw_reserved` にある `extended_size` の大きさのまま退避・復元するようにした（`src/preempt.rs`）。
  - AVX-512 があると約 2.7KB になる。退避先は止めたスレッドのスタックで、wasm が使える上限（512KB）とスタック（2MB）の間に余裕がある。
- macOS の x86_64 は FXSAVE の分だけを退避する作りのままなので、LLVM に AVX を使わせない（`-avx`）。
- aarch64 も、退避するのは 128 ビットの NEON レジスタだけ。SVE のある CPU（Graviton3、Neoverse N2 など）で LLVM が SVE を使わないように、`-sve,-sve2,-sme` を付けた。

### 定数の整列とキャッシュの鍵（CI で見つけて直した）

- 整列: LLVM は ymm の定数を 32 バイトに揃えた `.rodata.cst32` に置き、`vmovaps` で読む（揃っていないと例外になる）。コードとデータの塊を 16 バイト境界としてしか Wasmtime に渡していなかったので、塊がたまたま 32 バイト境界に乗らないと、定数を読んだ所で落ちた（ゲストの `dlmalloc` で `out of bounds memory access`）。塊の整列を、置いたセクションの整列の最大にした。
  - Rosetta は揃っていない `vmovaps` でも例外にしないので、手元では通っていた。CI の x86_64 で、ほぼ全部のゲストが落ちて分かった。
- キャッシュの鍵: LLVM はホストの CPU 名と機能に合わせてコードを作るが、Wasmtime のキャッシュの鍵には Cranelift の設定しか入っていなかった。greent-llvm のソースを変えても鍵は変わらなかった。`ExternalFunctionCompiler::cache_key` を足し、LLVM の版、CPU 名と機能、greent-llvm のソースのハッシュ（`build.rs`）を鍵に入れた。

### x86_64 で確かめたこと

Docker の linux/amd64（Apple Silicon の上の Rosetta でエミュレーションする）で、LLVM 23 を入れたイメージ（`scripts/docker/llvm-amd64.Dockerfile`）を作って確かめた。

- `scripts/check.sh`: 既定、`GREENT_LLVM=true`、`GREENT_LLVM=true GREENT_SHARED_INSTANCE=false` で全部通った。
  - 割り込みを直す前は、rayon のゲストが時々誤った答えを出していた。直した後は 10 回とも正しかった。
- wast（LLVM）: ピン留めしたレジスタを使う構成で 1,736 件、使わない構成で 1,738 件、全部通った。
  - Rosetta は巨大な仮想メモリを予約できないので、`WASMTIME_TEST_NO_HOG_MEMORY=1` を付けた。プールのアロケータのテストとメモリを大量に使うテストを除き、線形メモリの予約を小さくする（明示的な境界の検査を通る）。
  - 最初に回したときは 31 件落ちた。`min` / `max` の NaN と、stack switching（Linux の x86_64 だけで動くテスト）だった。
- 整列を直した後、qemu-user で CPU を変えて、threads-basic（EPYC-Rome、EPYC-Milan、Cascade Lake）と rayon、stress（EPYC-Milan、Cascade Lake）が通った。キャッシュは CPU ごとに別の項目になった（直す前は、どれも `dlmalloc` で落ちた）。
- CI に `llvm` のジョブを足した（Linux の x86_64 と arm64）。本物の CPU で、`check.sh` と wast（予約を減らさない）を回す。
- 速さは、エミュレーションでなく CI のランナーで測った（「結果」の「CI のランナーで」）。

## 結果

zstd（Wasmtime のソースを連結した 143MB、`-12`）を Apple M5 Pro で動かした。キャッシュは温めてある。

命令数（`/usr/bin/time -l`、`-T1`、2 回の値。負荷の影響を受けない）:

| | ネイティブ | greent（Cranelift） | greent（LLVM） |
| --- | --- | --- | --- |
| instructions retired | 7.80G | 13.31G | 10.45G |

時間（11 回ずつ交互に測った中央値。負荷が低かった回、load 3 前後）:

| | ネイティブ | greent（Cranelift） | greent（LLVM） |
| --- | --- | --- | --- |
| `-T1` | 448ms | 655ms | 591ms |
| `-T8` | 146ms | 231ms | 211ms |

- ネイティブとの比は、`-T1` で 1.46 倍から 1.32 倍になった。
- wast で見つけた誤りを直した後も、命令数は変わらなかった（10.42G → 10.43G、5 回ずつ）。
- ハーネスでは、LLVM の命令数（10.57G）が wasm2c（10.51G）とほぼ同じになった。サイクル数は wasm2c より約 4% 多い。入口のスタックの検査とフレームレコードの分だと見ている。
- コンパイルは重い。zstd では、Cranelift が CPU 0.4 秒（並列で 0.06 秒）なのに対し、LLVM は CPU 14 秒（並列で約 1.1 秒）かかる。2 回目からはキャッシュが効く。

### CI のランナーで（2026-12-04）

`.github/workflows/bench-llvm.yml`（手で回す）が `scripts/bench-ci.py` を動かす。zstd（同じ入力、`-12`）と QuickJS（quickjs-ng v0.18.0 で Octane の typescript を 4 回）を、ネイティブと greent（Cranelift、LLVM）で 7 回ずつ交互に動かした中央値。命令数とサイクル数は `perf stat` の `instructions:u` と `cycles:u`。QuickJS の wasm は switch で命令を振り分ける版なので、ネイティブも switch 版と比べる（computed goto は wasm では書けない）。

ランナーの CPU は、x86_64 が Intel Xeon 6975P-C、arm64 が Neoverse N2（どちらも 4 個）。負荷は 1.1〜1.7。

ネイティブとのサイクル数の比:

| | x86_64 Cranelift | x86_64 LLVM | arm64 Cranelift | arm64 LLVM |
| --- | --- | --- | --- | --- |
| zstd `-T1` | 1.75 倍 | 1.59 倍 | 1.75 倍 | 1.56 倍 |
| QuickJS（switch 版との比） | 1.28 倍 | 1.06 倍 | 1.21 倍 | 1.12 倍 |

x86_64:

| | 時間 | 命令数 | サイクル数 |
| --- | --- | --- | --- |
| zstd `-T1` ネイティブ | 0.67 s | 7.37G | 2.43G |
| zstd `-T1` Cranelift | 1.16 s | 12.02G | 4.26G |
| zstd `-T1` LLVM | 1.06 s | 9.52G | 3.86G |
| QuickJS ネイティブ（goto） | 7.71 s | 84.62G | 29.44G |
| QuickJS ネイティブ（switch） | 8.13 s | 87.85G | 31.05G |
| QuickJS Cranelift | 10.41 s | 124.76G | 39.89G |
| QuickJS LLVM | 8.56 s | 98.50G | 32.76G |

arm64:

| | 時間 | 命令数 | サイクル数 |
| --- | --- | --- | --- |
| zstd `-T1` ネイティブ | 0.99 s | 7.44G | 3.16G |
| zstd `-T1` Cranelift | 1.72 s | 10.73G | 5.53G |
| zstd `-T1` LLVM | 1.53 s | 8.64G | 4.92G |
| QuickJS ネイティブ（goto） | 9.67 s | 83.73G | 32.23G |
| QuickJS ネイティブ（switch） | 9.24 s | 85.40G | 30.84G |
| QuickJS Cranelift | 11.12 s | 107.64G | 37.24G |
| QuickJS LLVM | 10.30 s | 97.30G | 34.48G |

- x86_64 でも、LLVM はどちらのゲストでも Cranelift より速い。QuickJS ではネイティブの switch 版の 1.06 倍まで来た。
- x86_64 の Cranelift は命令数が多い（QuickJS でネイティブの 1.42 倍、arm64 では 1.26 倍）。その分、x86_64 のほうが LLVM で縮む幅が大きい。
- zstd は、命令数の比（LLVM で 1.29 倍）よりサイクル数の比（1.59 倍）のほうが大きい。1 命令あたりのサイクル数が増えている。理由はまだ調べていない。
- 手元の M5 Pro の時間の比（`-T1` で 1.32 倍）より、どちらのランナーも差が大きい。
- `-T8` も測ったが、ランナーの CPU が 4 個なので並列の伸びは見られない。

## 残り

- wasm2c との差（約 4%）。
- 2 個以上の戻り値、SIMD。
- signaling NaN を quiet にすること（必要になったら）。

## ゲストのメモリを決まったアドレスに置く（`GREENT_FIXED_MEMORY=true`、2026-12-06）

QuickJS のインタプリタのループ（LLVM）では、`pc` がスタックの領域に置かれる。バイトコードを振り分けるたびに読んで 1 足して書き戻す。ネイティブのコードはレジスタに置く。LLVM のコードは、呼び出しをまたいで値を保てるレジスタがネイティブより 2 本少ない。x21（固定レジスタ）と、wasm のメモリの先頭だ。`GREENT_FIXED_MEMORY=true`（`GREENT_LLVM=true` と一緒に）では:

- greent は、ゲストの共有メモリを 0x2000_0000_0000 に置くよう OS に頼む（`SharedMemory::new_with_address_hint`、`patches/wasmtime-fixed-memory.patch`。予約の `mmap` へのヒントで、`MAP_FIXED` ではない）。予約の先頭にはガード領域があるので、その分だけ低く頼み直す。メモリがそこに無ければ、greent はエラーで止まる。
- LLVM のコードは、import した共有メモリの先頭を vmctx から読まず、そのアドレスを定数として使う（`greent_llvm::FIXED_MEMORY_BASE`）。キャッシュではこのコードを別扱いにする（`ModuleVersionStrategy::Custom`）。

Apple M5 Pro、ワーカー 1 本、3 回ずつ:

| | 先頭を読む | 先頭が定数 |
| --- | --- | --- |
| raytrace ×40 | 1.03〜1.04 s、24.35 G 命令 | 1.00〜1.01 s、24.29 G |
| Octane typescript ×4 | 4.07〜4.14 s、86.93 G | 4.04〜4.10 s、86.64 G |

LLVM は、どこでも使う定数をやはりレジスタに置くので、`pc` はスタックのままだった。縮んだのは、関数の入口で先頭を読む分と、命令の並びが少し良くなった分だ。先頭のためのレジスタを無くそうと、アドレスを `base | addr`（1 ビットだけの数で、aarch64 では `orr` の即値になる）で作ると、コードが 13% 長くなった。整数から作ったポインタは、どこを指すかが LLVM の別名解析から見えなくなるからだ。既定では無効にしてある。

## 大きい br_table を間接分岐にする（2026-12-06）

CI で QuickJS の raytrace のプロファイルを取ると、LLVM ではバイトコードの振り分けが `JS_CallInternal` のサイクルの約 27% を占めていた（ネイティブは約 10%）。`pc` がスタックの領域にあり（振り分けごとに読んで 1 足して書き戻す）、ジャンプ表のアドレスを毎回作り直し、範囲外のチェックで分岐していた。LLVM の tail duplication の上限を上げても、switch には効かなかった。LLVM は、ジャンプ表の分岐で終わるブロックを複製しない。

- 分岐先が 32 以上ある `br_table` は、clang が computed goto に作るのと同じ形にする。各分岐先の関数の先頭からのオフセットの表（`.text` の中の差なので、再配置の要らない定数）、範囲チェックの代わりの `umin`、`indirectbr`。関数は hidden にして、自分のアドレスを GOT でなく pc 相対で取る。
- `-tail-dup-pred-size=1000 -tail-dup-succ-size=1000`（LLVM の既定は 16）で、LLVM がその振り分けを各処理に複製する。`JS_CallInternal` の間接分岐は 1 か所から 288 か所になった。
- 振り分けの中で `pc` がレジスタに残るようになった。
- `GREENT_LLVM_INDIRECTBR=false` で switch のままにできる。`GREENT_LLVM_ARGS` は LLVM の設定を置き換える（実験用）。

Apple M5 Pro、ワーカー 1 本:

| | switch（前） | 間接分岐を複製 | ネイティブ switch / goto |
| --- | --- | --- | --- |
| Octane typescript ×4 | 4.08〜4.12 s、87.0 G 命令 | 3.91 s、83.4 G | 3.78 / 3.64 s |
| raytrace ×40 | 1.05〜1.06 s、25.0 G | 1.00〜1.03 s、24.5 G | 0.77 / 0.75 s |

- QuickJS のコンパイルは、1 回目が 1.6 s から 4.8 s になる（2 回目からはキャッシュ）。コードは 2% 大きくなる。zstd のコードは変わらない。
- 試して効かなかったもの: `-regalloc=pbqp` / `basic`（5〜7% 遅い）、`-enable-misched=false`、`-split-spill-mode=speed`、間接分岐と `-tail-dup-indirect-size=40` の組み合わせ（既定より効き目が小さい）。

## Cranelift での振り分けの複製（実験、2026-12-06）

既定の Cranelift にも同じ考えを試した。`GREENT_CRANELIFT_THREADED` で有効にする（既定は無効。`patches/wasmtime-threaded-dispatch.patch`）。

2026-12-18 に `=post-shared` だけを残し、aarch64 で既定で有効にした（`GREENT_CRANELIFT_THREADED=0` で切る）。レジスタ割り当ての変更を入れたあとで測ると、切ったときに wat-bytecode-interp のサイクル数が 24%、QuickJS の typescript が 3.2% 増える。以下はそれまでの 3 つの方式の記録である。

- `=1`: レジスタ割り当ての前に、CLIF の段階で振り分けのブロックを各前ブロックへ複製し、SSA を作り直す。正しく動くが、かなり遅くなる。QuickJS の振り分けは 27 個の値を持ち回るので、各処理が約 218 本の辺の合流になる。regalloc2 は生存区間が 200 を超えるとまとめるのをやめるため、辺ごとに 3〜8 個のコピーが入る。raytrace は命令数 +16%、typescript は +28%、コードは 2 倍。regalloc2 の上限を上げても +9% / +16% だった。
- `=post`（aarch64）: レジスタ割り当ての後、機械語を書き出すときに、各 `b dispatch` の代わりに振り分けのブロックの複製（割り当て済み）を書く。コピーは増えない。`JS_CallInternal` の 397 個の処理すべてが自分の振り分けを持つ。
- `=post-shared`（aarch64）: 同じことを、ジャンプ表を 1 つ共有して行う（1 MiB 未満の手前に書いた表を `adr` で指す）。

Apple M5 Pro、ワーカー 1 本、Cranelift:

| | 無効 | post | post-shared |
| --- | --- | --- | --- |
| raytrace ×40、命令数 | 28.23 G | 28.03 G（-0.7%） | 28.01 G（-0.8%） |
| raytrace ×40、時間 | 1.15〜1.17 s | 1.13〜1.15 s | 1.13〜1.15 s |
| typescript ×4、命令数 | 100.20 G | 98.92 G（-1.3%） | 98.85 G（-1.3%） |
| typescript ×4、時間 | 4.43〜4.48 s | 4.35〜4.42 s | 4.35〜4.43 s |
| コードの大きさ | 3.02 MB | 3.57 MB（+18%） | 3.11 MB（+2.7%） |

- 減ったのは、バイトコード 1 つごとの `b` 1 個だけ。LLVM（-3〜5%）と違い、複製した振り分けには Cranelift の余分な処理（スタックへの定数の書き込み、処理が使わなくても計算するアドレス）がそのまま残る。
- 既定では無効のままにする。Cranelift の書き出し部分への 1,000 行のパッチで、aarch64 だけ、約 1% のため。有効にした状態で `scripts/wasmtime-wast.sh` は流していない。

### x86_64 でも有効にした（2026-12-19）

同じ変更を x86_64 でも動くようにし、既定で有効にした。QuickJS のインタプリタの関数は、間接分岐が 9 個から 419 個になり、20% 大きくなる（モジュール全体では 2%）。

切ったときの時間の増え方（+ は効いている。CI のランナーで、8 通りのコードの位置の平均を取り、ランナー間の平均 ± 標準誤差を出した）:

| | x86_64（12 台） | arm64（4 台） |
| --- | ---: | ---: |
| wat-bytecode-interp | +45.69% ±8.56 | +26.95% ±5.51 |
| starlingmonkey-markdown | +4.45% ±0.95 | +0.86% ±0.26 |
| shootout-switch | +3.51% ±0.64 | +0.52% ±0.76 |
| rust-wasmprinter | +2.24% ±0.73 | −0.02% ±0.04 |
| QuickJS typescript | +1.12% ±0.44 | +1.21% ±0.03 |
| QuickJS raytrace | +0.11% ±0.28 | +0.48% ±0.02 |
| Sightglass の 29 本の平均 | +2.06% ±0.32 | +0.97% ±0.21 |
| 同じ設定どうし | +0.16% ±0.08 | −0.03% ±0.04 |

- 効き方は CPU で違う。wat-bytecode-interp は AMD EPYC 9V74 で 18〜21%、Intel Xeon（6975P-C、8573C）で 42〜49%、EPYC 7763（1 台）で 132%。QuickJS の typescript は、この 2 種類の EPYC で 2〜4%、ほかの CPU では −0.6〜+0.9%。
- はっきり遅くなったプログラムは無い。いちばん悪い ocaml-raytrace（x86_64 で −0.63% ±0.29）は、どの関数も大きさが変わっていないので、測定の揺れである。
- 複製は `isa/x64/threaded-dispatch.clif`（パッチの中）で、どの命令も正しい処理に届くことは `tests/threaded_dispatch.rs` で確かめる。

## ループの並べ替え（2026-12-19）

`patches/wasmtime-loop-rotate.patch`、`GREENT_CRANELIFT_LOOP_ROTATE`（`=0` で切れる）。Cranelift のループは「条件付きの出口 → 続き → 先頭への無条件分岐」の順に並ぶことが多く、1 周ごとに分岐が 1 つ余分に走る。機械語を書き出すときにループのブロックを回し、条件付きの出口を最後に置く。前の最後のブロックはそのまま先頭へ続く。変わるのは書き出す順番だけで、レジスタ割り当ての後に行う。

zstd でいちばん重い関数では、後ろへ戻る無条件分岐が 8 個から 0 個になる（モジュール全体では 1,868 個から 302 個）。

切ったときの時間の増え方（+ は効いている。CI のランナーで、16 通りのコードの位置の平均を取り、ランナー間の平均 ± 標準誤差を出した）:

| | x86_64（12 台） | 同じ設定どうし | arm64（4 台） | 同じ設定どうし |
| --- | ---: | ---: | ---: | ---: |
| libsodium-hash3 | +4.59% ±1.13 | +2.41% | +8.84% ±0.07 | −0.07% |
| gcc-loops | +5.01% ±0.87 | +0.66% | +1.83% ±0.09 | +0.08% |
| rust-json | +3.31% ±0.92 | +2.57% | +0.94% ±0.21 | +0.03% |
| shootout-sieve | +6.14% ±1.90 | +0.57% | −4.08% ±0.58 | +0.33% |
| hex-simd | +1.25% ±0.41 | +0.16% | −0.77% ±0.07 | +0.10% |
| zstd -T1 | +0.08% ±0.42 | +0.18% | +0.83% ±0.46 | +0.48% |
| QuickJS typescript | −0.15% ±0.13 | −0.06% | +0.16% ±0.03 | +0.01% |
| QuickJS raytrace | +0.05% ±0.14 | −0.06% | −0.01% ±0.02 | +0.02% |
| Sightglass の 29 本の平均 | +1.36% ±0.22 | +0.96% | +0.33% ±0.04 | −0.01% |

- x86_64 では同じ設定どうしでも平均で約 1% の差が出ているので、平均への効果は約 0.4% と見る。
- 先頭へ戻る分岐が 4 つより多いループは並べ替えない。インタプリタのループでは 1 つしか減らないのに全体の並びが変わり、QuickJS が x86_64 で 0.3〜0.4% 遅くなっていた。絞った後も、Intel のランナー 4 台では typescript が 0.5〜1.0% 遅い。
- arm64 の sieve は 4% 遅くなる。コードの位置によらず、理由は分かっていない。

## and-not を崩さない（2026-12-19）

`patches/wasmtime-and-not.patch`、`GREENT_CRANELIFT_AND_NOT`（`=0` で切れる）。Cranelift には `(~x & y) ^ z` を `(x & y) ^ (z ^ y)` に書き換える規則がある。演算の数は変わらないが、`~x & y` は arm64 の `bic`、x86_64 の `andn`（BMI1）なら 1 命令なので、命令が 1 つ増える。`y` を使う箇所も 1 つ増える。この書き換えをやめる。

Keccak の χ がこの形で、`keccak_core` の命令は x86_64 で 10,028 → 7,334、スタックの読み書きは 3,891 → 2,748、arm64 で 6,224 → 5,107、1,834 → 1,456 になる。

切ったときの時間の増え方（+ は効いている。CI のランナーで、16 通りのコードの位置の平均を取り、ランナー間の平均 ± 標準誤差を出した）:

| | x86_64（12 台） | 同じ設定どうし | arm64（4 台） | 同じ設定どうし |
| --- | ---: | ---: | ---: | ---: |
| shootout-keccak | +39.66% ±2.28 | +1.37% | +21.20% ±0.41 | −0.07% |
| libsodium-siphashx24 | −0.07% ±0.64 | −0.30% | +0.01% ±0.04 | +0.10% |
| rust-json | +0.50% ±0.74 | +0.09% | −0.07% ±0.13 | +0.15% |
| zstd -T1 | +0.10% ±0.19 | +0.03% | +0.40% ±0.52 | +0.17% |
| QuickJS typescript | +0.07% ±0.14 | +0.17% | −0.14% ±0.05 | −0.06% |
| QuickJS raytrace | +0.02% ±0.13 | +0.14% | −0.00% ±0.02 | −0.02% |
| Sightglass の 29 本の平均 | +1.89% ±0.20 | +0.64% | +0.76% ±0.05 | +0.09% |

- 平均への効果は、ほぼ全部が keccak のもの。ほかのプログラムに、誤差を超える変化は見えない。
- BMI1 の無い x86_64 は測っていない。

## GC の配列の要素のアドレス（2026-12-20）

`patches/wasmtime-gc-array-addr.patch`、`GREENT_CRANELIFT_ARRAY_ADDR`（`=0` で切れる）。Wasmtime は配列の要素を読み書きするたびに、添字を長さと比べたあと、配列全体の大きさ（`要素の大きさ × 長さ + 先頭部`）を計算し、あふれを確かめてから要素の位置を求める。GC ヒープの予約領域とガードが 32 ビットの添字の全部を覆っていれば、どんな添字からもその外には出られない。そのときは大きさの計算と確認をやめ、あふれを無視する 32 ビットの計算で位置を求める。添字と長さの比較は残る。

切ったときの時間の増え方（+ は効いている。CI のランナーで、16 通りのコードの位置の平均を取り、ランナー間の平均 ± 標準誤差を出した）:

| | x86_64（12 台） | 同じ設定どうし | arm64（4 台） | 同じ設定どうし |
| --- | ---: | ---: | ---: | ---: |
| ocaml-raytrace | +48.47% ±1.47 | +2.97% | +36.92% ±1.85 | +0.05% |
| java-navier-stokes | +23.58% ±1.64 | +0.56% | +14.44% ±0.53 | +0.01% |
| dart-deltablue | +9.17% ±0.54 | +3.13% | +8.63% ±0.67 | +0.09% |
| kotlin-richards | +4.00% ±0.58 | +1.30% | +4.44% ±0.33 | +0.02% |
| splay | +1.00% ±0.32 | +0.40% | +1.16% ±0.43 | +0.57% |
| hoot-earley-boyer | +0.53% ±0.27 | −0.04% | +0.80% ±0.09 | +0.09% |
| starlingmonkey-markdown | −1.97% ±1.06 | +0.25% | +0.03% ±0.03 | +0.16% |
| zstd -T1 | −0.12% ±0.14 | −0.03% | −0.22% ±0.31 | +0.19% |
| QuickJS typescript | −0.01% ±0.10 | −0.01% | −0.05% ±0.03 | −0.05% |
| QuickJS raytrace | +0.10% ±0.08 | +0.12% | +0.05% ±0.03 | −0.00% |
| Sightglass の 29 本の平均 | +3.25% ±0.15 | +1.16% | +2.28% ±0.06 | −0.01% |

- 効くのは GC の配列を使うプログラムだけで、ほかのコードは変わらない。
- 壊れた配列の長さを、ここで見つけることはなくなる。壊れた長さを使っても、アクセスは GC ヒープの予約領域とガードの中に収まる。

## Cranelift のコード生成の改善（2026-12-06）

`patches/wasmtime-cranelift-codegen.patch`。どの変更も、比較のために環境変数（`=0`）で切れる。

- `GREENT_CRANELIFT_EDGE_SINK`: QuickJS の振り分けは、振り分けのたびに JS_UNDEFINED（`0x3_0000_0000`）を作ってスタックに書いていた。約 250 個の分岐先のうち 1 つがそれをブロック引数として受け取り、Cranelift がブロック引数をすべて分岐元で計算するため。分割した辺の定数と、1 回しか使わない整数演算の引数は、辺のブロックの中で計算するようにした。
- `GREENT_CRANELIFT_SMALL_BR_TABLE`: 分岐先が default の手前で 3 つ以下の連続した区間になる `br_table` は、ジャンプ表でなく比較と分岐にする（qjs の間接分岐は 852 から 457。LLVM は 393）。全 CPU。
- `GREENT_CRANELIFT_CMP_CONST`（aarch64）: 隣の定数のほうが安く作れるなら、そちらと比べる（`x >= 0xfffffff700000000` を `x > 0xfffffff6ffffffff` にして `movn` 1 命令に）。
- `GREENT_CRANELIFT_MASK_CMP`: `(x & -(1<<s)) cmp k` を、`k >> s < 4096` のとき `(x >> s) cmp (k >> s)` にしていた（2026-12-19 に外した。下を参照）。
- `GREENT_CRANELIFT_CMN`（aarch64）: `-n` との比較を `cmn #n` にする。
- `GREENT_CRANELIFT_LICM_MAX_BLOCKS=N`（既定は無効）: N ブロックより大きいループからは何も外に出さない。

コンパイル結果のキャッシュのキーには、`GREENT_CRANELIFT_*` の環境変数を全部含める（2026-12-07）。違う切り替えでコンパイルしたものは使い回さない。`Program::precompile` で事前にコンパイルしたコードは、コンパイルしたときの切り替えのままで、読み込むときには環境変数を見ない。

Apple M5 Pro、ワーカー 1 本、実行した命令数（サイクルはぶれが大きい。5 回の最小値）:

| | raytrace ×40 | typescript ×4 | zstd -12 -T1 |
| --- | --- | --- | --- |
| 前 | 28.23 G | 100.23 G | 12.41 G |
| 既定 | -4.9%（サイクル -0.9%） | -7.4%（サイクル -1.3%） | -0.8% |
| + LICM_MAX_BLOCKS=1000 + THREADED=post-shared | -6.1%（サイクル -3.5%） | -9.2%（サイクル -4.3%） | -0.9% |
| LLVM | -12.8%（サイクル -11.0%） | -16.7%（サイクル -12.7%） | -21.2% |

- ループの外に出すのを全部やめると、zstd の命令数が 26% 増えた。そのため大きいループに限っている。
- LLVM との差で残るのは、主にレジスタ割り当て（スタックからの読み戻しが約 2.5 倍）、ブロックの並び（無条件分岐が約 1.2 万個多い）、aarch64 の命令の組み合わせ（`subs`、`tbz`）が足りないこと。

## aarch64 の関数の入口と出口、符号付きの桁あふれ検査（2026-12-07）

これも `patches/wasmtime-cranelift-codegen.patch` にある。`ONE_SP` は既定で有効で `=0` で切れる。`SADD_OVERFLOW` は既定で無効で `=1` で有効になる（下の「SADD_OVERFLOW を既定で無効にした理由」）。

- `GREENT_CRANELIFT_ONE_SP`（aarch64）: プロローグは FP と LR を積んだあと、退避するレジスタを 2 本ずつ事前インデックスの push（`stp ..., [sp, #-16]!`）で積んでいた。エピローグも同じように 1 組ずつ戻していた。push と pop はどれも `sp` を書き換え、次の命令はその書き換えを待つ。呼び出しのたびにこれを通る。プロローグは `sub sp` 1 回で全部の場所を取ってオフセットで書き、エピローグは `add sp` 1 回で終えるようにした。フレームの配置は変えていない。引数領域を広げた末尾呼び出しと `PreserveAll` には使わない。`sub sp` と `add x29` の間の 2 命令は CFI が古い。`add x29` の直後からは CFA を x29 で表す（2026-12-19 に直した。それまでは、スタック上限の検査が終わるまで CFA が退避領域の分だけずれていて、その間に止めたプロファイラやデバッガが呼び出し元をたどれなかった）。FP と LR だけ事前インデックスの push に戻すとずれは無くなるが、再帰の `fib` のサイクル数が 33% 増え、`ONE_SP` を切ったときと同じになるので、採らなかった（QuickJS と Sightglass では差が無い）。
- `GREENT_CRANELIFT_SADD_OVERFLOW`（aarch64）: `s = a + b` の符号付きの桁あふれ検査を `((a ^ s) & (b ^ s)) < 0` と書いたもの（wasm には桁あふれのフラグが無いので Ayu はこう書く）を `adds` と `b.vs` にする。`s` も `adds` が作る。

アセンブリで書いた再帰の `fib`（Apple M5 Pro）: Cranelift のコードは 28 ms、同じコードで `sp` の更新を入口と出口で 1 回ずつにすると 19 ms、LLVM のコードは 21 ms だった。

Ayu の `parallel`（`fib(35)` を 8 タスクで）、30 回の中央値:

| | 1 ワーカー | 18 ワーカー |
| --- | --- | --- |
| 変更前 | 245.9 ms | 34.4 ms |
| SADD_OVERFLOW | 236.6 ms | 30.5 ms |
| 両方 | 179.8 ms | 24.7 ms |
| LLVM | 173.9 ms | 24.0 ms |
| Go | 154.9 ms | 20.0 ms |

ほかのゲスト、コンパイルを含む 5 回の中央値（コードのキャッシュは無効）:

| | 変更前 | 変更後 |
| --- | --- | --- |
| zstd -12 -T1 | 1281 ms | 1159 ms（-9.5%） |
| zstd -12 -T8 | 409 ms | 392 ms（-4.3%） |
| qjs typescript ×4 | 4410 ms | 4318 ms（-2.1%） |
| qjs raytrace ×20 | 626 ms | 594 ms（-5.2%） |
| qjs richards ×20 | 128 ms | 122 ms（-4.2%） |
| qjs deltablue ×20 | 153 ms | 154 ms（+0.8%） |

### SADD_OVERFLOW を既定で無効にした理由

Ayu の `arrays`（`push`・`map`・`x % 2 == 0` での絞り込み・逆順の足し込み）が約 2 倍遅くなった。部分ごとに分けて測ると、9 回の中の最小で次のようになった（Apple M5 Pro、ワーカー 1 本）。

| | 無効 | 有効 |
| --- | --- | --- |
| `map`（クロージャ `x * 3 + r`） | 4.0 ms（IPC 6.1） | 8.0〜13.8 ms（IPC 2.4） |
| 逆順の足し込み | 1.81 ms | 1.54 ms |

`map` で変わったのはクロージャだけで、`mul; madd; eor; eor; and; cmp; b.lt` が `mul; adds; b.vs` になり、命令は 4 個減った。それでもサイクル数は約 2 倍になり、同じ機械語でも実行ごとに 6〜14 ms とばらつく。原因の CPU の仕組みはまだ分かっていない。関数の配置（64 バイト境界）では変わらず、`cmn` で検査しても、葉関数のエピローグで LR を読み戻さないようにしても直らなかった。WAT で同じ形を書いたもの（共有メモリを含む）では再現しなかった。

## aarch64 のアトミック交換を `swpal` にする（2026-12-08）

`GREENT_CRANELIFT_LSE_SWP`（aarch64、既定で有効、`=0` で切れる）。Cranelift は LSE がある CPU で加算などを `ldaddal` にするが、交換（`atomic.rmw.xchg`）だけは `ldaxr` と `stlxr` のループのままだった。LLVM は `swpal` にする。wasi-libc と Rust のロックは、取るときと放すときに交換を使う。

Ayu の `pipeline` を 1 ワーカーで動かすと、LLVM（4.7 ms）より 15% 遅かった。プロファイルでは、wasm の関数の時間はほぼ同じで、差はホスト関数（notify）の入口に出ていた。直前のループの完了を待っていたためで、`swpal` にすると LLVM より速くなった。

Apple M5 Pro。Ayu の `tasks` は 6 回の中央値、C のゲスト（`guests/stress`）は 4 回のうちの値:

| | 無効 | 有効 |
| --- | --- | --- |
| Ayu `pipeline`、1 ワーカー | 7.07 ms | 5.29 ms（-25%） |
| Ayu `pingpong`、1 ワーカー | 19.92 ms | 18.97 ms（-5%） |
| Ayu `spawn`、18 ワーカー | 9.12 ms | 7.41 ms（-19%） |
| C `pingpong 50 2000`、18 ワーカー | 2.6〜3.0 ms | 2.4〜2.7 ms |
| C `spawnloop 100 200`、18 ワーカー | 33.3〜34.0 ms | 30.8〜32.3 ms |
| zstd -12 -T8 | 0.39 s | 0.38〜0.42 s |

ほかの Ayu のタスクは ±2% 以内（`parallel` は交換を使わない）。

## Cranelift のインライン化（2026-12-07）

`GREENT_INLINING=true`（`Options::inlining`）で Wasmtime の `compiler_inlining` を有効にする（module の中の呼び出しを埋め込む）。既定は無効。QuickJS と zstd ではほとんど変わらず、コードが 2 倍になる。Apple M5 Pro、ワーカー 1 本:

| | 無効 | 有効 |
| --- | --- | --- |
| raytrace ×40、命令数 | 26.93 G | 26.80 G（-0.5%） |
| typescript ×4、命令数 | 93.05 G | 92.88 G（-0.2%） |
| zstd -12 -T1、命令数 | 4.97〜4.99 G | 4.98 G |
| 時間 | | 1〜3% 遅い |
| コードの大きさ（qjs） | 3.0 MB | 6.0 MB |
| 1 回目（コンパイル） | 0.12 s | 0.32 s |

QuickJS は 1 つの大きな関数（`JS_CallInternal`）の中で時間を使っていて、そのループはインライン化では短くならない。

## Cranelift の変更を 1 個ずつ測り直す（2026-12-13）

上の変更の多くは QuickJS やマイクロベンチを見て入れた。全体に効くかを確かめるため、既定で有効な変更を 1 個ずつ切って比べた。`.github/workflows/bench-sightglass.yml` で次の 2 つを測る。

- Sightglass の標準スイート 29 本の実行部分。Wasmtime の bench API を vendor から作り、callgrind の命令数を数える。greent の設定（store context を専用レジスタに置くなど）は入らない。
- zstd（`-T1`、`-T8`）と QuickJS（Octane の typescript と raytrace）を greent で 7 回ずつ交互に走らせる（`scripts/bench-ci.py 7 --switches`）。arm64（Neoverse-N2）は命令数とサイクル数、x86_64 は時間だけ。

数字は、その変更を切ったときの増え方（+ はその変更が減らしている）。

| 変更 | Sightglass x86_64 | Sightglass arm64 | QuickJS 2 本の命令数（arm64） | 見立て |
| --- | ---: | ---: | ---: | --- |
| EDGE_SINK | +0.85% | +0.91% | +4.83%、+3.15% | 命令数は全体に減り、QuickJS の時間も 1〜2% 減る（2026-12-18、下の節） |
| EPILOGUE_ADD（x64） | +0.32% | — | — | 全体に効く（upstream の #15674 と同じ） |
| STACK_SLACK（aarch64） | — | +0.34% | +0.32%、+0.64% | 全体に効く |
| CMP_CONST（aarch64） | — | −0.00% | +1.76%、+1.30% | QuickJS に効く |
| SMALL_BR_TABLE | +0.09% | +0.02% | +1.07%、+0.70% | QuickJS に効く |
| MASK_CMP | +0.03% | −0.01% | +0.47%、+0.43% | QuickJS に効く |
| CMN（aarch64） | — | +0.08% | +0.12%、+0.17% | 小さく効く（hashset +2.27%） |
| ONE_SP（aarch64） | — | −0.51% | −0.63%、−1.28% | 命令は増えるが、サイクル数は QuickJS で −0.91%、−1.90%、zstd -T1 で −3.23% |
| DUP_RETURN | +0.07% | +0.02% | 0、0 | 関数呼び出しの多いコードだけ（upstream の計測で fib −14.5%） |
| TEST_BAND | +0.03% | +0.00% | 0、0 | 測れるほど効かない（shootout-switch だけ） |
| LSE_SWP（aarch64） | — | +0.03% | 0、0 | ここでは測れない（ロックの取り合いで効く） |

全部切ると、Sightglass の命令数は x86_64 で +1.32%、arm64 で +0.87% になる。

- このときに外した変更は無い（TEST_BAND と MASK_CMP は 2026-12-19 に外した）。DUP_RETURN は Sightglass では効かないが、Ayu のベンチのような小さい関数の再帰で効くので残した。TEST_BAND と LSE_SWP は、効く箇所で命令を減らすだけで、増やす箇所は無い。
- arm64 のサイクル数は、命令数がほぼ同じでも数 % 動く。CMN を切ると zstd のサイクル数が −3.5% になったが、M5 で交互に走らせると切ったほうが速くはならなかった（zstd +5.8%、QuickJS +1.2%、負荷 8 前後）。コードの並びが変わった影響と見て、サイクル数は命令数が動かない変更（ONE_SP）にだけ使った。
- x86_64 のランナーはカウンタが無く、時間のばらつきが大きい（zstd -T1 はどの変更を切っても +3〜9%）ので、判断に使っていない。

## レジスタ割り当てで、分岐の先にある値を軽く見る（2026-12-18）

regalloc2 は、退避（spill）する値を重みで選ぶ。重みは、その値を使う場所のループの深さだけで決まる。インタプリタのループでは、約 250 個ある処理がどれも同じ深さなので、1 つの処理でしか使わない値のために、毎回の振り分けで使う値（バイトコードの位置など）が退避されていた。

`cranelift-regalloc-frequency.patch` は、各 block がループの周回のうちどれだけの割合で実行されるかを見積もり（分岐では、ループに残る行き先へ均等に分ける）、元の重みにその割合の平方根を掛ける。`GREENT_CRANELIFT_REGALLOC_FREQ=0` で切れる。

切ったときの増え方（+ はこの変更が減らしている。Apple M5 Pro、20 回ずつ交互に実行、各回の比の中央値、[ ] は 99% 区間）:

| | 時間 | サイクル数 | 命令数 |
| --- | --- | --- | --- |
| QuickJS typescript | +3.40% [+2.53, +4.22] | +3.59% | +5.22% |
| QuickJS raytrace | +4.71% [+3.52, +5.59] | +4.69% | +2.97% |
| zstd -12 -T1 | 判断できない（+2.90% [−0.45, +7.54]） | +2.16% | +0.11% |

Sightglass の標準スイート 29 本の命令数では、平均はほとんど変わらない（x86_64 −0.03%、arm64 −0.17%）。

- 減るもの: x86_64 の tinygo-regex +5.94%、rust-protobuf +1.00%。
- 増えるもの: x86_64 の hex-simd −6.05%、wat-bytecode-interp −2.01%、kotlin-richards −1.17%。arm64 の tinygo-regex −3.77%（1 つの関数だけで増える）。

試して採らなかった式:

- 重みを丸ごと割合に比例させる: 分岐の無いコードでも値の優先順位が変わり、arm64 の shootout-xchacha20 の命令数が 5% 増えた。
- 割合をそのまま掛ける（平方根にしない）: QuickJS の命令数の減りが 1.3% と 0.5% に縮んだ。
- 平方根の下限を 1/4 にする: tinygo-regex は良くなるが、QuickJS の減りが 1.0% と 0.6% に縮んだ。

## 命令数が減っても速くなるとは限らない（2026-12-18）

EDGE_SINK の時間を測った。QuickJS の typescript は、切ると命令数が 3.02% 増えるが、時間は −0.49% [−1.11, +0.33]。raytrace は 2.23% に対して +0.43% [−0.54, +1.13]。コードの位置が 1 通りでは、どちらも差は確認できない。REGALLOC_USES を入れて 8 通りの位置で平均すると、切ったときの時間は x86_64 で +1.24%（typescript）と +1.77%（raytrace）、arm64 で +2.37% と +1.64% なので、速くする変更と言える。これからの変更は、命令数だけでなく時間も測って判断する。

コードの位置がずれるだけでも時間は変わる。関数の先頭に nop を 0〜3 個足すと、shootout-sieve、shootout-switch、wat-bytecode-interp のサイクル数は 11% 前後動いた。小さい差は、位置をずらした平均で比べる。

ループの先頭を 16 バイト境界に揃える変更も試したが、採らなかった。位置を 4 通りずらした平均のサイクル数で、Sightglass は −0.52%（ほとんどが hex-simd の −17.2%。同じ設定どうしの差は +0.15%）、QuickJS の typescript は +1.03%、raytrace は差を確認できなかった。

## Cranelift の変更を 1 個ずつ時間で測り直す（2026-12-18）

2026-12-13 の表は命令数で測っていた。既定で有効な変更を 1 個ずつ切り、時間とサイクル数で測り直した（Apple M5 Pro、`GREENT_LLVM` なし）。関数の先頭に nop を 0〜3 個足した 4 通りの位置の平均を、位置と順番を混ぜて 5 回ずつ比べた。+ は、切ると遅くなる（その変更が効いている）。

切ると遅くなったもの:

| 変更 | QuickJS typescript、raytrace の時間 | Sightglass のサイクル数（hex-simd を除く 28 本の平均） | 大きく動いたもの |
| --- | --- | --- | --- |
| REGALLOC_FREQ | +4.87%、+5.90% | 差なし | |
| ONE_SP | 差なし、+4.21% | +1.78% | 再帰の `fib` の時間 +34.8%、rust-wasmprinter +19%、cm-online-stats +15% |
| INLINE_COPY | 差なし | +1.49% | rust-wasmprinter +14%、tinygo-regex +9% |
| THREADED | typescript のサイクル数 +3.20%、raytrace は差なし | 差なし（+1.13% [−0.34, +3.63]） | wat-bytecode-interp +24% |
| DUP_RETURN | 差なし | 差なし | `fib` の時間 +4.1% |
| STACK_SLACK | 差なし | 差なし | `fib` の時間 +4.4% |

- 単独では差を確認できなかったもの: EDGE_SINK、SMALL_BR_TABLE、CMP_CONST、MASK_CMP、CMN、TEST_BAND、REMAT_LOOP_EXIT、JUMP_THREADING。QuickJS の時間は同じ設定どうしでも 1% ほどずれるので、それより小さい効果は見えない。
- この 8 個に DUP_RETURN と STACK_SLACK を加えた 10 個をまとめて切っても、QuickJS の時間は typescript +1.26% [−0.64, +3.22]、raytrace −1.83% [−6.27, +0.79]、Sightglass は +0.15% [−0.57, +0.80] で、差を確認できなかった。命令数は QuickJS で 6.23% と 4.92% 増えた。
- JUMP_THREADING は、入れたときに Ayu の JSON の読み込みが 403.9 ms から 372.8 ms になっている。ここで測ったプログラムには、その形が少ない。
- 14 個全部を切ると、QuickJS の時間は +10.6% と +12.3%、Sightglass は +3.94%。
- 未計測: EPILOGUE_ADD（x64）、LSE_SWP（ロックの取り合いで効く）。x86_64 の時間は、次の節で測った。

## レジスタ割り当てで、何度も使う値を残す（2026-12-18）

直前までの変更をすべて有効にした x86_64 の QuickJS は、REGALLOC_FREQ・JUMP_THREADING・MASK_CMP・EDGE_SINK のどれか 1 つを切るだけで 4〜8% 速くなった。原因はこの 4 つではなく、レジスタ割り当てにある。退避の重みは、使う場所ごとの重みの合計を、値が生きている範囲の長さで割ったもの。関数全体で 1,000 回以上使う Wasm メモリの先頭アドレスは、範囲が長いので重みが小さく、レジスタを取られて、インタプリタの関数の 1,527 か所でスタックから読み直されていた。4 つのどれかを切ると、たまたまレジスタに残っていた。

`cranelift-regalloc-many-uses.patch` は、使う回数が 50 回を超える値の重みに、(回数 ÷ 50) の 2 乗を掛ける（上限 1,024 倍）。`GREENT_CRANELIFT_REGALLOC_USES=0` で切れる。

この変更による時間の増減（− は速くなった。CI のランナー、関数の先頭に nop を足した 8 通りの位置の平均と標準誤差）:

| | x86_64（AMD EPYC 7763） | arm64（Neoverse-V3） |
| --- | --- | --- |
| 同じ設定どうし（typescript、raytrace） | +0.01 ±0.36%、−0.88 ±0.60% | +0.50 ±0.15%、0.00 ±0.11% |
| QuickJS typescript | −15.52 ±1.59% | −0.63 ±0.27% |
| QuickJS raytrace | −10.59 ±1.68% | −1.43 ±0.22% |
| zstd -T1 | 判断できない（+0.09 ±2.04%） | 判断できない（+1.13 ±1.05%） |

Sightglass の 29 本の命令数は、平均で x86_64 が −0.23%、arm64 が −0.24%。

- 減ったもの: tinygo-regex（x86_64 −5.79%、arm64 −7.10%）、x86_64 の starlingmonkey-markdown −2.17%。
- 増えたもの: 最大で x86_64 の shootout-xchacha20 の +0.71%。

代わりに、スタックの使用量が増える。退避する値が増えるので、QuickJS のインタプリタの関数が 1 回の呼び出しで使うネイティブのスタックは、x86_64 で 704 バイトから 880 バイトに、epoch チェックで割り込む設定では 1,568 バイトから 1,712 バイトになった。後者では、JS の深い再帰が `RangeError` になる前に Wasmtime の上限（512 KiB）に当たったので、上限を 1 MiB に広げた。ファイバーのスタックは 2 MiB のままで、残りの 1 MiB がホスト関数の分になる。

300 回以上か 500 回以上で一律に 16 倍にする式も、x86_64 の QuickJS では同じくらい速かった。arm64 の QuickJS と tinygo-regex にも効く、なめらかな式を選んだ。値の範囲を分割する回数の上限を 2 から 16 に増やしても、読み直しは減らなかった。

## ループの変数の次の値をループの出口で作り直さない（2026-12-13）

Cranelift の elaboration は、`x + 4`（定数との足し算などの安い値）を、定義された block と違う block で使うとき、使う block ごとに作り直す。`x` がループの変数で `x + 4` がその次の値だと、ループを抜けた直後で作り直すために `x` と `x + 4` の両方が戻り辺をまたいで生き続け、ループの中にレジスタ間の mov が増える。`cranelift-remat-loop-exit.patch` は、この場合だけ作り直さずに次の値をそのまま使う。条件は、使う block がループに直接支配されていること（jump だけの block を挟んでもよい）と、値がループの先頭 block の引数から作られていること。Cranelift の return 経路の作業（上流の Zulip で相談中）で作った試作 `remat3` である。

大きいループでは、値を生かしておくとスタックに追い出される。QuickJS のインタプリタのループでは、実行命令数が typescript で 2.6%、raytrace で 1.5% 増えた。そこで、block が 16 個以下のループだけに効かせる（`GREENT_CRANELIFT_REMAT_LOOP_EXIT_MAX_BLOCKS`。`GREENT_CRANELIFT_REMAT_LOOP_EXIT=0` で切る）。

上の節と同じ方法で測った（切ったときの増加。+ は効いている）。

| | Sightglass x86_64 | Sightglass arm64 | QuickJS typescript / raytrace（arm64） | zstd（arm64） |
| --- | ---: | ---: | ---: | ---: |
| すべてのループ | +0.33% | +0.44% | −2.59% / −1.46% | +0.23% |
| block 16 個以下のループ | +0.34% | +0.48% | +0.00% / −0.01% | +0.23% |

効いたもの: libsodium-hash3 +5.0%、hex-simd +4.8%（arm64）、keygen +2.2〜2.5%、rust-protobuf +1.8〜2.0%。悪くなったもの: shootout-switch −0.3%。

### 外した（2026-12-19）

`cranelift-remat-loop-exit.patch` と、`icmp (band a b), 0` を `test a, b` や `tst a, b` にする変更（`GREENT_CRANELIFT_TEST_BAND`）を、時間の差が無いので外した。パッチが減れば、Wasmtime のバージョンを上げるときの手間も減る。下の数字は切ったときの増え方（+ は効いている）。

| | 2 つとも切る | 同じ設定どうし |
| --- | ---: | ---: |
| QuickJS typescript の時間、x86_64（AMD EPYC 9V45、16 通りの位置） | −0.07% ±0.51 | +0.29% ±0.51 |
| QuickJS raytrace の時間、x86_64（同じ） | −0.54% ±0.52 | −0.06% ±0.35 |
| QuickJS typescript の時間、arm64（Apple M5 Pro、4 通りの位置） | −0.47% [−1.33, 0.00] | −0.24% [−0.59, +0.25] |
| QuickJS raytrace の時間、arm64（同じ） | −0.40% [−0.84, −0.02] | +0.05% [−0.58, +0.56] |
| Sightglass のサイクル数、arm64（同じ。hex-simd を除く 28 本の平均） | −0.26% [−1.16, +0.41] | −0.17% [−0.76, +0.36] |

命令数は上の表のとおり減っていたが、サイクル数には出なかった。libsodium-hash3 は `REMAT_LOOP_EXIT` を切ると命令数が 5% 増え、サイクル数は +0.4% だった。hex-simd は同じ設定どうしでも 5% ずれるので判断できない。x86_64 の Sightglass は命令数しか測っていない。

### MASK_CMP も外した（2026-12-19）

`GREENT_CRANELIFT_MASK_CMP`（上位ビットの比較を、マスクでなくシフトでする）も外した。QuickJS の命令数は 0.4% 減るが、x86_64 では遅くなっていた。下は切ったときの時間の変化（− は、入れていると遅くなっていたという意味。CI のランナーで、8 通りのコードの位置の平均を取り、ランナー間の平均 ± 標準誤差を出した）。

| | QuickJS typescript | QuickJS raytrace | zstd -T1 |
| --- | ---: | ---: | ---: |
| x86_64（12 台、CPU 5 種類） | −1.25% ±0.17 | −1.40% ±0.16 | −0.35% ±0.43 |
| 同じ設定どうし | −0.19% ±0.11 | +0.27% ±0.18 | −0.39% ±0.33 |
| arm64（4 台） | +0.23% ±0.25 | +0.27% ±0.04 | −0.55% ±0.95 |
| 同じ設定どうし | −0.13% ±0.12 | 0.00% ±0.02 | −0.23% ±1.44 |

arm64 では約 0.25% 得をしていたが、パッチを持ち続けるほどではない。

JUMP_THREADING も同じ方法で測り、残すことにした。MASK_CMP と一緒に入っていると x86_64 の QuickJS が約 1% 遅く見えたが、MASK_CMP が無ければ遅くならない。下は、どちらも MASK_CMP を切った状態で、JUMP_THREADING を切ったときの時間の変化（+ は効いている）。JSON は、Ayu の `std/json` で 400 件の構造体の配列を 30,000 回読み書きする。

| | Ayu の JSON の読み込み | Ayu の JSON の書き出し | QuickJS typescript | QuickJS raytrace | zstd -T1 |
| --- | ---: | ---: | ---: | ---: | ---: |
| x86_64（12 台） | +26.73% ±0.81 | +6.44% ±0.15 | +0.03% ±0.26 | +0.77% ±0.16 | +0.06% ±0.40 |
| arm64（4 台） | +13.70% ±0.01 | +4.91% ±0.01 | +3.19% ±0.03 | +3.10% ±0.37 | −0.19% ±0.52 |

## 1 回目は Cranelift、2 回目からは LLVM（`GREENT_TIER`、2026-12-18）

LLVM のコードは速いが、コンパイルに時間がかかる（QuickJS で CPU 約 17 秒）。そこで `--features llvm` でビルドした greent は、既定で次のように動く。

1. 1 回目は Cranelift でコンパイルしてすぐ動かす。
2. CLI が別のプロセス（`greent __tier`）を起動する。このプロセスは、1 回目の実行が終わってから（長い実行では 10 秒たってから）LLVM でコンパイルし、キャッシュに置く。優先度は下げてある。
3. 次の実行からは、キャッシュにある LLVM のコードを使う。

- `GREENT_TIER=false` で切れる。`GREENT_LLVM` を指定したときも切れる（`true` は最初から LLVM、`false` は Cranelift のまま）。
- GC の型か例外を使うモジュールは、関数の多くを LLVM が扱えないので対象にしない。末尾呼び出しなどで LLVM 用の Engine が受け付けないモジュールには印（`.notier`）を付け、次からは試さない。
- 同じモジュールを同時に何本動かしても、コンパイルするのは 1 つだけ（`.tier` のロック）。
- 組み込みで使うときは、`Program::tier_pending` が true なら `Program::tier_up` を別のスレッドかプロセスで呼ぶ。
- 動いている途中の関数は差し替えない。1 回しか動かさないプログラムは速くならない。

Apple M5 Pro で、ネイティブと交互に 7 回動かした中央値（コードはキャッシュ済み、負荷 7〜11）:

| | ネイティブ | Cranelift | LLVM |
| --- | ---: | ---: | ---: |
| zstd -12 -T1 | 1,020 ms | 1,550 ms（1.52x） | 1,306 ms（1.28x） |
| zstd -12 -T8 | 286 ms | 463 ms（1.62x） | 430 ms（1.51x） |
| QuickJS typescript | 3,886 ms | 4,868 ms（1.25x） | 4,055 ms（1.04x） |
| QuickJS raytrace | 771 ms | 1,110 ms（1.44x） | 1,015 ms（1.32x） |

pingpong、spawn、Mandelbrot は変わらない。

実行の終わりを待つのは、すぐにコンパイルを始めると、優先度を下げても 1 回目が遅くなったから（QuickJS raytrace、5 回の中央値）:

| | 1 回目 | 2 回目 |
| --- | ---: | ---: |
| 切ったとき | 1.21〜1.26 秒 | 1.13 秒 |
| すぐ始める | 1.73 秒 | 1.04 秒 |
| 終わってから始める（採用） | 1.28 秒 | 1.03 秒 |

### トラップの位置

LLVM のコードには wasm の位置の表が無く、トラップの報告に出る位置が全部同じ間違った値（関数の置き場所の先頭付近）になっていた。既定で LLVM のコードを使うようになったので直した。

- 命令ごとに、wasm のモジュール内の位置を LLVM のデバッグ情報の「行番号」として付ける。コンパイルした後、オブジェクトの `.debug_line` から読み戻し、`ExternalCode::srclocs` で Wasmtime に渡す（`patches/wasmtime-external-srclocs.patch`）。
- トラップ用の命令は wasm の命令ごとに別にした。関数の中に割り算が 2 つあっても、どちらで止まったかが分かる。
- LLVM が複数の命令の分を 1 つにまとめたコードには行番号が無く、位置は「不明」になる。
- 実行命令数の変化は zstd と QuickJS で 0.1% 以内、サイクル数とコンパイル時間の差は測定のぶれに収まった。キャッシュのファイルは QuickJS で 2.13 MB から 2.46 MB、zstd で 0.94 MB から 1.14 MB になる。

### 信頼できないモジュール

上の「なぜ安全か」に書いた LLVM の弱い点（NaN のビット列、トラップ直前のストア、Cranelift ほど検証されていないこと）は、2 回目からの実行に当てはまる。信頼できないモジュールを動かすときは `GREENT_TIER=false` にする。
