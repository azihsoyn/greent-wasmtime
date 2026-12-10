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
| 3 | 新しい仕様（`thread_local` な global、`waitqueue`）に追いつく。wasmparser と wast へのパッチが要る | この文書（component の組み込み関数は未着手） |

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

## 段階 3：waitqueue と thread_local な global

wasm-tools 0.264 は新しい仕様を読めないので、wasm-tools の crate を `vendor/wasmtime-src/wasm-tools/` に置いてパッチ（`patches/wasm-tools-shared-everything-threads.patch`）を当て、Wasmtime と greent の両方から `[patch.crates-io]` で使う。

### waitqueue の表現

waitqueue は GC オブジェクトを持たない。`waitqueue.new` はプロセス全体で一意なキー（1 から 2³¹−1）を i31 の形の参照（`VMGcRef::from_i31`）にして返す。

- 読み書きにバリアが要らない。フィールド・global・table の値はただの `i32` の load / store
- 別の型の階層（top は `waitqueue`、bottom は `nowaitqueue`）。`eq` の部分型ではないので `ref.eq` は使えない
- ホストからは i31 の `anyref`（`Ref::Any`）に見える
- キーを使い切ると `waitqueue.new` は trap する

### wait と notify

| 命令 | オペランド（下から） |
| --- | --- |
| `struct.wait` | オブジェクト、queue、期待値、timeout |
| `array.wait` | 配列、queue、添字、期待値、timeout |
| `global.wait` | queue、期待値、timeout |
| `table.wait` | queue、添字、期待値、timeout |
| `memory.wait32` / `memory.wait64` | queue、アドレス、期待値、timeout |
| `waitqueue.notify` | queue、数 |

wait は 0（notify された）、1（値が期待値と違った）、2（timeout）を返す。timeout が負なら無期限に待つ。参照型の場所（`eqref` のフィールドなど）は生の参照を比べる。

- Cranelift は場所のアドレスを計算し、境界と null を検査してから一度その場所を読む（範囲外を guard page で落とす場合でも、ここで wasm の trap になる）。そのあと libcall `waitqueue_wait32` / `waitqueue_wait64` を呼ぶ
- shared でない場所（型・global・table・memory はどれも静的に分かる）への wait は `atomic wait on non-shared memory` の trap にする
- 既定では、プロセス全体の `ParkingSpot` をキーで引いて OS スレッドを止める。`Store::set_waitqueue_parker` で `WaitqueueParker` を渡すと、libcall は `block_on!` でその future を待つ

### greent での扱い

greent はランごとに `Parker` をもう 1 つ持ち（メモリの wait とはキーが別）、すべてのストアに `set_waitqueue_parker` で渡す。

- waitqueue で待つ green thread はワーカーを手放す（OS スレッドを止めない）
- greent はすべてのメモリを shared にして動かすので、もとは shared でなかったメモリへの `memory.wait32` / `memory.wait64` は、解析（`src/rewrite.rs`）で Wasmtime と同じ trap に置き換える（`memory.atomic.wait` と同じ）
- `stop` は waitqueue の waiter もすべて起こす。待ちの条件に `stopped` を含めるので、`stop` と入れ違いに寝ることはない。止められたランの wait は `stopped_error` で終わる

### thread_local な global

`(global thread_local ...)` は shared な関数から読み書きできる、スレッドごとの global。greent はもともと、すべてのメモリが shared なモジュールの mutable で shared でない global をスレッドごとに持っている（`VMStoreContext` の thread_globals）ので、greent 側の変更は要らない。Wasmtime では `GlobalType::is_thread_local()` を足し、import は `thread_local` が一致しないと link できない。

### 新しく足した検査

- shared な関数は、shared でない struct・array・関数・型の具体型を参照できない（wasmparser）
- shared な定数式は shared でない global を読めない（wasmparser。前は Wasmtime の `check_shared_const_expr` だけだった）
- shared な関数は、shared でないデータセグメントを `memory.init`・`data.drop`・`array.new_data`・`array.init_data` で使えない（Wasmtime のコード生成で拒否する）
- 参照型の shared な global に `global.atomic.*` を使えるようにした（wasmparser 0.264 は shared でない `anyref` の部分型しか受け付けなかった）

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
  - 参照型の shared な global（`eqref`）の `xchg`・`cmpxchg`・`get` も見る
- `waitqueue.wast`：global・table・memory（32/64 ビット、アラインメントと範囲外）・struct・array の wait の 3 通りの戻り値、null と範囲外の trap、shared でない場所への wait の trap、要素セグメントで作った waitqueue、shared なデータセグメント、shared な関数から shared でないデータセグメントを使うモジュールの拒否
- `thread-local.wast`：shared な関数から `thread_local` な global を読み書きする。`thread_local` が違う import は link できない
- greent の `tests/embed.rs`
  - 8 スレッドが shared な global に `global.atomic.rmw.add` で 1 万回ずつ足すと 8 万になり、shared でない global は各スレッドで 1 万のまま
  - 例外を使うモジュールが shared な global を定義すると、`Program::new` が断る
  - 3 つの green thread が shared な global の waitqueue で待ち、main が `waitqueue.notify` するとすべて 0（notify された）で起きる（ワーカー 1 つ）
  - 誰も notify しなくても、main が返ればランが終わり、待っている green thread が残らない（ワーカー 1 つと 2 つ）
- Wasmtime の wast 全体（1,674 件）と greent の spec_wast（592 件）が通る

## 残り

- 段階 2：共有する GC ヒープ。これで shared な struct・array をスレッド間で渡せ、Ayu のモジュールでも shared なインスタンスを使える
- component の組み込み関数（`thread.spawn-ref`・`thread.spawn-indirect`・`thread.available-parallelism`）
- waitqueue のキーはプロセス全体で 2³¹−1 個までで、使い回さない（GC オブジェクトにすると回収できるが、段階 2 の共有 GC ヒープが要る）
- 要素セグメントの `shared` はテキスト形式では裸のキーワード（`(elem shared ...)`）にした。提案の文面はまだ書き方を決めていない
