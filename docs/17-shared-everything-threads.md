# shared-everything-threads（2026-12-10）

## 目的

[shared-everything-threads](https://github.com/WebAssembly/shared-everything-threads)（以下 SET）は、メモリ以外のもの（global、table、関数、GC の struct と array）も `shared` にしてスレッド間で共有できるようにする提案（Phase 1）。greent ではこれをリファレンス実装として動かし、Ayu が試験的に SET を出力できるようにする。

Wasmtime は 2026-11-13 の PR #15265 で SET のフラグを外していて、コード生成はどの命令も未実装だった。greent では Wasmtime へのパッチ（`patches/wasmtime-shared-everything-threads.patch`）で実装した。

## 段階

| 段階 | 内容 | 状態 |
| --- | --- | --- |
| 1 | GC を使わない部分：shared な型・global・table、global と table の atomic 命令、`pause`、`ref.i31_shared` | この文書 |
| 1 | struct と array の atomic 命令（ストアごとの GC ヒープの上で） | この文書 |
| 2 | すべてのスレッドのストアで 1 つの GC ヒープを共有する（最初は回収なし、次に greent のスケジューラで全スレッドを止める GC） | 未着手 |
| 3 | 新しい仕様（`thread_local` な global、`waitqueue`）に追いつく。wasmparser と wast へのパッチが要る | 未着手 |

## 型

shared な型と shared でない型は別の階層だが、実行時の表現は同じにした。

- 抽象型は `WasmHeapType::Shared(WasmAbstractHeapType)` で表す。`unshared()` は shared を外した型を返す
- 表現を決めるコード（GC 参照かどうか、top・bottom など）は `unshared()` した型を見る
- 部分型の判定では、まず shared かどうかが同じかを確かめ、そのあと `unshared()` した型どうしを比べる
- 具体型（`(type (shared (struct ...)))`）が shared かどうかは、型の登録先の `composite_type.shared` で決まる
- `Global` と `Table` に `shared` を持たせた。公開 API では `GlobalType::is_shared()` と `TableType::is_shared()`、`HeapType::Shared` と `HeapType::is_shared()` を足した

## コード生成（Cranelift）

| 命令 | 生成するコード |
| --- | --- |
| `global.atomic.get` / `set`（`i32`・`i64` の mutable な global） | `atomic_load` / `atomic_store` |
| `global.atomic.rmw.*`（`i32`・`i64`） | `atomic_rmw` / `atomic_cas` |
| 参照型の global の `global.atomic.*`、immutable な global の `get` | ふつうの読み書きを `fence` で挟む。`cmpxchg` は生の参照を比べて、等しければ書く |
| `table.atomic.*` | ふつうの `table.get` / `table.set` を `fence` で挟む（`cmpxchg` も同じ） |
| `struct.atomic.*` / `array.atomic.*`（`i8`・`i16`・`i32`・`i64` のフィールド） | フィールドのアドレスに `atomic_load` / `atomic_store` / `atomic_rmw` / `atomic_cas`。`i8`・`i16` は幅を合わせて符号拡張かゼロ拡張する |
| 参照型のフィールドの `struct.atomic.*` / `array.atomic.*` | ふつうの読み書き（GC のバリア付き）を `fence` で挟む |
| `pause` | 何も出さない（スピン待ちのヒントなので、何もしなくても正しい） |
| `ref.i31_shared` | `ref.i31` と同じ |

GC オブジェクトのフィールドは大きさの境界に揃えて並んでいる（`crates/environ/src/gc.rs` の `field`）ので、整数のフィールドにはそのまま機械の atomic 命令を使える。

`acqrel` の命令も `seqcst` と同じコードにした。強い順序で実装しても正しい。

### 参照型が atomic でない理由

参照型の読み書きには GC のバリア（DRC の参照カウントなど）が付くので、1 命令の atomic にできない。いまは GC ヒープがストアごとにあり、スレッドが同じ GC オブジェクトを触ることはない。段階 2 で GC ヒープを共有するときに、回収しない GC（バリアが無い）から始めて、そこで機械の atomic 命令に替える。

## 検証

wasmparser 0.264 は、shared な状態を初期化する定数式が shared でない global を読むことを検査しない。Wasmtime のモジュール変換（`module_environ.rs` の `check_shared_const_expr`）で次を拒否するようにした。

- shared な global の初期値が、shared でない global を `global.get` する
- shared な table への active な要素セグメントの offset が、shared でない global を読む
- shared な要素型（`(ref null $f)` で `$f` が shared など）の要素セグメントの式が、shared でない global を読む

## greent での扱い

greent は既定で 1 つのインスタンスをすべてのスレッドで共有する（docs/09）。mutable な global はスレッドごとに `VMStoreContext` に置き、pinned register から読む。

- shared な mutable global はスレッドごとの global にしない。インスタンスの vmctx に置くので、すべてのスレッドが同じ値を読み書きする
- 解析（`src/rewrite.rs`）でも、shared な global はスレッドごとの状態として数えない。インスタンスを再利用するときに値を戻さない
- shared な global か table を定義するモジュールは、インスタンスを共有できない場合（例外を使う、メモリを定義する、共有を切っている）は実行を断る。スレッドごとのインスタンスでは、スレッドごとに別の値になってしまう
- Engine で `wasm_shared_everything_threads(true)` を常に有効にする
- このパッチで Wasmtime がモジュールを書き出す形式（`Global` と `Table` のフィールド）が変わった。Wasmtime が照らす版（`53.0.0-dev`）はパッチでは変わらないので、前の greent で作った事前コンパイル済みのモジュールを読むとパニックした。greent はコンパイル結果に `patches/` の中身から作った版（`build.rs` の `GREENT_PATCHES_HASH`）を付けるようにした。パッチが違う greent のものは、読まずにエラーで断る（ディスクのキャッシュはコンパイルし直す）

例外を使うモジュールは、例外オブジェクトがストアの GC ヒープにあるのでインスタンスを共有できない。Ayu は例外を使うので、Ayu のモジュールで shared な global を使うには段階 2 が要る。

## テスト

- 提案のリポジトリのテスト 11 件を `tests/misc_testsuite/shared-everything-threads/proposal/` に置いた。wast 264 の書き方に合わせて `acq_rel` を `acqrel` に直した
  - 10 件が通る（pinned register ありとなしの両方）
  - `shared-builtins.wast` は component の古い書き方（`canon thread.spawn`）で、今の wast では読めないので入れていない
- テストは spectest に無い global・table・関数（shared なものを含む）を import する。wasmtime-wast に `default_spectest_imports` を足し、SET のテストでは import された型そのものの既定値の項目を定義する。既定値の無い型（null でない参照）を import するモジュールは、検証だけする
- `tests/misc_testsuite/shared-everything-threads/atomic-values.wast`（greent が足した）：global・table・struct・array の atomic 命令が返す値と残す値、`i8`・`i16` の符号拡張とゼロ拡張、範囲外と null の trap。提案のテストはコンパイルが通るかまでしか見ていない
  - wasmparser 0.264 は、参照型の global の atomic 命令に shared でない `anyref` の部分型しか受け付けない（table は逆に shared なものだけ）。shared な global は shared な型しか持てないので、参照型の shared な global には atomic 命令が使えない。wasmparser を直すまで、このテストから参照型の global を外している
- greent の `tests/embed.rs`
  - 8 スレッドが shared な global に `global.atomic.rmw.add` で 1 万回ずつ足すと 8 万になり、shared でない global は各スレッドで 1 万のまま
  - 例外を使うモジュールが shared な global を定義すると、`Program::new` が断る
- Wasmtime の wast 全体（1,670 件）と greent の spec_wast（589 件）が通る

## 残り

- 段階 2：共有する GC ヒープ。これで shared な struct・array をスレッド間で渡せ、Ayu のモジュールでも shared なインスタンスを使える
- 段階 3：`thread_local` な global と `waitqueue`、component の `thread.spawn-ref` などの組み込み関数
- shared な関数（`(func shared)`）は型として受け付けるが、shared な関数から shared でない状態に触れないことの検査は wasmparser の範囲で、まだ見ていない
