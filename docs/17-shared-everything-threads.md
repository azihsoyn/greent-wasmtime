# shared-everything-threads（2026-12-10）

## 目的

[shared-everything-threads](https://github.com/WebAssembly/shared-everything-threads)（以下 SET）は、メモリ以外のもの（global、table、関数、GC の struct と array）も `shared` にしてスレッド間で共有できるようにする提案（Phase 1）。greent ではこれをリファレンス実装として動かし、Ayu が試験的に SET を出力できるようにする。

Wasmtime は 2026-11-13 の PR #15265 で SET のフラグを外していて、コード生成はどの命令も未実装だった。greent では Wasmtime へのパッチ（`patches/wasmtime-shared-everything-threads.patch`）で実装した。

## 段階

| 段階 | 内容 | 状態 |
| --- | --- | --- |
| 1 | GC を使わない部分：shared な型・global・table、global と table の atomic 命令、`pause`、`ref.i31_shared` | この文書 |
| 1 | struct と array の atomic 命令（ストアごとの GC ヒープの上で） | この文書 |
| 2a | 共有インスタンスの全ストアで 1 つの GC ヒープを共有する（回収なし） | この文書 |
| 2b | 全スレッドを止めて共有ヒープを回収する | この文書 |
| 3 | 新しい仕様（`thread_local` な global、`waitqueue`）に追いつく。wasmparser と wast へのパッチが要る | この文書 |
| 4 | component の組み込み関数（`thread.spawn-ref`・`thread.spawn-indirect`・`thread.available-parallelism`） | この文書（`shared` の spawn は並列に） |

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

DRC の参照カウントのようなバリアが付くコレクタでは、参照型の読み書きを 1 命令の atomic にできない。greent は段階 2a で copying コレクタに替えた。copying にはバリアが無いので、参照型の atomic 命令にも機械の atomic 命令を使う（段階 2a の節）。

## 段階 2a：共有 GC ヒープ（回収なし）

共有インスタンスのスレッドは、それぞれ自分のストアで動く（docs/09）。GC ヒープがストアごとにあると、あるスレッドが作った struct を shared な global に入れても、ほかのスレッドからはその参照の指す先が無い。段階 2a では、ランのすべてのストアで 1 つの GC ヒープを使う。

### コレクタを copying に替えた

greent は Wasmtime の `gc-drc`（参照カウント）だけを有効にしていた。DRC は読み書きのたびに参照カウントを atomic でない命令で書き換え、空きリストから割り当てるので、ストアの間で共有できない。copying（半空間をコピーするコレクタ。Wasmtime の既定）はバリアが無く、割り当てはポインタを進めるだけなので、共有ヒープの上でもそのまま動く。

Ayu のモジュールは線形メモリを自分の参照カウントで管理していて、GC ヒープに置くのは例外オブジェクトだけである。throw を 1,000 万回投げて捕まえるベンチ（M5 Pro、交互に 5 回ずつ）で、DRC の 1.29 秒が copying では 1.04 秒になった。

### 例外だけのモジュールの GC ヒープは最初の割り当てで作る

Wasmtime はインスタンスを作るときに GC ヒープを作る（予約の mmap）。ストアを捨てるときに munmap する。例外を使うがスレッドが一度も throw しない Ayu では、スレッドのインスタンスを新しく作るたびに、使わない GC ヒープの mmap と munmap が走っていた。インスタンスを作る時間の約 6 割と、ストアを捨てる時間のほとんどがこれだった。

- `Module::gc_heap_allocated_lazily`：struct と array の型を定義せず（`defines_gc_aggregates` が偽。割り当てるのは例外オブジェクトだけ）、copying collector で、GC ヒープの先頭が動きうる（`memory_may_move`）モジュールでは、インスタンスを作るときに GC ヒープを作らない。最初の割り当て（`retry_after_gc_async`）が作る
- ヒープが無いあいだ、`VMStoreContext::gc_heap_data` は 0 で埋まった静的な領域を指す。インライン割り当ては「bump + 大きさ ≤ 終わり（0）」が成り立たないので必ず libcall に落ち、libcall がヒープを作る
- この形のモジュールのコードは、割り当てのたびに `gc_heap_data` を読み直す（`readonly` と `can_move` を外す）。ヒープが無いうちに始まった関数も、ヒープができたあとはインライン割り当てに戻る
- 条件を満たさないモジュールは今までどおり。先頭が動かないヒープでは、コードが関数の入口で読んだ先頭を使い続けるので、先に作る必要がある（`ghsa-43j2-gcp4-m22g-dangling-gc-heap-base-pointer.wast`、`active-space-end-readonly.wast`。条件を外すとこの 2 つが落ちる）
- Ayu の `spawn_join(10000)` をインスタンスの使い回し無しで動かすと、1 ラウンドが約 16.5ms から 12.7ms になった（200 ラウンドの中央値、交互に 3 回ずつ）。使い回すときは変わらない。throw を 1,000 万回投げるベンチは 1.0 秒前後で変わらない
- `gc_heap_data` を 0 のままにすると、`exceptions-threads.wat` が 6 回中 6 回 segfault することを確かめた

### 共有ヒープの作り

- `wasmtime::SharedGcHeap::new(&engine, size)` が領域（greent では 1 GiB）を 1 回だけ確保する。場所は動かさず、大きくもしない。触っていないページはメモリを使わない
- `Store::set_shared_gc_heap` で、ストアの GC ヒープをその共有ヒープにする。各ストアは共有ヒープから 64 KiB ずつ塊を取り、その中でポインタを進めて割り当てる。塊を取るのは atomic な compare-and-swap 1 回
- Cranelift がインラインで割り当てるときに読むアロケータの状態（`gc_heap_data`）は、インスタンスの vmctx にあった。共有インスタンスの vmctx は全スレッドで 1 つなので、`VMStoreContext` に移した（pinned register から読む）。8 バイトの詰め物（`thread_globals_pad`）の場所を使ったので、`VMStoreContext` の大きさは変わらない
- GC オブジェクトは関数の参照を「ストアの表の番号」で持つ。この表（`FuncRefTable`）も共有ヒープで 1 つにした
- 領域は 2 つの半空間に分け、塊はそのうち片方（使っている方）から取る
- コレクタが copying か null（バリアが無い）なら、GC の参照の global・table・struct・array の atomic 命令は、32 ビットの生の値への機械の atomic 命令にする（`fence` と普通の読み書きの組み合わせだった）。読んだ参照はスタックマップに載せる。関数の参照（`funcref`）はポインタなので今までどおり

### greent での扱い

- 共有インスタンスで動き、GC ヒープが要るモジュール（GC の型か例外を使う）では、ランごとに共有ヒープを 1 つ作り、すべてのストアに渡す
- 例外を使うモジュールは、shared な状態（global・table）を持つときだけ共有インスタンスで動かす。持たないモジュール（いまの Ayu）は、今までどおりスレッドごとのインスタンスで、ストアごとのヒープを回収しながら動く
- スレッドのストアが共有インスタンスで throw すると、例外のタグに入るインスタンスの id が、builtin 用の代わりの値（`u32::MAX - 1`）になっていた。`catch` 側はフレームの vmctx から本当の id を引くので照合が合わず、例外が外へ抜けた。`get_instance_id` は代わりの値のときに動いている vmctx から本当の id を返し、例外のタグの検証も動いているインスタンスで行うようにした
- shared な global・table を持つモジュールで、スレッドごとの table のテンプレートを作れないときは、黙ってスレッドごとのインスタンスに落とさずエラーにする。テンプレートは table に書き込むモジュールのときだけ作る

## 段階 2b：共有ヒープの回収

使っている半空間から塊が取れなくなったストアが、全スレッドを止めて、生きているオブジェクトをもう片方の半空間へコピーする。

### Wasmtime 側（`wasmtime-shared-gc-heap.patch`）

- `SharedGcHeap::set_stop_the_world(f)`：組み込む側が「他のストアをすべて止めて、渡された回収を走らせ、再開する」関数を渡す。渡さなければ 2a と同じく回収しない
- 共有ヒープは、つながっているストアを登録しておく（`Store` が破棄されるときに外す）。回収では登録された全ストアの根を集める
  - wasm のスタック：中断中の green thread のストアは、activation（wasm に入った 1 回分の記録）と最後に wasm を出た位置を、fiber のスタックに退避している。`Backtrace::trace` はそれを見ないので、止まっている fiber（`parked_fiber`）の退避分も辿る
  - スレッドごとの mutable な global：`VMStoreContext` に置いているので、どのインスタンスの global からも見えない。GC の参照を持つスロットを根に足す（ストアごとのヒープでもこの漏れはあったが、そこではスレッドごとの global に参照型を置けなかった）
  - インスタンスの global・table（shared なものを含む）は、インスタンスを持つメインのストアが辿る
- 回収は、頼んだストアの copying ヒープの仕組みをそのまま使う。使っている半空間全体をコピー元に、もう片方をコピー先にして `gc` を走らせ、終わったら全ストアの塊を捨てる（次の割り当てで新しい塊を取る）
- 同じ参照を 2 つのストアが根に持つことがあるので、コピー先にある根は飛ばす
- `externref`（ホストが作るもの）は共有ヒープに置かない。中身の表がストアごとで、回収するストアからは片付けられない
- スレッドごとの mutable な global に GC の参照型を置けるようにした（funcref は今までどおり断る）。初期値の `ref.null` を null（0）の定数として扱う

### greent 側：全スレッドを止める

止める場所は、スタックマップ（どのスロットに GC の参照があるかの表）がある所でないといけない。greent の非同期プリエンプション（docs/10）はシグナルで wasm 関数の途中に割り込むので、そこにはスタックマップが無い。

- 非同期プリエンプションで動くとき（既定）は、epoch チェックがあるはずの場所（関数の入口とループの先頭）に GC の止まり場所（GC safepoint site）を置く。止まり場所は普段は nop の並び（aarch64 で 4 バイト、x86_64 で 5 バイト）で、回収のあいだだけ libcall `gc_safepoint` の呼び出しに書き換える。その呼び出しの戻り番地にはスタックマップがある
  - 止まり場所は引数を渡さない。トランポリンが、pinned レジスタのストアの文脈（`VMStoreContext::safepoint_vmctx`）から vmctx を読む。前は vmctx を渡していて、止まり場所ごとに vmctx を引数のレジスタに置くため、QuickJS の fib(32) で命令数が 7.7% 増えていた
  - 何も呼ばない関数の入口には置かない。そういう関数はループの周回ごとに各命令を高々 1 回しか実行しないので、ループの先頭の止まり場所だけで止まるまでの時間が抑えられる。入口に置くと、フレームを作らない葉の関数が作るようになり、fib(32) でサイクルが 9% 増えていた
  - Cranelift のブレークポイント用の命令（`patchable_call`）を使う。呼び出し先が全部のレジスタを保存するので、nop のあいだもレジスタの割り当ては変わらない
  - 止まり場所をまたいで使う参照は、回収で動くかもしれないので、スタックに置いて読み直す必要がある。前は、止まり場所が nop のままでも、値を作った所で書き、使う所で読んでいた。今は、止まり場所を「回収のあいだだけ飛ぶ分岐」にする。飛び先のめったに通らないブロックが、参照をスタックに書き、`gc_safepoint` を呼び、読み直して戻る。普段の道に残るのは nop だけになる（`patches/wasmtime-cold-safepoints.patch`、`GREENT_CRANELIFT_COLD_SITES=0` で無効）
    - 対象は、止まり場所だけをまたぐ参照。普通の呼び出しもまたぐ参照は、もともとスタックに要るので今までどおり
    - 参照の漏れが無い理由: またぐ参照はすべて、飛び先のブロックで書かれてスタックマップに載る。戻った後の使用は、SSA を作り直して、読み直した値と元の値の合流（φ）に置き換える
    - 効果（Apple M5 Pro、greent-tsc で作った Richards 1 回の中央値、オフとオンを交互に 9 回ずつ）: shared の型と共有ヒープで、1 スレッドは 40.5 → 31.8 µs、8 スレッドは 45.3 → 34.5 µs。スレッドごとのヒープは 30.5 µs のまま変わらない
    - 失うもの: 止まり場所ごとに離れたブロックが増える。Richards の関数を 60 組に複製したモジュールで、機械語が 5.7% 大きくなった。GC を使わないモジュールの機械語は変わらない
  - 書き換え後の呼び出しと書き換え前の nop は `.wasmtime.gcsafepoints` セクションに入れておく。`Module::set_gc_safepoints` は、ほかのスレッドが同じコードを走らせているあいだに書き換える
  - 書き換えのあいだ、コードは書き込めて実行できない状態になる。そこを走ったスレッドはフォールトする。Wasmtime のトラップハンドラー（シグナルでも Mach 例外でも）は、書き換えが終わるまで待ってから同じ命令をやり直させる。だから書きかけの命令は実行されない
  - ハンドラーが走るのが書き換えの終わった後のことがある。そのため「いま書き換え中か」ではなく「書き換えたことのあるコードか」で判断する
  - `gc_safepoint` は epoch の callback を呼ぶ。greent の callback はそこで yield するので、スレッドはスタックマップのある場所で止まる
- `GREENT_ASYNC_PREEMPTION=false` のときは、今までどおり epoch チェックで止める。LLVM で作ったコード（docs/12）と、epoch を切っているときは回収しない
- `GcGate` が「止まっていないストアの数」を数える。止まっているとみなすのは次のとき
  - そのスレッドのタスクが poll されていない。ファイバーは中断し終わっていて、wasm の activation はファイバーに退避されている（`trace_parked_fiber_roots` が辿る）。中断したのは wasm の外（ホスト呼び出し・libcall・epoch チェック・止まり場所）なので、フレームにスタックマップがある
  - ただし、シグナルが wasm 関数の途中で止めたタスク（`Park::Unsafe`）は止まっていないと数える。回収が待っていてもそのタスクは poll して動かし、止まり場所で止まるのを待つ
  - 回収が待っているあいだ、ほかのタスクは poll しない（`try_enter` が回収の後で起こす）
- 回収を待つあいだ、OS スレッドは止めない。回収を頼んだストアも、ほかのストアの回収を待つストアも、Wasmtime の中でファイバーを中断する（`StopTheWorld` は future を返す）
  - 回収待ちでワーカーが全部ふさがると、シグナルで止まったタスクを動かすワーカーがなくなって回収が終わらない。そのためワーカーを空けておく
- ファイバーの中断と再開のあいだ、Wasmtime は activation をストアの文脈とファイバーのあいだで入れ替える。そのため、中断・再開している最中のストアは止まっていないと数える
  - 前の作りはホスト呼び出しの入口（call hook）で数から外していた。中断の前に外れるので、回収が入れ替えの途中を読むことがあった。負荷をかけると、参照の更新漏れ（合計が合わない）と、fp が 0 のフレームを辿る assert が起きた
  - waitqueue の待ちは call hook と待ちの入口の両方で外していて、1 つ待つと数が 1 少なくなった。待っているスレッドを起こす前に回収が要ると、回収が終わらなかった
- ホスト関数の中にいるあいだも止まっているとみなす。対象は WASI の関数と、埋め込み側が `embed::outside_wasm` で包んだ部分。wasm からホストへ出るトランポリンが最後のフレームを store context に書くので、回収はそこから辿れる
  - ホスト関数の中でファイバーを中断するとき（`block_on` など）は、入れ替えの前に数え直す。回収が走っている最中なら、終わるまで OS スレッドを止めて待つ。回収はほかのスレッドを待たずに終わるので、ワーカーが全部ふさがっても止まらない
  - ホスト関数から wasm に戻るときも数え直す。回収が走っている最中なら終わるまで待つ。回収がまだ始まっていない（ほかのスレッドを待っている）なら、数え直して wasm に戻り、次の止まり場所で止まる
  - 包む部分は wasm を呼ばず、GC のオブジェクトにも触らない。WASI の関数は線形メモリとホストのファイルだけを扱う
  - 前の作り（call hook で外す）と違い、ファイバーを中断する前に数え直すので、回収が入れ替えの途中を読まない
- ファイバーの受け渡し（docs/06）は、1 回の poll の中でほかのストアのファイバーを動かす。受け渡された側は、その poll の数（OS スレッドごとに 1 つ）の中で動く
  - どう止まったか（外で止まった・シグナルで wasm の途中・回収中）は、ストアごとの記録に書く（`park_as`）。前は OS スレッドに 1 つだけで、受け渡しのあと最後に止まったストアの状態を、poll したタスクのものとして扱っていた。シグナルで止まったストアのフレームを辿って落ちたり、数が戻らず回収が終わらなかったりした
  - 受け渡すのは、wasm の外で止まったストアにだけ。回収が待っているあいだは受け渡さない
  - 前は回収するときに受け渡しを切っていた。QuickJS を GC を使うモジュールにすると、チャネルの往復が 0.93 µs から 1.4 µs になった。いまは差が無い（どちらも 1.0 µs）
- 回収を頼んだストアは次の順に進める
  1. `pending` を立てる
  2. 止まり場所を書き換える（epoch チェックで止めるときは epoch を進める）
  3. 数が 0 になったら回収する
  4. 止まり場所を nop に戻す
- 回収が待っているあいだにシグナルが来たスレッドは、yield せずに次の止まり場所まで進む
- 2 つのストアが同時に頼んだら、後の方は先の回収を待ってから割り当てをやり直す

### 確かめたこと

4 スレッドがそれぞれ 2,000 万個の struct を割り当てて捨てる（半空間 512 MiB の数倍）。そのあいだ、各スレッドは次の 3 つを持ち続ける：
- ローカル変数に 1,000 個のリスト
- スレッドごとの global に 1 個
- shared な table に 1 個

最後に全部の値を足して確かめた。ワーカー 1 本と 4 本で、どちらも 1 回の実行で 4 回回収して値が合う。回収のあとに生きていたのは約 128 KB で、リストの量と合う。

- 同じテストを 6 本同時に繰り返す（CPU を取り合う）と、前の作りでは 25 回以内に 6 本中 4 本が失敗した。今の作りでは 150 回とも通る
- waitqueue で待つスレッドがいるあいだに、main が回収の要る量を割り当て、回収のあとで起こすテストを足した。前の作りでは終わらない
- スレッドが WASI の `path_open` で FIFO を開こうとして止まっているあいだに、main が回収の要る量を割り当てるテストを足した。FIFO は書き手が開くまで `open` が返らず、テストは main が回収を終えてから書き手として開く。WASI の関数を包まないようにすると、回収がスレッドを待って 30 秒で失敗する
- 3 スレッドが `poll_oneoff` で 1µs ずつ眠り続ける（WASI の関数の中でファイバーを中断・再開する）あいだに、main が 200 万個のリストを持ったまま回収を繰り返すテストを足した。中断の前の数え直しを外してもこのテストは 12 回とも通った。入れ替えが危ないのは回収が根を読む最初の数 µs だけで、そのあとの再開は `try_enter` が回収の後まで止めるので、窓が狭くて当たらない
- このテストは、非同期プリエンプション（止まり場所）と epoch チェックの両方で、ワーカー 1 本と 4 本で流す。ワーカー 1 本では、シグナルが wasm 関数の途中でスレッドを止めるので、回収はそのスレッドが止まり場所に来るのを待つ。待たないようにすると 3 回とも失敗する（回収がフレームを辿るところの assert）のを確かめた
- vendor のテスト `tests/all/gc_safepoints.rs`
  - 止まり場所は書き換えるまで呼ばれない。書き換えると関数の入口とループの周回ごとに callback が呼ばれ、nop に戻すとまた呼ばれない
  - 3 スレッドが同じコードを走らせているあいだに 400 回書き換えても、計算の結果が合う
  - 最初の作りは、トラップハンドラーが「いま書き換え中か」で判断していた。フォールトの後でハンドラーが走るまでに書き換えが終わっていると、普通のフォールトとして扱って SIGBUS で落ちた

止まり場所で止める作りと epoch チェックで止める作りの速さ（Apple M5 Pro、4 スレッド、交互に測った中央値）：

| 負荷 | epoch チェック | 止まり場所 |
| --- | --- | --- |
| 共有の GC 配列（100 万要素）を 300 回足す（短いループ、9 回） | 304.3ms | 284.0ms |
| collatz で、共有の struct を読み書きする（9 回） | 577.8ms | 567.3ms |
| 2,000 万個の struct を割り当てて捨てる（回収あり、7 回） | 74.4ms | 77.2ms |

- 短いループほど差が出る。collatz のループは依存の連鎖で時間が決まるので差が小さい
- 回収の多い負荷では差がばらつきの中に収まる。回収のたびにコードの保護を 2 回切り替えて、命令キャッシュを消す

## 段階 3：waitqueue と thread_local な global

wasm-tools 0.264 は新しい仕様を読めないので、wasm-tools の crate を `vendor/wasmtime-src/wasm-tools/` に置いてパッチ（`patches/wasm-tools-shared-everything-threads.patch`）を当て、Wasmtime と greent の両方から `[patch.crates-io]` で使う。

### waitqueue の表現

waitqueue は GC ヒープのオブジェクト（`VMGcKind::WaitqueueRef`）で、プロセス全体で一意なキー（1 から 2³¹−1）を 1 つ持つ。`waitqueue.new` は libcall でキーを取り、オブジェクトを確保する（足りなければ回収してから）。wait と notify はオブジェクトからキーを読む。

- ほかの GC 参照と同じに扱う。フィールド・global・table の読み書きにはコレクタのバリアが付き、スタックマップにも載る
- 別の型の階層（top は `waitqueue`、bottom は `nowaitqueue`）。`eq` の部分型ではないので `ref.eq` は使えない
- ホストからは `anyref`（`Ref::Any`）に見え、型は `(shared waitqueue)`
- 使い終わったキーは使い回す。オブジェクトを持つヒープが、キーを `WaitqueueKeys` に記録しておき、次のときにプロセス全体の空きに返す
  - copying：回収のあと、コピーしなかった waitqueue のキー（共有ヒープでは全ストアの分）
  - DRC：参照数が 0 になって解放したとき
  - null：返さない
  - どのコレクタでも、ヒープを外すとき（ストアを捨てるとき）は全部。共有ヒープのキーは、共有ヒープ自身が消えるまで残る
- wait のあいだ、待っているフレームは queue を生かしておかない。その間に回収で死んだと分かっても、wait が終わるまでそのキーは使い回さない（`waitqueue::Waiting`）。使い回すと、新しい queue への `notify` が前の queue で待つスレッドを起こしてしまう
- 同時に生きている queue が 2³¹−1 個を超えると、`waitqueue.new` は trap する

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

## 段階 4：component の組み込み関数

component model は、SET のスレッドを作る組み込み関数を 3 つ決めている（CanonicalABI.md の 🧵②）。

- `thread.spawn-ref $ft`：shared な関数 `(ref null $ft)` と i32 を受け取り、その関数を新しいスレッドで呼ぶ。新しいスレッドの番号を返す
- `thread.spawn-indirect $ft $tbl`：関数を shared な table の番号で渡す。ほかは `spawn-ref` と同じ
- `thread.available-parallelism`：並列に動くと期待できるスレッドの数を返す。component のインスタンスが生きているあいだ変わらない

仕様では、spawn は `thread.new`（止まった状態のスレッドを作る）と `thread.resume-later`（動ける状態にする）を 1 回で行うものと書かれている。`shared` を付けない spawn は協調スレッド（決まった場所でだけ切り替わる）で、付けるとプリエンプティブで並列に動く。

### 実装（`wasmtime-component-spawn.patch`）

Wasmtime は component の協調スレッド（`thread.new-indirect` など、WASI 0.3 の一部）を実装済みで、SET の 3 つは「unsupported intrinsic」で断っていた。spawn をこの協調スレッドの上に作った。

- `thread.spawn-indirect`：`thread.new-indirect` の trampoline に `spawn` のフラグを足した。libcall は `thread_new_indirect` のあとに `thread_resume_later` を呼ぶ
- `thread.spawn-ref`：新しい libcall が関数の参照（`VMFuncRef` のポインタ）を受け取る。型は検証で決まっているので、`thread.new-indirect` がする型の確認は要らない。null なら `thread.new-indirect` の空の要素と同じ trap にする
- `thread.available-parallelism`：1 を返す。spawn したスレッドは呼んだストアの中で 1 本ずつ動くので、並列に動くのは 1 本
- wast は `thread.available_parallelism`（下線）しか読めなかった。component model の文面の書き方（`thread.available-parallelism`）も読めるようにした
- 仕様の `shared?` を読むようにした。バイナリ形式では opcode の直後に 1 バイト（0x00 か 0x01）が入るが、wasmparser 0.264 はこのバイトを読まず、型を必ず shared にしていた（仕様どおりのバイナリを読み間違える）
  - `shared` があるときだけ、組み込み関数の型と spawn する関数 `$ft` を shared にする。無いときはどちらも shared でない
  - `thread.spawn-indirect` の table も `shared` に合わせる。仕様の文面は table を常に shared としているが、shared な table には shared でない関数を入れられない

### `shared` の spawn を並列に動かす（`wasmtime-component-spawn.patch`）

`shared` の spawn で作るスレッドの関数は shared なので、触れるのは shared なもの（shared な memory・global・table、`thread_local` な global、`shared` の組み込み関数）だけ。そこで、関数のある core インスタンスを共有インスタンス（docs/09、`Config::pinned_store_context`）として別のストアに渡せば、component のインスタンスのストアに触れずに別の OS スレッドで動かせる。

- trampoline に `shared` を持たせ、`shared` の 3 つは別の libcall（`thread_spawn_ref_shared`・`thread_spawn_indirect_shared`・`thread_available_parallelism_shared`）にした
- この 3 つは別のストアのスレッドからも呼ばれる。ほかの libcall の入口（`enter_host_from_wasm`）は component のインスタンスのストアを `&mut` で取るので、別の入口 `enter_host_shared` を作った。動いているストア（pinned register から分かる）を使い、component のインスタンスを取るのは、それが component のストアのときだけ
- `thread.spawn-indirect shared` の table は読むだけにした（pinned store context では table を遅延初期化しないので、読むだけで済む）。型の確認は `thread.new-indirect` と同じ
- component の core モジュールは、スレッドごとに持つものを `thread_local` な global だけにした（`Module::component_core`）。別のスレッドで動くのは shared な関数だけで、shared な関数は検証で shared でない関数・global・memory・table に触れられない。そのため shared でない mutable な global と table は component のストアのスレッドだけが使い、スレッドごとに持たなくてよい。memory の種類も問わず共有できる
  - core モジュールだけを動かすときは今までどおり。wasi-threads では shared でない関数もすべてのスレッドで動くので、shared memory を持つモジュールの mutable な global はスレッドごとに持つ
- component の core モジュールの `thread_local` な global は、component のなかで重ならない slot を取る（`Module::thread_global_base`。component の変換の最後に、モジュールの順に割り当てる）。そのため、別のモジュールの core インスタンスどうしは 1 つの store context に収まる。ストアは最初のインスタンスで component 全体のぶんの場所を取り、GC の参照を持つ slot も component 全体のものを根として辿る（`Module::component_thread_globals`）。並列のスレッドのストアも全体のぶんを取る。スレッドの関数がほかの core インスタンスの shared な関数を呼ぶことがあるため。component が 2 回以上インスタンス化するモジュール（`Module::thread_global_copies`）は、インスタンスごとに slot の並びを 1 つずつ取る。場所はインラインの slot の後ろなので、全部 `thread_globals_overflow` に入る。インスタンスを作るとき、ストアはその並びの開始位置（overflow の先頭からのバイト数）を、そのインスタンス自身の最初の `thread_local` な global の `VMGlobalDefinition` に書く。値はストアの context にあるので、ここはほかに使っていない（`Module::thread_global_copy_offset`）。モジュールのコードは読み書きのたびにこの値を overflow のポインタに足す。1 回だけインスタンス化するモジュールはコードが slot の場所を直接持っているので、それより load が 1 回多い
- component のインスタンス化で core インスタンスを作るたびに、pinned store context が有効で、インスタンスを共有できる（`Module::check_shareable_instance`。GC ヒープが要るインスタンスは、ストアの GC ヒープが共有ヒープのときだけ）なら、ほかのストアがそのインスタンスを動かすのに要るもの（モジュールと `ThreadTemplate`）を core インスタンスに置く
- 公開 API：
  - `component::SharedThreadSpawner`：embedder が実装する。`spawn(SharedThread)` はスレッドを並列に動かして番号を返す。`available_parallelism()` は `thread.available-parallelism shared` の値
  - `Store::set_shared_thread_spawner`：そのストアで動く wasm の `shared` の spawn を、渡した spawner で動かす
  - `SharedThread::prepare(store)`：新しいストアに core インスタンスを adopt させ（`Store::adopt_shared_module`）、呼ぶ関数（`TypedFunc<i32, ()>`）と引数を返す
- spawner が無いとき、または core インスタンスを共有できないときは、今までどおり component のストアの協調スレッドにする。別のストアのスレッドからこの形になる spawn をすると trap する
- 別のストアのスレッドから呼ばれた `memory.atomic.wait32`・`wait64`・`notify` は、ストアのインスタンスの一覧ではなく、呼んだインスタンスの vmctx から shared memory を引く（`memory.grow` と同じ）。前は一覧を代わりの id で引いて panic していた
- pinned store context では、shared な table は要素の場所を変えずに伸び、新しい要素はほかのスレッドから見える前に埋まっている
  - 作るときに最大の大きさのぶん（最大が無いか 2^24 要素より大きいときは `SHARED_TABLE_ROOM` の 2^24 要素ぶん）の場所を取る。グローバルアロケータの 0 で埋まったメモリで、OS は触ったところから割り当てる。取った場所が伸ばせる上限で、それを超える `table.grow` は失敗する（-1 を返す。`table.grow` は失敗してよい）
  - `table.grow` は `table_grow` の代わりに `table_grow_shared` を呼ぶ。初期値を渡すので、host が新しい要素を埋めてから、`VMTableDefinition` に新しい大きさを書く（release で）。前はコンパイルしたコードが libcall から戻ったあとで埋めていたので、null を持たない型の table からほかのスレッドが null を読みえた
  - どのストアからでも、shared な table を伸ばすのは一度に 1 つ（libcall の中のロック）。shared memory と同じく、ストアの resource limiter には訊かない。訊くとロックを持ったままスレッドが止まりうるため
  - 読む側は大きさを読んでから要素を読む。table のアクセスにかかる Spectre のガード（既定で有効）が要素のアドレスを大きさに依存させるので、順番が入れ替わる CPU でもこの順に読む。ガードが無い設定では、伸びる shared な table の範囲チェックのあとに fence を入れる（x86 を除く）
  - continuation の table は場所を取らないので、今までどおり伸ばせない
  - これより前は、pinned store context では shared な table の `table.grow` は失敗していた。さらに前は、別のストアのスレッドから伸ばすと panic し、持ち主のストアから伸ばすと読んでいるスレッドが古い場所を読みえた
- 検証は、shared な関数の table を通す `call_indirect`・`return_call_indirect` を通す。table の要素の型を、同じく shared な `funcref` と比べる（upstream の wasm-tools と同じ）。前は shared でない `funcref` と比べたので通さず、`table.get`・`ref.cast`・`call_ref` で呼ぶしかなかった。型の確認と範囲の確認は shared でない table と同じで、`tests/misc_testsuite/shared-everything-threads/call-indirect.wast` が shared な関数とそうでない関数から確かめる
- `WaitqueueParker` を持つストアでは、shared memory の `memory.atomic.wait32`・`wait64` も parker で待つ（`block_on!`）。キーは atomic のホストのアドレスの最上位ビットを立てたもので、waitqueue のキー（31 ビット）と重ならない。`notify` も parker に回す。同じ memory を使うストアがすべて同じ parker を持つ必要がある
- `Store::set_blocking_hook`（`BlockingHook`）：ストアの wasm が wait（`memory.atomic.wait*`、`WaitqueueParker` の無い waitqueue の wait）で OS スレッドを止める前と、続ける前に呼ばれる。そのあいだストアは wasm を動かさず、wasm のフレームも変わらないので、共有ヒープの回収がそれを辿ってよい

### greent での扱い

- component の実行（`src/component.rs`）で、component のスレッドと SET（と、それが要る threads・shared memory・function references・GC）を有効にした
- component に `shared` の spawn があるときだけ pinned store context を有効にし、spawner を渡す。spawner は、スレッド 1 本ごとに greent の M:N executor（ワーカーは CPU の数）の green thread を作る。スレッドが初めて動くときに新しいストアを作り、そのストアにも spawner を渡す（spawn したスレッドからの spawn のため）
  - 待ち（`memory.atomic.wait*` と waitqueue の wait）はワーカーを手放す。component のストアとスレッドのストアすべてが 1 つの `Parker` を `WaitqueueParker` として持つので、どのストアの `notify` もほかのストアの待ちを起こす。タイムアウトは greent のタイマーで待つ
  - プリエンプションは module と同じく非同期プリエンプション（docs/10）で行う。最初の spawn でティッカーのスレッドを起こし、1 ms ごとに、タスクが待っているときだけワーカーにシグナルを送る。スレッドのストアはそこでワーカーを手放す（`yield_global`）。component のストアは手放さない（tokio のスレッドで動き、シグナルも届かない）
  - `GREENT_ASYNC_PREEMPTION=false` か、非同期プリエンプションの無いターゲットでは、今までどおり epoch で行う。ティッカーは 1 ms ごとに epoch を進め、スレッドのストアは epoch のチェックでワーカーを手放す
  - ファイバーのスタックは core と同じキャッシュ（`stack_cache`）から取る。ストアがスレッドごとなので、Wasmtime のストア内の再利用は効かない
  - 10,000 本の spawn と join は約 9 ms（起動を除く。OS スレッド 1 本ずつのときは約 140 ms）
  - スレッドの番号は 2^30 から数える。component のストアの協調スレッドの番号と重ならないようにするため
  - `thread.available-parallelism shared` は CPU の数を返す
  - pinned store context が component を断ったとき（pinned register の無いターゲット）は、pinned store context 無しで作り直し、協調スレッドで動かす。断られるのは `wasi:cli/run` の前（Engine・Component の作成とインスタンス化）。ただしインスタンス化の途中で断られると、それより前に作った core インスタンスの start 関数はもう一度動く
  - 並列のスレッドが trap すると、仕様どおり component のインスタンス全体が止まる。greent はメインのスレッドの trap と同じくエラーを表示し、終了コード 1 でプロセスを終える
  - `wasi:cli/run` が返ったときにまだ動いているスレッドは、ネイティブのプログラムで main が返ったときと同じく、プロセスの終了で止まる。そのため component のストアは解放しない
- core モジュールが GC を使う（struct・array の型か例外の tag がある）component では、ランに 1 つの共有 GC ヒープ（段階 2a）を作り、component のストアと並列のスレッドのストアすべてに渡す。copying collector と、GC の止まり場所（段階 2b。非同期プリエンプションのとき）を有効にする
  - 回収（段階 2b）では、module と同じ `GcGate`（`src/runtime.rs`）でストアを全部止める。`Component::set_gc_safepoints` が component の core モジュールの止まり場所を書き換える
  - 並列のスレッドのストアは green thread のタスクとして数える（`gated_task`）。module のスレッドと同じく、回収を待つあいだワーカーを止めず、シグナルが wasm 関数の途中で止めたタスクは止まり場所に来るまで数え続ける
  - component のストアは tokio のスレッドで動き、OS スレッドを止めて回収を待つ（`gated_blocking`）。その future は同じストアのほかのファイバー（協調スレッド）を動かすので、回収のためにファイバーを中断させない。止まり場所（または epoch のチェック）の callback と割り当ての中で、数から外れて OS スレッドを止める
  - component のストアが poll されていないあいだは、協調スレッドのフレームは止まったファイバーにあり、Wasmtime の回収はそれも辿る
  - 前の作りは、どのストアも OS スレッドを止めて回収を待った。非同期プリエンプションにすると、ワーカーが回収待ちでふさがり、シグナルで止まったスレッドが止まり場所まで進めなくなる。そのため component でも epoch のチェックで止めていた
  - OS スレッドを止める側で回収する番になったストアは、回収の後で数え直す。回収の前に数え直そうとすると、自分の回収が終わるのを待ち続けて止まった
- 協調スレッド（`shared` の無い spawn、または共有できない core インスタンス）は、親が `thread.yield` などで止まったときに動く。親が止まらずに待ち続けると進まない

## 検証

wasmparser 0.264 は、shared な状態を初期化する定数式が shared でない global を読むことを検査しない。Wasmtime のモジュール変換（`module_environ.rs` の `check_shared_const_expr`）で次を拒否するようにした。

- shared な global の初期値が、shared でない global を `global.get` する
- shared な table への active な要素セグメントの offset が、shared でない global を読む
- shared な要素型（`(ref null $f)` で `$f` が shared など）の要素セグメントの式が、shared でない global を読む

## greent での扱い

greent は既定で 1 つのインスタンスをすべてのスレッドで共有する（docs/09）。mutable な global はスレッドごとに `VMStoreContext` に置き、pinned register から読む。

- shared な mutable global はスレッドごとの global にしない。インスタンスの vmctx に置くので、すべてのスレッドが同じ値を読み書きする
- 解析（`src/rewrite.rs`）でも、shared な global はスレッドごとの状態として数えない。インスタンスを再利用するときに値を戻さない
- shared な global か table を定義するモジュールは、インスタンスを共有できない場合（メモリを定義する、共有を切っている）は実行を断る。スレッドごとのインスタンスでは、スレッドごとに別の値になってしまう
- Engine で `wasm_shared_everything_threads(true)` を常に有効にする
- このパッチで Wasmtime がモジュールを書き出す形式（`Global` と `Table` のフィールド）が変わった。Wasmtime が照らす版（`53.0.0-dev`）はパッチでは変わらないので、前の greent で作った事前コンパイル済みのモジュールを読むとパニックした。greent はコンパイル結果に `patches/` の中身から作った版（`build.rs` の `GREENT_PATCHES_HASH`）を付けるようにした。パッチが違う greent のものは、読まずにエラーで断る（ディスクのキャッシュはコンパイルし直す）

例外を使うモジュールでも、shared な状態を持てば共有インスタンスと共有 GC ヒープで動く（段階 2a）。

## テスト

- 提案のリポジトリのテスト 11 件を `tests/misc_testsuite/shared-everything-threads/proposal/` に置いた。wast 264 の書き方に合わせて `acq_rel` を `acqrel` に直した
  - 10 件が通る（pinned register ありとなしの両方）
  - `shared-builtins.wast` は component の古い書き方（`canon thread.spawn`）で、今の wast では読めないので入れていない
- テストは spectest に無い global・table・関数（shared なものを含む）を import する。wasmtime-wast に `default_spectest_imports` を足し、SET のテストでは import された型そのものの既定値の項目を定義する。既定値の無い型（null でない参照）を import するモジュールは、検証だけする
- `tests/misc_testsuite/shared-everything-threads/atomic-values.wast`（greent が足した）：global・table・struct・array の atomic 命令が返す値と残す値、`i8`・`i16` の符号拡張とゼロ拡張、範囲外と null の trap。提案のテストはコンパイルが通るかまでしか見ていない
  - 参照型の shared な global（`eqref`）の `xchg`・`cmpxchg`・`get` も見る
- `waitqueue.wast`：global・table・memory（32/64 ビット、アラインメントと範囲外）・struct・array の wait の 3 通りの戻り値、null と範囲外の trap、shared でない場所への wait の trap、要素セグメントで作った waitqueue、shared なデータセグメント、shared な関数から shared でないデータセグメントを使うモジュールの拒否
- `thread-local.wast`：shared な関数から `thread_local` な global を読み書きする。`thread_local` が違う import は link できない
- `ref-test-i31.wast`：shared な `i31` の `ref.test`・`ref.cast`・`br_on_cast`。2026-12-24 までは `(shared eq)` への判定が失敗していた
- `func-fields.wast`：`(shared func)` と `(shared nofunc)` 型の struct のフィールドと array の要素の読み出し。2026-12-24 まではコンパイル中に panic していた
- greent の `tests/embed.rs`
  - 8 スレッドが shared な global に `global.atomic.rmw.add` で 1 万回ずつ足すと 8 万になり、shared でない global は各スレッドで 1 万のまま
  - 例外を使うモジュールが shared な global を定義すると、`Program::new` が断る
  - 3 つの green thread が shared な global の waitqueue で待ち、main が `waitqueue.notify` するとすべて 0（notify された）で起きる（ワーカー 1 つ）
  - 誰も notify しなくても、main が返ればランが終わり、待っている green thread が残らない（ワーカー 1 つと 2 つ）
  - スレッドが、ほかから参照されない queue で待つ（最大 10 秒）。そのあいだに main が共有ヒープの回収を起こし、queue を 1,000 個作って notify する。スレッドの wait は時間切れ（2）で終わる。待ちのあいだキーを守らないようにすると、使い回したキーへの notify で起こされて 0 になり失敗するのを確かめた
- `tests/all/waitqueue.rs`（vendor の Wasmtime。greent が足した）：copying・DRC・null のそれぞれで、waitqueue を 1 万個作って捨てて回収すると、使っているキーは global に置いた 1 個だけに戻る（null はストアを捨てるまで返さない）。回収で動いたあとの queue も notify できる。ストアを捨てると全部返る
- `tests/misc_testsuite/component-model-threading/spawn.wast`：`spawn-indirect` と `spawn-ref` で 3 本ずつ作ったスレッドが、親の `thread.yield` のあいだにすべて動く。`available-parallelism` は 1。null の参照を spawn すると trap する
- `guests/wat/component-spawn.wat`（`scripts/check.sh`）：greent の CLI で、`wasi:cli/run` が 8 本のスレッドを spawn して合計を確かめる。`shared` の spawn だが、親が待つあいだ `thread.yield` を呼ぶので、並列でも協調スレッドでも終わる
- `guests/wat/component-spawn-parallel.wat`（`scripts/check.sh`）：`shared` の spawn で作った 8 本が、`thread.yield` を呼ばずに 8 本そろうまで待つ。協調スレッドではここを抜けられないので、並列に動いたときだけ終わる。1 本目は自分のスレッドからもう 1 本 spawn する。各スレッドは自分の番号を `thread_local` な global に入れて待ち、待ったあとでその値を足す（スレッドごとに持たないと合計が合わない。わざと持たないようにすると失敗するのを確かめた）。core インスタンスは memory を持たず、ほかの core インスタンスと `run` は mutable な global を持つ
- `guests/wat/component-spawn-gc.wat`（`scripts/check.sh`）：`shared` の spawn で作った 4 本が、それぞれ構造体を 2,000 万個割り当てて捨てる（共有ヒープの回収が 6 回起きる）。そのあいだ、ローカル変数に 1,000 個のリスト、`thread_local` な global に 1 個を持ち、1 本目は shared な global にも 1 個置く。`run` も待つあいだ割り当てる。最後に全部の値を足して確かめる。先にある別の core インスタンスが `thread_local` な global を持つので、node を持つ global は slot 0 ではない（GC の参照の slot に開始位置を足さないようにすると失敗するのを確かめた）
- `guests/wat/component-spawn-gc-many.wat`（`scripts/check.sh`）：同じことを 40 本で、非同期プリエンプションと epoch の両方で行う。CPU の数より多いので、シグナルが wasm 関数の途中でスレッドを止めているあいだに回収が待つ
- `guests/wat/component-spawn-gc-live.wat`（`scripts/check.sh`）：40 本が 5 万個ずつ持ったまま（合わせて 200 万個）ごみを作る。回収のたびに全部を写す。`GREENT_GC_THREADS` を 1 と 4、`GREENT_GC_ALONE=0`（最初から助けのスレッドを立てる）で流す。gc-many も `GREENT_GC_ALONE=0` で流す。Wasmtime の GC・waitqueue・shared のテストと wast も `GREENT_GC_ALONE=0` で通ることを確かめた
  - シグナルで止まったタスクを回収のあいだも数え続けないようにすると、20 回とも落ちる（回収がフレームを辿るところの assert）のを確かめた
  - 最初は、両方とも 20 回に 1 回ほど「GC heap out of memory」で落ちた。ほかのストアの回収を待って起きたスレッドが割り当てをやり直す前に、ほかの 39 本が半空間を埋め戻していた。Wasmtime は回収の後に割り当てを 1 回しかやり直さない。そこで、ほかのストアの回収を待っただけのとき（`GcStore::waited_for_shared_collection`）は、回収を頼み直してからやり直すようにした（module の経路にも効く）。自分で回収してもまだ足りないときだけ、メモリ不足を返す。直したあとは 40 回ずつ通る
  - 2026-12-18 に、自分で回収したスレッドでも同じことがまれに起きると分かった（CI の macOS で 1 回、M5 Pro で 930 回に 2 回）。ほかのスレッドを再開させてから割り当てをやり直すまでに、ほかが半空間を埋めていた。回収したストアは、再開させる前に自分のチャンク（64 KiB）を取るようにした（`wasmtime-shared-gc-reserve-chunk.patch`）。再開からやり直しまでを 20 ms 遅らせると、直す前は 30 回とも落ち、直したあとは 30 回とも通る。64 KiB を超えるオブジェクトの割り当てでは、まだ起こりうる
  - 4 本ずつ並べて 25 回ずつ流して、失敗は 0 回。並列のスレッドのストアを `GcGate` で数えないようにすると 10 回中 10 回失敗する
- `guests/wat/component-spawn-libcalls.wat`（`scripts/check.sh`）：並列のスレッドが、component のストアが持つインスタンスの libcall を使う。shared memory の wait と notify（両方向）、`memory.fill`・`copy`・`init`・`grow`、shared な table の `set`・`get`・`fill`・`copy`・`size`・`grow`
- `guests/wat/component-spawn-preempt.wat`（`scripts/check.sh`）：CPU の数の 4 倍のスレッドが、全員そろうまで yield せずにスピンする。スピンするスレッドがワーカーを手放さないと終わらない
- `guests/wat/component-spawn-park.wat`（`scripts/check.sh`）：CPU の数の 4 倍のスレッドが shared memory で待ち、run がまとめて起こす。待つスレッドがワーカーを止めると、残りのスレッドが動けず終わらない
- `guests/wat/component-spawn-instances.wat`（`scripts/check.sh`）：`thread_local` な global を持つ別のモジュールの core インスタンスが 2 つある。8 本のスレッドが並列に動き（番号が 2^30 以上）、それぞれ両方の global が 0 から始まり、自分の値を見る。`run` の値も変わらない。slot の開始位置を足さないようにすると失敗するのを確かめた
- `guests/wat/component-spawn-copies.wat`（`scripts/check.sh`）：`thread_local` な global を 2 つ持つ 1 つのモジュールを 3 回インスタンス化する。8 本のスレッドが並列に動き（番号が 2^30 以上）、それぞれ全部の global が 0 から始まり、インスタンスごとに自分の値を見る。`run` の値も変わらない。全部のインスタンスに最初の slot の並びを使わせると失敗し、コードが開始位置を足さないようにしても失敗するのを確かめた
- `guests/wat/component-spawn-table-grow.wat`（`scripts/check.sh`）：8 本のスレッドが、null を持たない関数参照の shared な table 1 つを同時に 1 要素ずつ 500 回伸ばし、いちばん新しい要素と自分が足した要素を呼ぶ。どの `table.grow` もほかと違う元の大きさを返し、table は最後に 4,000 要素増えている。`call_indirect` でも呼ぶ。大きさを埋める前に公開すると 5 回中 5 回失敗し（スレッドが null を読んで segfault。`call_ref` の呼び出しを外して `call_indirect` だけにしても 5 回中 5 回 `uninitialized element` で trap する）、先に場所を取らないようにしても 5 回中 5 回失敗する（要素の場所が動く）のを確かめた
- `guests/wat/component-spawn-trap.wat`（`scripts/check.sh`）：`shared` の spawn で作ったスレッドが trap し、`wasi:cli/run` は止まらずに待ち続ける。ランはすぐ終了コード 1 で終わる
- Wasmtime の wast 全体（1,678 件）と greent の spec_wast（592 件）が通る

## 回収を並列にする（2026-12-13、`wasmtime-parallel-gc.patch`）

回収 1 回の時間を「止まり場所の書き換え」「全スレッドが止まるのを待つ」「コピー」「書き戻し」に分けて測った。生きているオブジェクトが多いと、コピーがほとんどを占める（40 本のスレッドが 5 万個ずつ持つと、コピーは 1 回 17〜32 ms。書き換えと待ちは合わせて 1 ms 未満）。そこで、共有ヒープのコピーを複数のスレッドで行うようにした。

- 回収を始めたスレッドが根を写し、そこから 4,096 個（`GREENT_GC_ALONE`）を 1 本で走査する。それで終われば、スレッドは立てない。残っていれば、`std::thread::scope` で助けのスレッドを立てる。数は `GREENT_GC_THREADS`、無ければ CPU の数（8 まで）
- 各スレッドは新しい半空間から 64 KiB ずつ取ってそこへ写す（大きいオブジェクトは自分の大きさだけ取る）。写したオブジェクトは自分のスタックに積んで走査する。待っているスレッドがいて、スタックに 2 個以上あれば、半分を共有の置き場に出す。連結リストは 1 本ずつしか先に進めないので、出す量の下限を小さくした（64 にすると、40 本のリストでは一度も分けられなかった）
- 同じオブジェクトを 2 本のスレッドが写さないように、オブジェクトの大きさ（`ALIGN` の倍数で最下位ビットが空いている）の最下位ビットを atomic に立てて取り合う。ヘッダーの予約ビット 26 本は、写した印と走査の情報で埋まっている。取ったスレッドは写してから転送先を書き、写した印を立てる。取れなかったスレッドは、写した印が立つまで待つ
- 空き番地の取り方が 64 KiB ずつなので、新しい半空間には隙間ができる。共有ヒープは回収のあとで半空間を線形にたどらないので困らない。生きているオブジェクトが半空間をほぼ埋めていると、隙間のぶん写しきれないことがある（スレッドの数 × 64 KiB まで）。そのときはエラーで止まる
- externref の一覧と waitqueue のキーは、スレッドごとに集めて最後に 1 本でつなぐ
- 共有でないヒープ（スレッドの無いモジュール）は、今までどおり Wasmtime の 1 本のコピーを使う

`guests/wat/component-spawn-gc-live.wat` と同じ形で、生きているオブジェクトを 800 万個にしたゲストで測った（M5、回収 20 回あまりの合計）。

| | コピーの合計 |
| --- | ---: |
| Wasmtime の 1 本のコピー | 2,498 ms |
| このパッチ、1 本 | 1,218 ms |
| 2 本 | 764 ms |
| 4 本 | 381 ms |
| 6 本 | 301 ms |
| 8 本 | 273 ms |

1 本でも速いのは、ヘッダーと大きさを生のポインタで読み、オブジェクトごとの `Result` と範囲の検査を減らしたため。生きているオブジェクトが少ない gc-many では、1 回 0.1〜1 ms のままで変わらない。

## 若いオブジェクトだけの回収（2027-01-01、`wasmtime-generational-gc.patch`）

回収のたびに生きているオブジェクトを全部写していたので、生きているものが多いと、ごみを作るプログラムは時間の半分を写すことに使っていた。ほとんどのオブジェクトはすぐに要らなくなる。そこで共有ヒープに若い領域を作り、普段の回収ではそこで生きているものだけを写す。

- 若い領域は 128 MiB（`copying::YOUNG_MAX`）で、2 つの半空間の前に置く。半空間は古い領域になる。ストアは 64 KiB のかたまりを若い領域から取る。32 KiB を超えるオブジェクトは、古い領域に直接置く。
- 若い領域がいっぱいになると、これまでどおり全スレッドを止める。根と古いオブジェクトから指されているものを、使用中の半空間の末尾に写し、若い領域を空に戻す。ヒープ全体をもう一方の半空間に写すのは、古い領域の空きが少ないときか、大きいオブジェクトが入らないときだけ。
- **古いオブジェクトから若いオブジェクトへの参照**は、カード表で見つける。ヒープ 512 バイトにつき 1 バイトで、各カードの先頭を含むオブジェクトの開始位置の表と一緒に、ヒープの前に置く。コンパイルしたコードは、すでにあるオブジェクトに参照を書いたあと、フィールドと値の位置を若い領域の終わりと比べ、フィールドが古く値が若ければカードに印を付ける。新しいオブジェクトの初期化には印が要らない。ホストは、書き込むために取り出したオブジェクトのカード全部に印を付ける。
- 写すスレッドが古い領域に残した隙間は、参照を持たないオブジェクトで埋める。これでカードの中のオブジェクトを順に辿れる。
- 若い領域のうち使う大きさは、生き残った割合で決める。1/32 未満なら 1/4 にし（1 スレッドあたり 8 MiB、2〜8 スレッド分が下限）、キャッシュに収まりやすくする。1/8 を超えたら 2 倍にする。最初は 4 MiB を使う。ヒープが残り少ないときは、空きの 1/3 にする。
- 半分を超えて生き残ったときは、写す手間のほうが大きい。その場合は、次の 64 MiB を、若い領域がないときと同じように古い領域から取る。そのあと若い領域を 1 MiB だけ試す。続けて失敗するたびに、次に試すまで古い領域から取る量を 2 倍にする（最大 512 MiB。`wasmtime-generational-gc-survival.patch`、`wasmtime-generational-gc-retry.patch`）。これがないと、ほとんど生き残るプログラムの時間は 1.5〜1.6 倍になった。
- こうして古い領域から取ったかたまりは、先頭だけを記録し、余りはストアがかたまりを離れるときに埋める。その中のカードに印があると、回収はかたまりの先頭から辿る。これは遅い（M5 Pro の splay でカード 1 枚に 4 us）ので、印が増えないうちに終わるよう、試す量は 1 MiB にしている。辿るときに各オブジェクトの先頭を記録するのは、オブジェクトごとに 1 回だけである（`wasmtime-generational-gc-large-array.patch`）。印のあるカードごとに記録し直すと、1 本の配列に新しいオブジェクトを 600 万個足すのが 0.1 秒でなく 1.5 秒かかった。
- **スレッドの停止**では、毎回すべての safepoint を書き換えて戻していて、1 回に約 0.6 ms かかっていた。オブジェクトを作るスレッドは、かたまりが要るときに自分で止まる。そこで回収するスレッドは最大 50 us 待ち、止まらないスレッドがあるときだけ書き換える。
- `GREENT_GENERATIONAL_GC=false` で無効にできる。`GREENT_GC_YOUNG=<バイト数>` は使う大きさを固定する（テスト用）。

### 止まっているスレッドで回収を手分けする（2027-01-02、`wasmtime-gc-together.patch`）

200 万個のオブジェクトを持ち続けてごみを作る TypeScript のプログラムは、Neoverse N2 の 4 スレッドで 1 スレッドの 1.8 倍の速さにしかならなかった。同じ計算を 4 つのプロセスに分けると 2.7 倍になる。原因は 2 つあった。

- **回収の間、ほかのスレッドは待っているだけだった。** 回収するスレッドが根と 256 個のオブジェクトを走査しても終わらなければ、仕事を `GcHelpers` に出す。回収のために止まったスレッドは、眠る代わりにカードとオブジェクトの走査を手伝い、終わったら自分のストアの続きをそのまま動かす。回収が始まるのを、または終わるのを待つのは最大 100 us。ほかのタスクが実行を待っているとき、シグナルで wasm の中に止まったストアがあるときは、手伝いを続けずに譲る。手伝うスレッドがいない回収と、ヒープ全体の回収では、これまでどおり助けのスレッドを立てる。
- **若い領域のかたまりが、回収のたびに別のスレッドへ渡っていた。** かたまりの中身は、前に使ったスレッドの CPU のキャッシュにまだ残っている。N2 では、それを別の CPU から取り寄せるために CPU 時間が 1.45 倍になっていた。各かたまりを最後に使った OS スレッドを覚え、回収のあとは同じスレッドに渡す。残りが無くなったスレッドは、ほかのスレッドのかたまりを取る。
- 若い領域の最後の 256 KiB は 8 KiB ずつ渡す（使う大きさが 2 MiB 以上のとき）。かたまりを取ったばかりのスレッドが使い終わるのを、ほかのスレッドが待つ時間が短くなる。

`main` と比べた 4 スレッドでの時間（GitHub のランナー。x86 は 2 コア 4 スレッド）。

| | Neoverse N2 | Xeon 6973P-C | Xeon Platinum |
| --- | ---: | ---: | ---: |
| 200 万個を持ち続けてごみを作る | 0.61〜0.62 | 0.85 | 1.03 |
| 同じものを約 10 倍長く | 0.58 | 0.90 | 1.01 |
| 同じものをスレッド 64 本で | 0.69〜0.70 | 0.90 | 0.98 |
| ごみを作るだけ | 0.68 | 0.99 | 1.01 |
| 木を作る | 0.93〜0.94 | 1.01 | 1.00 |

1 スレッドで 200 万個を持ち続ける場合は 1〜2% 遅い。

### スレッドを使わないプログラム（2027-01-01、`wasmtime-generational-gc-one-store.patch`）

例外を使い、shared な global も table も持たないモジュールは、インスタンスを共有しないので、ストアが自分の GC ヒープを持つ。`go` を使わない TypeScript のプログラムがこれに当たる。これまでは Wasmtime の回収を使い、毎回すべての生きているオブジェクトを写していた。今は、ストアが自分用の世代別ヒープを作る。

- 上に書いたヒープを 1 つのストアだけで使う。回収のときに止めるスレッドはなく、コードに止まり場所も要らない。
- ヒープは 32 ビットの参照が届くほぼ全体で、約 1.9 GiB の半空間 2 つを持つ。生きているオブジェクトをこれまでと同じだけ持てる。触らないページはメモリを使わない。`--max-memory-size` はこのヒープにも効く（ただし約 40 MiB より小さくはならない）。
- これだけ大きいと、古い領域はほとんどいっぱいにならない。そこで、128 MiB と「前回の全体の回収で残った量の 4 倍」の大きいほうに達したときにも、全体を回収する。生きているデータが多いプログラムでは最大のメモリが減り、古い領域に入るまでだけ生きるオブジェクトが多いプログラムでは増える。
- `thread-spawn` を import するモジュールでは使わない。スレッドごとにこのヒープを確保することになるため。関数の型、global、import する table に `externref` が出てくるモジュールでも使わない。ホストが渡したものをこのヒープは解放できないため。どちらも Wasmtime の回収のまま。
- GC の型を使い、例外を使わないモジュールは、スレッドを使わなくても共有ヒープのまま。自分のヒープに替えると、共有ヒープでは起きない全体の回収が 1 回入り、splay の時間が 1.23〜1.33 倍になった。

Wasmtime の回収と比べた時間と、最大のメモリ。GitHub のランナー 24 台（Xeon 6975P-C・6973P-C・8370C、EPYC 7763・9V45・9V74、Neoverse N2）で、CPU の機種ごとの中央値。

| | 時間 | 最大 RSS |
| --- | ---: | ---: |
| ごみを作るだけ | 0.59〜0.76 | 32 → 54 MB |
| 400 万個を持ち続けてごみを作る | 0.32〜0.62 | 2,080 → 634 MB |
| 木を作る | 0.41〜0.64 | 160 → 150 MB |
| 1 本の配列に新しいオブジェクトを 600 万個 | 0.48〜0.89 | 290 → 468 MB |
| レコードを絞り込んで並べ替える | 0.83〜0.98 | 96 → 332 MB |
| 文字列 | 0.92〜1.03 | 160 → 167 MB |
| hello | 0.87〜1.00 | 26 → 26 MB |

## shared な table に書くモジュール（2026-12-13、`wasmtime-shared-table-writes.patch`）

C のプログラム（QuickJS）は線形メモリに GC の参照を置けないので、shared な struct を持つには、shared な table の要素の番号（ハンドル）を持つ。ハンドルを作るには `table.grow` か `table.set` で table に書く。

共有インスタンスでも、table に書くモジュールは table をスレッドごとに持つ（docs/09。`per_thread_tables`）。この判定はどの table に書くかを見ていなかったので、shared な table に書くだけのモジュールもスレッドごとの table になり、shared な table は持てないので実行を断っていた。書く先が自分で定義した shared でない table のときだけ、スレッドごとにするようにした。shared な table には全スレッドが同じものを読み書きする。

`guests/wat/shared-struct-handles.wat`（`scripts/check.sh`）：メインスレッドがカウンタの struct を作り、ハンドルをメモリに置く。8 本のスレッドがそのハンドルからカウンタに 10 万回ずつ足し、自分のノードを compare-and-swap でカウンタのリストに積み、ノードにも自分のハンドルを取る。そのあとで 800 万個ずつごみを割り当て、共有ヒープを回収させる。最後にカウンタの値、リストの長さと中身、各スレッドのハンドルが自分のノードを指すことを確かめる。パッチなしでは実行を断る。ごみを増やしても最大の RSS は 1.1 GB で止まる（回収しなければ約 7.6 GB）。

## C のプログラムから使う shared struct（`greent.ss_*`、2026-12-13）

C のプログラムは GC の命令を書けない。そこで、モジュールが `greent.ss_*` を import していれば、書き換え（`src/rewrite.rs`）が `src/shared_struct.wat` の関数と型と shared な table をモジュールに足し、その import への呼び出しを足した関数への呼び出しに替える。import は残し、greent が trap する関数で埋める。関数の番号は 1 つも動かない。

既定でオンにしてある。`GREENT_SHARED_STRUCTS=false` で切れる。共有インスタンスが無いとき・epoch が無いとき・`GREENT_LLVM=true` のときは、共有 GC ヒープを回収できないので既定でオフになる（共有インスタンスが無いときは、指定しても足さない）。オフのとき `ss_available` は 0 を返し、ほかの `ss_*` は trap する。

足すとモジュールが GC を使うモジュールになり、関数の入口とループの先頭に止まり場所が入る。shared struct を使わない実行でも、止まり場所の nop のぶん命令が増える。前は重かったので既定でオフにしていた。次の 4 つを直して、差がほとんど無くなった（Apple M5 Pro、QuickJS）。

| 測ったもの | オフ | 前のオン | いまのオン |
| --- | --- | --- | --- |
| fib(32) の命令数 | 40.3 億 | 43.5 億（+7.7%） | 41.4 億（+2.7%） |
| fib(32) のサイクル | 6.3 億 | — | 6.3 億（差 1% 未満） |
| チャネルの往復 | 1.0 µs | 1.4 µs | 1.0 µs |
| Worker 1,000 個の起動の命令数 | 29.2 億 | 34.4 億（+17%） | 30.0 億（+3%） |
| Worker 1,000 個の起動の最大 RSS | 173 MB | 191 MB | 175 MB |
| 型付き配列の `Atomics.load` | 28 ns | 40 ns | 29 ns |

- 止まり場所の呼び出しに vmctx を渡さない、何も呼ばない関数の入口に止まり場所を置かない（「greent 側：全スレッドを止める」）
- 回収するときもファイバーの受け渡しを切らない（同じ節）
- Worker ごとに `Atomics` を作らない。`Atomics` を作ると型付き配列もまとめて作るので、読まれたときに `Mutex` と `Condition` を足す（`JS_GetLazyAtomics`）
- `Atomics` の関数を包まない。QuickJS の `Atomics` が、第 1 引数が型付き配列でないオブジェクトのときだけ呼ぶフック（`JS_SetAtomicsHook`）で shared struct を扱う


`GREENT_LLVM=true` でも、共有 GC ヒープを回収するモジュールは Cranelift でコンパイルする。LLVM のコードには止まり場所もスタックマップも無く、回収できないまま共有ヒープを使い切るからだ。

- プログラムは struct をハンドル（shared な table の要素の番号）で持つ。ハンドルは `ss_grow` で確保し、使い終わったら `ss_clear` で空ける。
- struct は `ss_new(id, layout, フィールド数, ハンドル)` で作る。`id` と `layout` はプログラムが決める番号で、`ss_id`・`ss_layout`・`ss_len` で読める。
- フィールドは 1 つの参照で、他のスレッドは書かれた値を丸ごと読む。
  - undefined は null。
  - 30 ビットの整数は `i31`。ほかの数は f64 を入れた struct。
  - null・false・true は奇数の `i31`。
  - 文字列は UTF-16 の配列で、作った後は変えない（`ss_str_new`・`ss_str_len`・`ss_str_read`）。
  - struct はそのまま参照する。
- `ss_get` は種類（undefined・null・false・true・数・文字列・struct）を返す。数は `out` に f64 で書く。文字列と struct はハンドル `dst` に入れ、長さか id を `out` に書く。

`guests/wat/shared-struct-imports.wat`（`scripts/check.sh`）は i32 と f64 だけで使う。8 本のスレッドがそれぞれ次のことをする。

1. 根の struct の自分のフィールドに、数（`i31` の境目、-0、NaN を含む）と特別な値を書いて読み戻す。
2. 子の struct を作ってそのフィールドに入れ、自分のハンドルを空ける。子を持つのは根だけになる。
3. 100 万個のごみを作り、共有ヒープを回収させる。
4. 子を根から読み直す。

最後にメインスレッドが文字列を確かめる。ごみを 5 倍にしても、最大の RSS は 1.1 GB で止まる。

### QuickJS の `SharedStructType`（`guests/quickjs/shared-struct.patch`）

```js
const Point = new SharedStructType(["x", "y"]);
const p = new Point();   // フィールドは undefined
p.x = 1;
worker.postMessage(p);   // Worker も同じ p を読み書きする
```

- フィールドはプロトタイプのアクセサで、struct は拡張できない。シンボル、BigInt、ふつうのオブジェクトを入れると TypeError になる。
- 各スレッドは struct 1 つにつき JS のオブジェクトを 1 つだけ持つ（struct の id からの表）。そのため、フィールドから読んでもメッセージで受け取っても、同じ struct なら `===` で等しい。
- JS のオブジェクトはハンドルを持つ。そのハンドルは、チャネルと同じ参照数つきのブロックに入っている。メッセージはチャネルと同じ仕組みでブロックを運ぶ。最後の参照が消えるとハンドルを空けて、全スレッドで共有する空きリストに返す。
- フィールド名の並び（layout）は全スレッドで共有する表に登録する。受け取ったスレッドは、その layout のプロトタイプを初めて使うときに作る。

速さ（Apple M5 Pro、1 本のスレッドで 100 万回の平均）：

| 操作 | 時間 |
| --- | --- |
| フィールドへの書き込み（`p.x = i`） | 33 ns |
| フィールドの読み出し | 35 ns |
| `new P()` | 65 ns |
| ふつうのオブジェクトへの書き込み（比較用） | 9 ns |

8 個の Worker がそれぞれ 100 万回 `new P()` すると 82〜104 ms かかる（1 個なら 66 ms）。最初の実装は 4,406 ms で、ゲストの中の 3 つの共有物を取り合っていた。

1. `new` のたびにフィールド数を読むため、全体のロックを取っていた。フィールド数とプロトタイプはコンストラクタに持たせた。
2. 参照のブロックを wasi-libc の `malloc` で確保していた。そのロックは全スレッドで 1 つだ。いまは解放したブロックをスレッドごとに使い回す。
3. ハンドルと id を 1 つずつ共有の場所から取っていた。いまはスレッドごとに 64 個、1,024 個ずつまとめて取る。

ロック待ちで止まったスレッドを起こす手間が、スケジューラの空回りになっていた（8 本で CPU 59 秒）。直したあとは `shared-struct.js 8 1000000` が 5.3 秒から 0.28 秒になった。

`guests/quickjs/js/shared-struct.js`（`scripts/check.sh`）では、8 個の Worker が 1 つの根の struct にそれぞれのノードを書き、根へのリンクも張る。そのあとごみを 100 万個ずつ作る。最後にメインスレッドが、全員の書いた値（文字列、2^40、0.5、-0、null、true）と同一性を確かめる。

### `Atomics` と `Atomics.Mutex`・`Atomics.Condition`

V8 の試験実装（TC39 の shared structs 提案）と同じ API にした。

```js
Atomics.compareExchange(p, "x", 1, 2);   // フィールド名で指す
const m = new Atomics.Mutex(), c = new Atomics.Condition();
Atomics.Mutex.lock(m, () => { while (!ready) Atomics.Condition.wait(c, m); });
Atomics.Condition.notify(c);
```

- `Atomics.load`・`store`・`exchange`・`compareExchange` は、第 1 引数が shared struct ならそのフィールドに働く。ほかの引数は QuickJS がそのまま扱う。shared struct がオフのときは `Atomics` を変えない
- `compareExchange` は JS の `===` で比べる。数と文字列は値で、ほかは同じものかどうかで比べる。比べてから書くまでに他のスレッドが書いたら、読み直す（`ss_cas`）
- `Atomics.Mutex` の静的関数は `lock(m, f)`・`tryLock(m, f)`・`lockWithTimeout(m, f, ms)`・`isMutex(x)`
  - `tryLock` と `lockWithTimeout` は `{ value, success }` を返す
  - 同じスレッドが持っているのに `lock` すると TypeError になる。`tryLock` と `lockWithTimeout` は取れなかったことにする
  - `f` が例外を投げても、ロックは外す
- `Atomics.Condition` の静的関数は `wait(c, m, ms)`・`notify(c, count)`・`isCondition(x)`
  - `wait` は時間切れなら false を返す。mutex を持っていなければ TypeError になる
  - `notify` は起こした数を返す
- Mutex と Condition も shared struct と同じく共有 GC ヒープに置く。フィールドに入れられ、メッセージで渡せる
- Mutex は futex と同じ作り。状態は 0（空き）、1（使用中）、2（待っている人がいるかもしれない）の 3 つで、待つのは `struct.wait`、起こすのは `waitqueue.notify`
  - 一度待ったスレッドは 2 でしか取らない。こうしないと、外したときに次の待ち手を起こさない
  - 待っている green thread はワーカーを手放すので、OS スレッドが 1 本でも他の Worker が進む
- `Condition.wait` は通知の数を読んでから mutex を外し、その数のままなら待つ。外してから待つまでの間に来た通知も取りこぼさない

速さ（1 本のスレッドで 100 万回の平均）：

| 操作 | 時間 |
| --- | --- |
| `Atomics.load(p, "x")`・`Atomics.store` | 71 ns |
| `Atomics.compareExchange(p, "x", ...)` | 85 ns |
| `Atomics.Mutex.lock(m, f)`（空いているとき） | 42 ns |
| 型付き配列の `Atomics.load` | 29 ns（shared struct がオフのときは 28 ns） |

`guests/quickjs/js/shared-struct-atomics.js`（`scripts/check.sh`）では、8 個の Worker が 5 万回ずつ、次のことを繰り返す。

- mutex の中で 1 つ目の数を 1 増やし、1,000 回ごとに文字列を伸ばす
- `compareExchange` で 2 つ目の数を 1 増やす
- ごみを作り、回収を起こさせる

メインスレッドは condition で全員を待ち、取りこぼしが無いことを確かめる。ロックを外した版では 40 万回のうち 25 万回を取りこぼした。

### 回収とスタックの圧縮

greent は、しばらく止まっているスレッドのファイバーのスタックを、生きている部分だけヒープへ写してページを OS に返す（圧縮、`GREENT_COMPACT_MS`）。回収は止まっているスレッドのスタックの上のフレームを読み、参照を書き換える。そのため、圧縮されたスタックを辿ると、返したページ（中身は 0）を読んで落ちていた。QuickJS の Worker が待っている間に回収が起きると、毎回落ちた。

いまは、回収が全スレッドを止めたあとで、圧縮されたスタックを全部元に戻してから根を辿る（`Executor::pause_compaction`）。回収が終わるまで新しい圧縮もしない。スタックごとのロックで、圧縮する側、走る前に戻すワーカー、回収の 3 者がぶつからないようにした。

## 残り

- 止まり場所の書き換えはコード全体の保護を切り替えて命令キャッシュを消すので、コードが大きいほど回収 1 回のコストが増える
- 1 つの大きな配列は 1 本のスレッドが全部走査する
- component のストアのホスト関数（wasmtime-wasi）は、動いているあいだ数えたまま。長くいると、そのあいだ回収が進まない
- 止まっているストアが入れ子の activation（ホスト → wasm → ホスト → wasm）の途中で、fiber が中断していない（別のワーカーで待っている）ときは、いちばん新しい activation しか辿らない。greent のスレッドは入れ子にならない
- ホストが作った `externref` の中身の表はストアごとのまま。ホストから渡した `externref` を別のスレッドで読むと別のものになる（greent はホストから `externref` を渡さない）
- pinned store context では、shared な table は 2^24 要素までしか伸びない。continuation の shared な table は伸ばせない
- 埋め込み側のホスト関数は、`embed::outside_wasm` で包んだ部分だけ止まっているとみなす。包んでいないホスト関数に長くいると、そのあいだ回収が進まない
- 同時に生きている waitqueue はプロセス全体で 2³¹−1 個まで（キーは使い回す）
- 要素セグメントの `shared` はテキスト形式では裸のキーワード（`(elem shared ...)`）にした。提案の文面はまだ書き方を決めていない
