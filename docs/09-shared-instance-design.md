# 設計: 1 つの Instance を全スレッドで共有する（2026-12-02）

## 目的

Go の goroutine と同じ形にする。ランタイム（Store と Instance）はプロセスに 1 つで、どの OS スレッドからも同時に実行できる。スレッドごとに持つのは、小さな実行の文脈とスタックだけ。

今の greent は wasm のスレッド 1 本ごとに Store と Instance を作る。C10K の echo で待っている接続 1 本あたり（Linux）のメモリは 14.4KB で、そのうち約 5KB が Store と Instance（Store 1.3KB、Instance と VMContext 1.8KB、モジュール登録表 0.7KB、共有メモリを import するための Instance 0.7KB）。これをスレッドごとに数百バイトの「実行の文脈」に置き換える。

見込み:

- 待っている接続 1 本あたり、Linux で 14.4KB から 9KB 前後（native は 12.0KB）
- スレッドの生成で Instance を作らないので、spawn が速くなる
- 並列性は今のまま。どのスレッドも、どのワーカーで動いてもよい

## 今の作りの限界（調査の結果）

wasmtime のソースを、コード生成、実行時、ホスト関数とファイバーの 3 つに分けて調べた。

1. **生成コードは、スレッドごとの状態をすべて vmctx から辿る。**
   - 関数の入口で、スタックの上限を `vmctx → store_context → stack_limit` から読む。
   - ホスト関数と組み込み関数への出入りで、`last_wasm_exit_*` と `last_wasm_entry_*` を書く。
   - epoch の期限は `store_context` から読む。
   - `__stack_pointer` などの書き換え可能なグローバル変数は、vmctx の中の決まった位置に普通に読み書きする。
   - vmctx も `store_context` も、Instance と Store に 1 つずつしかない。
2. **実行時は、ホスト関数と組み込み関数が呼ばれるたびに Store 全体への `&mut` を作る。** `Instance::enter_host_from_wasm` が、vmctx から辿った生のポインタを `&mut dyn VMStore` にして、`Caller` もそこから作る。
3. **ファイバーの切り替えは、Store に 1 つしかない置き場所を時間で使い回す。** スタックの上限、トラップの戻り先、中断中のファイバーの情報（`AsyncState`）を、再開のたびに入れ替えている。コンポーネントモデルのスレッドも、1 つの Store の中で交代に動くだけで、同時には動かない。
4. **複数のスレッドで共有して書き換えるものは、どれもまれ。**
   - テーブルの拡張と書き換え（`table.grow`、`table.set`、`table.fill`）
   - `data.drop` と `elem.drop`
   - 関数参照（`VMFuncRef`）の遅延初期化
   - fuel、GC、コンポーネントの状態（greent は使わない）

## 新しい作り

### スレッドごとの「実行の文脈」（ThreadCtx）

スレッドごとに、次を持つ構造体を 1 つ作る。

- 今は `VMStoreContext` にある実行中の状態: `stack_limit`、`epoch_deadline`、`last_wasm_exit_trampoline_fp`、`last_wasm_exit_pc`、`last_wasm_entry_fp`、`last_wasm_entry_sp`、`last_wasm_entry_trap_handler`、`stack_chain`、`async_guard_range`
- 書き換え可能なグローバル変数（wasi-threads のモジュールでは `__stack_pointer` と `__tls_base`）
- 中断中のファイバーの情報（今の `AsyncState`）
- greent 側のスレッドごとのもの（`Waiter`、`LocalStats`）

この ThreadCtx を、**予約レジスタ**（aarch64 は x21、x86_64 は r15。Cranelift の `enable_pinned_reg`）で指す。Go が goroutine を専用のレジスタで指すのと同じ。

### コード生成（Cranelift と wasmtime-cranelift）の変更

1. スタックの上限、epoch の期限、`last_wasm_*` を、`vmctx → store_context` ではなく予約レジスタ（ThreadCtx）から読み書きする。
2. 書き換え可能なグローバル変数の `global.get` と `global.set` を、ThreadCtx の中の位置に向ける。書き換えられないグローバル変数は、今どおり vmctx（共有）から読む。
3. 関数参照（`VMFuncRef`）は、インスタンス化のときに全部初期化しておく。実行中の書き込みをなくす。
4. `data.drop` と `elem.drop` は、共有の状態を atomic に書くか、ロックを取る組み込み関数に回す。
5. 入口の trampoline（ホストから wasm に入る所）で、予約レジスタに ThreadCtx を入れる。ホスト関数と組み込み関数を呼ぶ trampoline は、ThreadCtx を引数として渡す。

### 実行時（wasmtime）の変更

1. **実行中は Store と Instance への `&mut` を作らない。** 共有する部分は `&` で触り、書き換えるもの（テーブルの拡張など）はロックで守る。スレッドごとの部分は ThreadCtx にあって、それを動かしているファイバーだけが触る。
2. ホスト関数は、`Caller`（Store への `&mut`）の代わりに、ThreadCtx と共有部分への `&` を受け取る。greent のホスト関数は、もともと `Shared` の `&'static` と、スレッドごとの `Waiter` と統計しか使っていないので、この形に合う。
3. トラップ: TLS の `CallThreadState` が ThreadCtx を指す。シグナルハンドラーとスタックの巻き戻しは、戻り先を ThreadCtx から読む。
4. ファイバーの切り替え: ファイバーを再開するときは、予約レジスタの値を、そのファイバーの ThreadCtx に差し替える。Store の置き場所を入れ替える処理（`install_rest` など）は要らなくなる。
5. epoch の期限は ThreadCtx にあるので、スレッドごとに独立したタイムスライスになる（今と同じ）。

### greent 側

- 起動時に、Store と Instance を 1 つだけ作る。
- `thread-spawn` は、ThreadCtx とファイバーを作るだけになる。インスタンス化は要らない。
- executor、parker、compactor、handoff は、今の形のまま使える。handoff は Store ではなく ThreadCtx を単位にする。

## 意味の違いと、対象外にするもの

今の wasi-threads は、スレッドごとに Instance が別なので、テーブル、グローバル変数、`data.drop` の状態もスレッドごとに別になる。新しい作りでは、書き換え可能なグローバル変数だけをスレッドごとにして、残りは共有する。これは shared-everything-threads 提案の考え方と同じ。

- `table.set`、`table.grow`、`table.fill` を含むモジュールは、スレッド間で見え方が変わる。この場合は今の作り（スレッドごとに Instance）に戻す。C と Rust が出すモジュールは、関数のテーブルを要素セグメントで埋めるだけで書き換えないので、ふつうは新しい作りで動く。
- `data.drop` は、wasi-libc ではメモリの初期化を最初のスレッドで 1 回だけするのに使う。共有しても意味は変わらない。
- GC、例外、stack switching、コンポーネント、fuel を使うモジュールは、新しい作りでは受け付けず、今の作りで動かす。

## メモリ安全の根拠（不変条件）

1. 実行中に Store と Instance への `&mut` を作らない。共有部分への書き込みは、ロックか atomic な命令だけで行う。
2. ThreadCtx は、それを動かしているファイバー 1 つだけが触る。ファイバーの持ち主が変わるとき（ワーカー間の移動、handoff、退避）は、executor の状態遷移（`task_state`）が happens-before を作る。今のファイバーのスタックと同じ扱い。
3. 生成コードが共有の領域に書くのは、atomic な命令か、ロックを取る組み込み関数を通すときだけ。普通の読み書きが競合しない。
4. 書き換え可能なグローバル変数は、すべて ThreadCtx にある。共有の vmctx に置くのは、書き換えられないものだけ。
5. 予約レジスタは、wasm のコードの中では常に、今動いているファイバーの ThreadCtx を指す。ホストから wasm に入る所と、ファイバーを再開する所でだけ設定する。

## 確かめ方

- wasm の仕様テスト（wasmtime の spec テスト）を、新しいコード生成で流す。コード生成を変えても、単体のスレッドの意味が変わっていないことを確かめる。
- ThreadSanitizer（`-Zsanitizer=thread`）で、greent の check.sh と stress を流す。共有部分の読み書きの競合を見つける。
- ThreadCtx の受け渡しと、ロックを取る組み込み関数は、shuttle のモデルで確かめる。
- これまでの check.sh、`cargo test`、wasi-testsuite、C10K、zstd、rayon がそのまま通ること。
- わざとバグを入れて、テストが捕まえることを確かめる（例: グローバル変数を共有にする、予約レジスタを入れ替え忘れる）。

## 段階 2 の見直し: Store はスレッドごと、Instance だけ共有（2026-12-03）

段階 1 を作ったあとで、段階 2 を「Store を 1 つにする」から「Store はスレッドごとに持ったまま、Instance だけを共有する」に変えた。

理由:

- 各スレッドが自分の Store への `&mut` を持つ形のままなので、wasmtime の実行時部分（ホスト関数、組み込み関数、トラップ、ファイバーの切り替え）の大半を作り直さずに済む。安全の根拠が「Store はそれを動かすスレッドだけが触る」という今と同じ形のまま保てる。
- 共有するのは Instance（vmctx）だけになる。実行中に Instance に書き込む箇所は少ないので、それを潰せば、共有部分は実行中「読むだけ」にできる。
- 段階 1 で、生成コードは Store の文脈（`VMStoreContext`）とグローバル変数を予約レジスタから辿るようになった。共有の vmctx を経由せずに、スレッドごとの Store にたどり着ける。

メモリの見込み: スレッド 1 本あたり、Instance と VMContext（1.8KB）と、共有メモリを import するための Instance（0.7KB）が要らなくなり、Linux で 14.4KB から 11.5KB 前後。そのあと Store 自体（1.3KB）を小さくする余地がある。

### 変えるところ

1. **ホスト関数と組み込み関数が Store を探す経路**: 今は vmctx から Instance を辿り、Instance が覚えている Store（作った時の Store）を使う。共有 Instance では、これが別のスレッドの Store になる。代わりに、このスレッドで一番内側の wasm の実行記録（TLS の `CallThreadState`）が指す `VMStoreContext` から、それを持つ Store を探す（`StoreOpaque::running_pinned_store`）。
2. **組み込み関数が Instance を探す経路**: 今は `store.instance_mut(id)` で、Store の Instance 一覧から `&mut Instance` を取る。共有 Instance はスレッドの Store の一覧に無く、`&mut` も作れない。別の Store の Instance は `u32::MAX` の番号で渡し、一覧を引けば範囲外の参照で止まるようにする。実行中に呼ばれる組み込み関数のうち、Instance が要る共有メモリの `memory.grow` は、vmctx から取った `&Instance` だけで伸ばす。epoch とトラップは Instance を使わない。
3. **実行中の Instance への書き込みをなくす**:
   - テーブルの遅延初期化は、wasmtime の設定（`table_lazy_init(false)`）で切る。
   - `ref.func` の関数参照（`VMFuncRef`）の遅延初期化は、インスタンス化のときに全部初期化しておき、生成コードは書き込まない。
   - `data.drop` は、atomic な書き込みにする（wasi-libc は、最初のスレッドがメモリを初期化した後に 1 回だけ使う）。
   - `table.set`、`table.grow`、`table.fill`、`table.copy`、`table.init`、`elem.drop` を含むモジュールは、テーブルと passive な要素セグメントをスレッドごとに持つ（下の「スレッドごとのテーブル」）。
   - 共有メモリでないメモリがあるモジュールは共有しない。wasmtime の `Module::check_shareable_instance` が判定し、`Store::adopt_shared_module` もこれで拒否する。
4. **スレッドの生成**: `thread-spawn` は、新しい Store（今と同じ）を作るが、インスタンス化はしない。共有 Instance の関数を、新しい Store の文脈で呼ぶ入口を足す。
5. **トラップとバックトレース**: プログラムカウンタからモジュールを探すのに Store のモジュール登録表を使っている。スレッドの Store にも、共有 Instance のモジュールを登録する（インスタンス化はしない）。

### 安全の根拠（段階 2）

1. Store は、それを動かしているスレッドのファイバーだけが触る（今と同じ）。
2. 共有 Instance への `&mut` は、インスタンス化の間（ほかのスレッドがまだ無い時）だけ作る。実行が始まったあとは `&` だけ。
3. 実行中に共有 Instance へ書き込むのは、atomic な命令だけ（`data.drop`）。それ以外の書き込みは、設定で無くすか、そういう命令を含むモジュールを共有しない。
4. 予約レジスタは、wasm の実行中、常に今動いているスレッドの Store の `VMStoreContext` を指す（段階 1 の不変条件）。組み込み関数とホスト関数は、そこから自分の Store を見つける。
5. 共有 Instance は、すべてのスレッドの Store より長く生きる。

## 進め方

各段階で全テストを通し、速さとメモリを測る。

1. **ThreadCtx と予約レジスタ**: Store と Instance はスレッドごとのまま、実行中の状態とグローバル変数だけを ThreadCtx に移す。速さが落ちないこと（予約レジスタで、生成コードが使えるレジスタが 1 本減る）と、仕様テストが通ることを確かめる。
2. **Instance の共有**（上の「段階 2 の見直し」）: Store はスレッドごとのまま、Instance を 1 つにする。ホスト関数と組み込み関数は、予約レジスタから自分の Store を見つける。共有メモリでないメモリを持つモジュールは、今の作りに戻す。
3. **Store を小さくする**: スレッドの Store が実際に使うものだけを残す。`GcStore` を Box に入れて 160 バイト減らした。残りは「結果」の表。
4. **測定**: メモリ、spawn、pingpong、C10K、zstd を、今の作りと比べる。
5. **wasmtime の機能との組み合わせ**: 予約レジスタの設定は、コンポーネントモデルを有効にしたビルドでも使える。Pulley、Winch、aarch64 と x86_64 以外のアーキテクチャは拒否する。テーブルの遅延初期化は、予約レジスタの設定では切る（共有 Instance のテーブルに実行中に書かないため）。

### スレッドごとのグローバル変数とテーブル（2026-12-03 追記）

- **グローバル変数**: メモリが全部共有メモリのモジュールでは、書き換え可能なグローバル変数を全部スレッドごとにする（数と型の制限なし。v128 も入る）。最初の 4 つは `VMStoreContext` の中、5 つ目からは Store が確保する領域（`thread_globals_overflow`）に置く。共有メモリを持たないモジュールは、今までどおり vmctx に置くので、1 つの Store にいくつでも作れる。
- **テーブル**: メモリが全部共有メモリで、テーブルを書き換える命令を含むモジュールは `per_thread_tables` になる（wasmtime がモジュールを読む時に判定する）。
  - 生成コードは、定義したテーブルを `VMStoreContext` の `thread_tables` から引く（予約レジスタから始まる読み込みの連鎖）。
  - Instance を作った Store は、`thread_tables` に Instance 自身のテーブルの定義を指させるので、今までどおりの経路で動く。
  - ほかの Store は、インスタンス化の直後に取った写し（`Instance::thread_template`）から、自分用のテーブルと passive な要素セグメントを作る（`adopt_shared_module`）。wasi-threads で新しい Instance を作った時と同じ初期状態になる。funcref のテーブルだけ扱う（greent は GC の型を受け付けないので、ほかの型は来ない）。
  - `table.grow`、passive な要素セグメントの長さと先頭、`elem.drop` の組み込み関数は、別の Store の Instance を渡されたら、呼んだ Store の写しを使う。

## 結果（2026-12-03）

段階 1 と 2 を実装した。設定は `GREENT_PINNED_REG=true`（段階 1 だけ）と `GREENT_SHARED_INSTANCE=true`（段階 1 と 2）。共有 Instance は、#22 のあとで aarch64 と x86_64 の既定にした（`GREENT_SHARED_INSTANCE=false` でスレッドごとに Instance）。

- テスト: `scripts/check.sh`（163 本）と `cargo test` が、既定、段階 1 だけ、段階 1 と 2 の 3 つの設定で通る。CI の bench（Linux x86_64、Linux aarch64、macOS）も 3 環境で通る。
- メインの Store は、それを使うスレッドの Store が全部無くなった時に解放する（参照カウント）。実行の終わりには、使い回し用に取っておいたスレッドの Store も捨てる。
- メモリ（Linux、Docker、ゲストのスタック 64KB、待っているスレッド 1 本あたり、08 と同じ測り方）:

  | | 1 本あたり |
  | --- | --- |
  | native | 8.3KB |
  | main の greent | 7.9KB |
  | このブランチ、既定 | 8.2〜8.4KB（3 回） |
  | このブランチ、共有 Instance | 5.2〜5.5KB（4 回） |

  既定は main と揺れの範囲（±0.3KB）で同じ。共有 Instance で 1 本あたり 2.4〜3.2KB 減る。README の greent 12.8KB は、今の Docker の環境では main でも再現しなかった（原因は未確認）。
- 速さ: spawn、pingpong、mandel、zstd とも、3 つの設定で誤差の範囲。予約レジスタで 1 本減るレジスタも、aarch64 と x86_64 の mandel と zstd で差が出なかった。
- テーブルを書き換えるモジュールも、書き換え可能なグローバル変数が 5 つ以上あるモジュールも、共有 Instance で動く。`scripts/check.sh` が `guests/wat/` の `writes-table.wat`、`five-mutable-globals.wat`、`thread-globals.wat`、`thread-tables.wat` で確かめ、CI は共有 Instance でもテスト一式を回す。

### 確かめ方の結果

- **wasmtime の wast テスト**（仕様、wasmtime 独自、コンポーネントモデル）: 予約レジスタの設定で 1626 本中 1624 本が通る（`scripts/wasmtime-wast.sh`、CI の Linux x86_64 と aarch64）。除外した `fuel/costs.wast` の 2 本は、予約レジスタなしでもテーブルの遅延初期化を切ると同じように失敗する（wasmtime のテストが遅延初期化を前提にしている）。スクリプトはこれも毎回確かめる。このテストで次の不具合を見つけて直した。
  - コンポーネントから wasm に入る時、呼び出し元の vmctx がコンポーネント用のレイアウトなのに、コアの vmctx として Store の文脈を読んでいた。呼び出し元がコアの vmctx の時だけ、そこから取るようにした。
  - wasm の中で例外を捕まえる時、handler へ直接飛ぶので、途中の Rust の関数が使った予約レジスタが戻らなかった（`throw_ref.wast` が止まらなかった）。飛ぶ処理（aarch64 と x86_64 のアセンブリ）で予約レジスタを設定し直す。ほかのアーキテクチャでは予約レジスタの設定そのものを拒否する。
  - 書き換え可能なグローバル変数を持つ Instance を、1 つの Store に 2 つ作れなかった。スレッドごとにするのを、共有メモリを持つモジュールだけにした。
- **使い回し**: 終わったスレッドの Store（と Instance）を次のスレッドに使い回すと、テーブル、passive な要素セグメント、書き換え可能なグローバル変数が引き継がれていた（既定の設定でも）。CI の Linux aarch64 で、最後のスレッドを作る前に終わったスレッドがあった時に `thread-tables.wat` が失敗して分かった。共有 Instance では、使い回す時に `Store::reset_shared_module` で初めの状態に戻す。スレッドごとに Instance を持つ既定の設定では戻せないので、テーブルを書き換えず、書き換え可能なグローバル変数が `__stack_pointer` と `__tls_base` だけのモジュールに限って使い回す。`thread-tables.wat` は、スレッドを 2 回に分けて作り、2 回目が必ず使い回しの上で動くようにした。
- **わざとバグを入れる確認**: 5 つ目以降のグローバル変数を共有の vmctx に置く、テーブルを共有の Instance から引く、の 2 つで、`thread-globals.wat` と `thread-tables.wat` がそれぞれ失敗した（直した版は通る）。
- **トラップの報告**: スレッドでトラップした時の報告（関数名入りのバックトレースと終了コード）が、既定と共有 Instance で同じになることを `check.sh` が比べる。
- **ThreadSanitizer**: ファイバーの切り替えを TSan に知らせる処理（`--cfg greent_tsan`、`patches/wasmtime-fiber-tsan.patch`）を足したが、スレッドを使うと既定の設定でも TSan が落ちる（macOS ではファイバーの開始の所、Docker の Linux aarch64 では TSan の初期化、GitHub の Linux x86_64 ではセグメンテーション違反）。greent の handoff、スタックを詰める処理、スタックの使い回しを切っても同じで、スレッドを使わないモジュールは通る。TSan が見えるのはホスト側の Rust のコードだけでもあるので、ここで止めた。CI のステップ（`scripts/tsan.sh`）は調査用に残し、失敗しても CI を止めない。
- **shuttle のモデル**: 今回の変更は、新しい同期の仕組み（ロックや atomic を組み合わせた手順）を足していない。共有 Instance に書くのは atomic な 1 命令（`data.drop`）だけで、ほかは Store ごとの状態なので、モデルにする対象がない。

実装で分かったこと:

- `VMStoreContext` は 8 バイト境界にしか揃っていなかった。16 バイト境界を前提とする `VMGlobalDefinition` をその末尾に置いたところ、x86_64 でホスト側の `movaps` が落ちた（aarch64 は揃っていない書き込みを許すので落ちなかった）。構造体を 16 バイト境界に揃え、位置をコンパイル時に検査するようにした。
- ホストから wasm に入る trampoline は、Store の文脈を、呼ばれる関数の vmctx ではなく、呼び出し元（`caller_vmctx`、呼んでいる Store の既定の呼び出し元）から取る。共有 Instance の vmctx は、最初に作った Store の文脈を指しているため。
- 組み込み関数は、別の Store の Instance を `u32::MAX` の番号で受け取る。想定していない組み込み関数がそれを Store の一覧で引くと、範囲外の参照で止まる。実際に、テーブルの遅延初期化を切り忘れていた時はこれで止まって原因が分かった。

### 待っているスレッド 1 本あたりに残っているもの（段階 3 の調査）

共有 Instance で、ヒープの確保を大きさごとに数えた（macOS、待っているスレッド 1,000 本と 5,000 本の差）。合計 5.4KB。段階 3 で減らした結果は docs/11 にある。docs/11 で、上の表のようなメモリの値が、コンパイルのキャッシュが空のまま測ると 1 本あたり 3〜4KB 少なく出ることが分かった。上の表の値もその影響を受けていた可能性が高い。

| 中身 | バイト |
| --- | --- |
| 待っている間のホスト側スタックの退避分（`stack_cache::compact`） | 2384 |
| Store 本体（`GcStore` を Box に入れた後） | 1088 |
| spawn したスレッドの future | 408 |
| greent のタスク（`Arc<Task>`、128 バイト境界に揃えているため隙間 112 バイト） | 384 |
| モジュールの登録表、`WaiterHandle` ほか | 約 1KB |

退避分の内訳は、wasm のフレームが 736 バイト、ホスト側が約 1.6KB（ファイバー切り替えのレジスタ保存 160、wasmtime の中断処理 224、greent の `wait_on` 272、wasmtime のホスト関数の入口 192、wasmtime の wasm への入口 784）。残りはどれも 100〜300 バイト単位で、詰めても 1 本あたり 0.3〜0.5KB と見ている。モジュールの登録表は、外すとスレッドでトラップした時のバックトレースから wasm の関数名が消えるので残した。

## 危険

- 予約レジスタで、生成コードが使えるレジスタが 1 本減る。aarch64（汎用レジスタ 31 本）では影響は小さいと見ている。x86_64（16 本）では、計算の重いコードが少し遅くなるかもしれない。段階 1 で測る。
- wasmtime の実行時の `unsafe` は、多くが「Store は 1 つのスレッドしか触らない」ことを前提に正しさを説明している。段階 2 で、その前提に頼る箇所を全部洗い出して、ThreadCtx か同期に置き換える必要がある。
- wasmtime の上流を取り込むたびに、この変更を移す手間が大きくなる。
