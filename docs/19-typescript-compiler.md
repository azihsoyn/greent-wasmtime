# 型付き TypeScript を前もって wasm にする（2026-12-14）

## 目的

TypeScript を複数コアで並列に動かすのが greent の最終目標で、その速さは各スレッドの中の速さで決まる。QuickJS はインタプリタなので、1 スレッドで Node.js や Bun の数十分の一にとどまる（[13](13-quickjs.md)）。NightMonkey で実行中に wasm にしても、Octane で QuickJS の 2.3〜16 倍、Richards で Node の 1/3.8 まで（[18](18-javascript-compiled-at-run-time.md)）。

TypeScript には型が書いてある。型の通りに動く部分は、JIT と同じ推測をしなくても前もって wasm にできる。`crates/greent-tsc` は、型付きの TypeScript を WasmGC を使う wasm に前もってコンパイルする。

## 作る前の確認

コンパイラが出すはずの wasm を手で書き、greent で測った（Apple M5 Pro、5 回の最速）。

| | 手書きの wasm | Node 26 | Bun 1.3 | QuickJS（greent） |
| --- | ---: | ---: | ---: | ---: |
| fib(30) × 4 | f64 11.2 ms / i32 6.7 ms | 16.4 ms | 10.8 ms | 約 190 ms |
| Richards 1 回 | 47 µs | 44 µs | 40 µs | 2,274 µs |
| Splay 1 回 | 69〜71 µs（rope 文字列） | 85 µs | 84 µs | 1,164 µs |

Richards は、GC オブジェクトから読んだ funcref を `call_ref` で呼ぶと 146 µs だった。クラス番号の i32 と `call_indirect` で 74 µs、`GREENT_INLINING=true` で 55 µs、クラス番号の `br_table` と直接呼び出しで 47〜49 µs になった。Node・Bun に届く上限があることを確かめてから作り始めた。

## 既存のツール

| ツール | 出力 | 使わなかった理由 |
| --- | --- | --- |
| js2 | JS/TS → WasmGC | TypeScript で書かれていて Node が要り、greent の 1 つの実行ファイルに組み込めない。`number` は常に f64 |
| Wasmnizer-ts | TS → WasmGC | 2024 年 4 月から更新が止まっている |
| Static Hermes | 型付き JS → ネイティブ | wasm を出さない |
| Porffor | JS → wasm | WasmGC を使わず線形メモリにオブジェクトを置く |
| AssemblyScript | TS 風の言語 → wasm | TypeScript そのものではない |

greent-tsc は Rust で書き、構文解析は swc を使う。greent に組み込める。ほかのツールとの違いは次の 4 つ。

- 整数版: 整数しか入らない `number` を i32 にした版を作る
- greent と Cranelift に合わせた出力
- shared struct によるマルチスレッド（[17](17-shared-everything-threads.md)）
- greent への組み込み（`greent app.ts` で動く）

## 仕組み

- `number` は f64。副作用の無い関数には整数版も作る。整数版は、整数しか入らない `number` を i32 にする。足し算・引き算・掛け算があふれるか -0 になると整数版は例外を投げ、呼び出し側が f64 版を最初からやり直す。副作用が無いので、やり直しても答えは同じ
- クラスは WasmGC の struct。先頭のフィールドがクラス番号の i32。メソッドの実装が 1 つなら直接呼び、複数ならクラス番号を比べて `ref.cast` してから呼ぶ
- クロージャは、関数の番号と取り込んだ変数を持つ struct。呼び出しは、関数の表を引く `call_indirect`。関数への参照を持って `call_ref` で呼ぶより速く、struct を shared にするときに関数まで shared にしなくて済む
- 扱えない構文はその場所を示すエラーにする。プログラムは全部コンパイルできるか、QuickJS で動くかのどちらか

## マイルストーン

| # | 内容 | 状態（2026-12-14） |
| --- | --- | --- |
| 1 | 数と真偽値 | 済（#178）。fib(30) × 4 は 10.8 ms |
| 2 | 整数版 | 済（#178）。fib(30) × 4 は 6.5 ms |
| 3 | クラス | 済（#181）。Richards は既定で 30.0〜31.6 µs（整数の引数以降。整数のフィールドで 34.4〜35.7 µs、#186 で 41.6〜42.5 µs、それまでは 84〜109 µs） |
| 4 | 配列と rope 文字列 | 途中。配列の `push`・`pop` は済。100 万個の `push`・合計・`pop` × 20 は起動込みで 135 ms（Bun 129 ms、Node 290 ms）。文字列は連結・`length`・`charCodeAt`・`===`・大小比較、メソッドの `slice`・`substring`・`charAt`・`indexOf`・`lastIndexOf`・`includes`・`startsWith`・`endsWith`・`repeat`・`trim`・`trimStart`・`trimEnd`・`concat`・`split`、`String.fromCharCode`、テンプレート文字列、数値と文字列の `+` まで済。数値は JavaScript と同じ、読み戻して同じ値になる最短の桁で書く（`console.log` も同じ）。100 万文字の連結と `charCodeAt` での読み出し、短い文字列の連結と比較 20 万回を × 10 で 73 ms（Bun 52 ms、Node 234 ms）。100 万文字の rope を作って平坦化する × 100 は 197 ms（Bun 186 ms） |
| 5 | クロージャ・union・ジェネリクス・例外・import | 着手。クロージャは済：アロー関数と関数式を値にでき、関数の型 `(x: number) => number`、トップレベルの関数を値として渡すこと、外の変数の取り込み（宣言した関数と同じ値を読み書きする）、アロー関数の中の `this` が使える。for の `let` の変数の取り込みはまだ（ループの中で `const` に写せば使える）。クロージャを作る関数と呼ぶ関数には整数版を作らない。union も済：`number | string` のような型は `anyref` で持ち（数値は箱に入れる）、`typeof`・`instanceof`・`null` との比較で `if`・`?:`・`&&` の中と、return する `if` の後で絞り込む。例外も済：`throw` はどの値も投げられ、`try`・`catch`・`finally` と `Error`（とその派生クラス）が使える。`catch` の変数は `instanceof` か `typeof` で絞って使う。`finally` のある `try` の中の `return`・`break`・`continue` はまだ。ジェネリック関数も済：型引数の組ごとに 1 つずつ関数を作る。型引数は書いても、引数の型から推論させてもよい（クロージャの引数は、ほかの引数から分かった型で型を付けて最後に推論する）。ジェネリックなクラスはまだ |
| 6 | 型の無い部分を QuickJS と混ぜる | |
| 7 | `greent app.ts` で動かす | |
| 8 | マルチスレッド（shared struct・Worker・Atomics） | |
| 9 | 型の無い JS: プログラム全体で型を推論する | |
| 10 | 推論が外れる所にガードと戻り道を置く（整数版と同じ形） | |
| 11 | greent の中で実行時にコンパイルする（JIT）。9 と 10 で届かない分を測ってから | |

9〜11 は型の書いていない JS のため。型を推論できれば、型付きの TypeScript と同じ経路でコンパイルできる。推論が外れる所は、整数版と同じく確かめてから戻る。

## 残り

Richards は 42 µs で、Node（43.3 µs）に並んだ（#186）。差の大半は数の型ではなかった。プロファイルでは、GC オブジェクトのフィールドを読むたびに、GC ヒープの範囲チェックとヒープの先頭番地の読み直しが付いていた。greent は例外を使うモジュールのために、GC ヒープを 1 MiB の移動するものにしていたからだ。いまは GC の型を自分で定義するモジュールだけ、Wasmtime の既定（4 GiB の予約、32 MiB のガード、移動なし）にし、インライン化もする。

次のプロファイルでは、`TaskControlBlock.run` の約 2 割が、`state` フィールドの f64 を i32 に変える命令と範囲の確認だった。`state` はビット演算にしか使わない。そこで、定数とビット演算の結果と i32 のフィールドしか入らない `number` のフィールドを i32 で持つようにした。ほかの値を入れる所が 1 つでもあれば、次のコンパイルで f64 に戻す（整数版の関数と同じ、やり直しのコンパイル）。i32 のフィールドどうしの `+` などは、整数版の関数の中でなければ f64 で計算するので、int32 を超えても JS と同じ結果になる。Richards は 42 µs から 34.6 µs になり、Bun（40 µs）より速い。

`id` や `priority` のフィールドは、コンストラクタの引数を入れるので f64 のままだった。そこで、メソッドとコンストラクタの `number` の引数も、どの呼び出しも int32 を渡し、中で int32 以外を代入しないうちは i32 にした。上書きするメソッドは、最初に宣言したクラスのメソッドと同じ型の引数を持つ。Richards は 30.6 µs になった。残る f64 のフィールドは、`count++` のような数え上げで、int32 を超えうるもの。

次は、プロファイルで次に大きいものから詰める。GC の型を定義するモジュールがスレッドを作ると、スレッドごとに 4 GiB の予約と解放が起きるので、マルチスレッドに進むときに見直す。
