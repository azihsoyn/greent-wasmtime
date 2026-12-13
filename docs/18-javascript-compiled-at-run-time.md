# JavaScript を実行中に wasm にする（2026-12-13）

## 目的

QuickJS は wasm の中でインタプリタとして動くので、1 スレッドの速さは Node.js や Bun の数十分の一にとどまる（Octane の Richards で約 60 分の一）。wasm の中では JIT が自分で機械語を書けないためで、JS エンジンを替えてもインタプリタのままでは差は縮まらない。

[NightMonkey](https://github.com/bytecodealliance/nightmonkey) は SpiderMonkey の上で JS を wasm にコンパイルする。手元のビルドでは、前もってコンパイルした StarlingMonkey が Octane で QuickJS の 4.5〜14 倍だった。NightMonkey には、走っている wasm のエンジンが自分のスクリプトのコンパイルをホストに頼み、ホストができた関数を同じインスタンスに足す経路（in-process）もある。greent ではこれをホスト関数として実装した（`--features night`、`src/night.rs`）。

## 仕組み

| ホスト関数 | すること |
| --- | --- |
| `env.night_compile(req, len, resp)` | ゲストの JS ヒープを登録ブロックからたどり、NightMonkey のコンパイラ（`night-compiler`）でスクリプトを wasm にし、呼んだスレッドの関数表に足す |
| `env.wasm_add_funcs` / `wasm_add_funcs2` | ゲストが自分で作った関数（関数型とコード本体）を同じように足す |
| `env.wasm_table_size` | 関数表 0 の大きさ |

- 足す関数は 1 つの新しいモジュールにまとめ、呼んだスレッドの Store でインスタンス化する。このモジュールはゲストのメモリ・関数表・global を import する。そのため、これらの import を受けるモジュールは読み込み時に書き換え、すべて `__wjr_*` という名前で export し、関数表の上限を外す。書き換えるのは `env.night_compile` などを import するモジュールだけ
- C の関数ポインタは関数表 0 の添字なので、足した関数の添字をそのまま関数ポインタとして返す
- greent は wasi のスレッドごとに Store と関数表を持つ。足した関数は頼んだスレッドにだけ入る。SpiderMonkey の Worker もスレッドごとに実行環境（JSRuntime）とスクリプトを持つので、これで足りる
- greent の Store は非同期なので、インスタンス化・関数表の伸長・ゲストのアロケータの呼び返しは `_async` を使う。コンパイラは別スレッド（rayon）で動き、ゲストのメモリが要るたびに呼んだ Store へ頼む
- 関数を足したインスタンスは、次のスレッドに使い回さない（`reusable_instances = false`）

## コンパイルする時点

NightMonkey の `--night-inprocess` は、スクリプトを読み込んだ直後、トップレベルを実行する前にコンパイルする。この時点ではプロトタイプもオブジェクトも無いため、型の推測にヒープを使えず、プロパティの読み書きの多くが汎用の呼び出しになる。前もってコンパイルする経路（wizer の snapshot）は、トップレベルを実行した後のヒープを解析に使う。

`guests/nightmonkey/late-compile.patch` は `--night-late` を足す。スクリプトを snapshot と同じく登録し、トップレベルを実行し、そのヒープを記録してから greent にコンパイルを頼み、最後にプログラムの `main()` を呼ぶ。

| Octane（大きいほど速い、greent） | `--night-inprocess` | `--night-late` |
| --- | ---: | ---: |
| Richards | 1,716 | 20,807〜20,980 |
| DeltaBlue | 10,136 | 19,333〜19,650 |

コンパイルは 1 回で 0.3〜0.45 秒（約 300〜400 関数）。

## 速さ

M5 Pro、Octane のスコア（大きいほど速い）。`--night-late` は 3 回の幅、ほかは 1 回。

| | Node.js | Bun | greent + `--night-late` | greent + QuickJS | 対 QuickJS | Node.js との差 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Richards | 80,241 | 82,494 | 20,807〜20,980 | 1,372 | 15 倍 | 3.8 倍 |
| DeltaBlue | 217,012 | 142,570 | 19,333〜19,650 | 1,242 | 16 倍 | 11 倍 |
| RayTrace | 129,942 | 353,641 | 20,477〜21,343 | 2,567 | 8 倍 | 6 倍 |
| NavierStokes | 67,225 | （エラー） | 41,321〜41,510 | 3,699 | 11 倍 | 1.6 倍 |
| Splay | 94,367 | 64,117 | 11,971〜12,199 | 5,207 | 2.3 倍 | 7.8 倍 |
| EarleyBoyer | 164,351 | 141,494 | 45,624〜45,976 | 3,640 | 13 倍 | 3.6 倍 |
| Box2D | 184,346 | 195,037 | 18,234〜18,697 | 6,701 | 2.8 倍 | 10 倍 |

- 同じ SpiderMonkey のインタプリタだけ（`--night-late` なし）は Richards 428 で、QuickJS（1,372）より遅い
- 残りの差は、型を実行して観察できないこと（NightMonkey は推測する）から来る

## 残り

- コンパイルは 1 回だけ。実行中に読み込んだコード（`eval`、後から読むモジュール）はインタプリタで動く
- SpiderMonkey はスレッドなし（wasm32-wasip1）でビルドしている。Worker を動かすには wasm32-wasip1-threads でのビルドと、greent の Worker・`go()`・チャネルの移植が要る
- 実行中に観察した型を使ってコンパイルし直す（JIT）
- ゲストのヒープは、コンパイルを頼んだスレッドが止まっている間に読む。ほかのスレッドが同じメモリに書く場合の扱いは、Worker を動かすときに決める
