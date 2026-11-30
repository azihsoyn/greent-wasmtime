# ファイバーの直接の受け渡し（wasmtime の fork、2026-11-30）

`05` の時点では、park 1 回でファイバーの切り替えが必ず 2 回起きていた（待つスレッドのファイバー → ワーカーのスタック → 次のスレッドのファイバー）。wasmtime と、そのファイバーの crate を fork して、待つスレッドのファイバーから次のスレッドのファイバーへ直接飛べるようにした。

パッチは `patches/`、当て方は `scripts/vendor-wasmtime.sh`（cargo のキャッシュから `vendor/` にコピーしてパッチを当てる。`vendor/` は git の管理外）。aarch64 の unix だけで有効で、ほかのアーキテクチャでは今までどおり普通に止まる。

## 仕組み

### ファイバーの crate（`patches/wasmtime-internal-fiber-51-handoff.patch`）

各ファイバーのスタックの先頭には欄が 2 つある。`[top - 8]` は再開した側の結果欄（`RunResult` の `Cell`）へのポインタ、`[top - 16]` は「いま走っていない側の SP」を入れる交換用の欄。

- `wasmtime_fiber_handoff(from_top, to_top)`（aarch64 のアセンブリ）: from の交換欄から「再開した側の SP」を取り出して代わりに from の SP をしまい、to の交換欄から to の SP を取り出して代わりに「再開した側の SP」を入れ、to へ飛ぶ。つまり to は from の戻り先を引き継ぐ
- `Suspend::handoff(to, val)`: 結果欄へのポインタも to に移し、to への再開値をそこに書いてから上を呼ぶ。自分がまた再開されたら、自分の結果欄から再開値を受け取って返る
- `Fiber::resume_any` / `set_done` / `clear_resume_slot`: 受け渡しの後は、再開した側に戻ってくるのが別のファイバーのことがあるので、「終わったか」の印は呼び出し側が実際に戻ってきたファイバーに付ける

### wasmtime（`patches/wasmtime-51-fiber-handoff.patch`）

wasmtime はファイバーを再開するたびに、Store ごとの状態（TLS の呼び出し記録、スタックの上限、ガード領域、`current_suspend` / `current_future_cx`、実行器）を入れ替える。

- 再開前に退避した値（`PriorFiberResumeState`）を、`resume_fiber` のローカル変数から `StoreFiber::prior` に移した。受け渡しのとき、ファイバー自身のスタックの上で元に戻せるようにするため
- スレッドローカルの `INSTALLED` が、今どの Store のどのファイバーが入っているかを持つ。`resume_fiber` はワーカーに戻ってきたとき、`INSTALLED` が指すファイバー（受け渡しの後なら別の Store のもの）の後始末をする。それが終わっていたら結果を `StoreFiber::completed` に預け、その Store の `FiberFuture` が次に poll されたときに返す
- Store の `parked_fiber` は、止まっていて受け渡しの相手にできるファイバーを指す（`FiberFuture` の中、pin されているので動かない）
- `BlockingContext::handoff`: 自分の状態を、普通に止まったときに再開した側がするのとまったく同じ手順でしまい、相手の状態を `resume_fiber` と同じ手順で入れてから飛ぶ
- 公開 API: `HandoffTarget`、`Store::handoff_target`、unsafe な `Caller::block_on_poll_handoff(poll, pick)`

### mnwasm の実行系（`src/executor.rs`）

- 待つ必要が出たら `pick_handoff` が相手を選ぶ。① 自分のワーカーの `runnext` にいて、ファイバーが止まっているスレッド。② 同じ連鎖の中で、このワーカーの上で起こされたスレッド（起こされた順）
- 連鎖は 1 回の poll につき 61 回まで。超えたら普通に止まり、ワーカーのキューの公平さを保つ

## 安全のための決まり

最初に poll されたスレッド（連鎖の持ち主）の `run_task` → `FiberFuture::poll` → `resume_fiber` の呼び出しが、ワーカーのスタックに残っている。連鎖のどのファイバーも、最後はこの呼び出しに戻ってくる。

そのため、**連鎖に入ったスレッドは、持ち主の poll が返るまで、このワーカーが持ち続ける**。状態は RUNNING か NOTIFIED のままで、どのキューにも入れない。だから、ほかのワーカーがその Future を poll することはなく、同じファイバーが 2 か所から触られることもない。持ち主の poll が返ったら手放す。止まっていて起こされていないスレッドは IDLE に、起こされたスレッドや受け渡しの最中に終わったスレッドはキューに戻す（後者は次の poll で `completed` の結果を受け取る）。

## 結果（Apple M5 Pro、load average 7〜8、同じ回の中で 9 回の中央値）

| 負荷 | ワーカー | 改善の前（`04` の後） | fork の前（`05` の最後） | 今 |
| --- | --- | --- | --- | --- |
| WAT pingpong（park 約 20 万回） | 1 | 69.7ms | 34.2ms | 17.8ms |
| | 4 | 17.8ms | 9.6ms | 4.8ms |
| | 16 | 6.6ms | 5.0ms | 2.7ms |
| std pingpong | 1 | 76.6ms | 42.8ms | 26.6ms |
| | 4 | 19.3ms | 12.5ms | 7.2ms |
| | 16 | 9.7ms | 6.8ms | 4.9ms |

ネイティブ（OS スレッド 1:1）の std pingpong は 274〜289ms。spawn と spawnloop は fork の前と同じ（ばらつきの範囲）。

ワーカー 1 本の WAT 版で、受け渡しは約 19.6 万回、実行系の poll は約 3,700 回になった（受け渡しなしでは poll が約 20 万回）。park 1 回は約 85ns。

### 起こされた連鎖のスレッドの選び方

最初は連鎖を先頭から走査していた（最大 61 個）。このワーカーの上で起こされたスレッドをリストに積んで取り出す形にすると、ワーカー 8 本で 4.4 → 3.4ms、16 本で 3.4 → 2.4ms。ワーカー 1 本では 17.0 → 17.7ms と少し遅くなる（起こすたびにスレッドローカルを読むため。macOS のスレッドローカルは関数呼び出しになる）。

## 残っているもの

ワーカー 1 本の WAT 版の内訳（`sample`）: 受け渡しのアセンブリが約 25%（切り替え 1 回分）、wasmtime の Store ごとの状態の入れ替え（TLS の restore / push、スタックの上限など）が約 15%、Parker の wait / notify が約 13%、ホスト関数の呼び出しの枠組み（`catch_unwind_and_record_trap`）が約 5%。

## 確かめたこと

`scripts/check.sh 4`: 全部のゲストの負荷（タイムアウト付きの wait を混ぜる `timeouts` を含む）を、ワーカー 1・2・4・16 本で 4 回ずつ、計 112 回。失敗 0。

## 残りを削る（同じ日の続き）

受け渡しの後に残っていた部分のうち、削れると見積もったものを削った。

| 変更 | 効果 |
| --- | --- |
| 待ち行列: 区画ごとに HashMap → (アドレス, 札) の FIFO を区画の中に直接持つ（`SmallVec`）。札は使い回しの置き場から借りる `&'static`（参照カウントなし、捨てない）。waker は一度登録したら取り出さない | WAT 1 本 17.1 → 15.0ms、std 1 本 26.2 → 23.2ms |
| ↑ の途中で、区画の列をヒープに置いた版は 16 本で 18% 遅くなった。区画ごとの小さなバッファを malloc が 2 つずつ同じキャッシュラインに並べ、別のコアが別の区画を触っても取り合っていた。区画の中に直接持つ形で解消 | |
| wasmtime: 受け渡しで TLS の呼び出し記録を外して積み直すのを 1 回でまとめる（`AsyncWasmCallState::handoff`）。今入っているファイバーの記録をスレッドローカルから `resume_fiber` のスタックの欄に移す | WAT 1 本 約 4% |
| 実行系の `CURRENT` を `RefCell<Option<Rc<…>>>` から生ポインタの `Cell` に | 2〜5% |

この続きの最初（受け渡しを入れた直後）と最後を、同じ回の中で比べた（11 回の中央値）。

| 負荷 | ワーカー | 最初 | 最後 |
| --- | --- | --- | --- |
| WAT pingpong | 1 | 17.1ms | 14.1ms |
| | 4 | 4.6ms | 3.8ms |
| | 16 | 2.3ms | 2.1ms |
| std pingpong | 1 | 26.6ms | 23.1ms |
| | 4 | 7.4ms | 6.5ms |
| | 16 | 4.7ms | 4.3ms |

park 1 回は約 85ns → 約 70ns。spawn と spawnloop は変わらない。

削らなかったもの:
- 受け渡しのアセンブリ（約 22%）: 関数呼び出しの規約で保存が必要なレジスタを退避して戻すだけの最小限のコード
- `BlockingContext::handoff` の中の状態の入れ替え（約 15%）: 2 つの Store の値を書き換える細かい処理の積み重ねで、削るほど壊れやすくなる
- ホスト関数の呼び出しの枠組み（約 5%）: wasmtime が panic と trap を受け止めるための枠
