# TypeScript を Worker で並列に動かす（2026-12-05）

## 目的

TypeScript を複数のコアで並列に動かす。題材は QuickJS（quickjs-ng v0.18.0）で、Worker 1 個を greent のグリーンスレッド 1 本として動かす。ここでは次の 4 つを扱う。
- Worker を wasm で使えるようにする
- TypeScript をそのまま動かす
- Worker 1 個あたりのメモリを減らす
- 標準の Web Worker の API にそろえる

コードは `guests/quickjs`（`build.sh` と 5 つのパッチ）と `src/ts.rs`。

## Worker を wasm で動かす（`worker-wasi.patch`）

QuickJS は「WASI にスレッドは無い」前提で、スレッド・Worker・Atomics をまとめて外していた。`-pthread` でビルドしたとき（`_REENTRANT`）は使うようにした。ほかに 3 か所を直した。

- Worker へのメッセージの通知に `pipe()` と `poll()` を使っていた。WASI preview 1 には `pipe()` が無いので、受け取る側のスレッドごとに条件変数を持ち、そのスレッドが読むパイプがそれを起こすようにした。
- スレッドの開始関数を `void *(*)(void *)` に型を変えて呼んでいた。wasm は間接呼び出しで型を確かめるので、トラップした。間に関数を 1 つ挟んだ。
- Worker のスレッドの C スタックは 2 MiB で、wasm のメモリから取る。1 GiB のメモリでは約 450 個で尽きた。256 KiB にして、JS のスタックの上限をその半分にした。

## TypeScript をそのまま動かす（`typescript.patch`、`src/ts.rs`）

greent に host import `greent.strip_types` を足した。TypeScript の型の部分を空白に置き換える。Node.js と同じ `swc_ts_fast_strip`（strip-only）を使う。

- 型を同じ長さの空白にするので、エラーの行と列は `.ts` のファイルのとおりになる。
- `enum` や値を持つ `namespace` のように、コードを生成する必要がある構文はエラーになる（Node.js と同じ）。
- 結果はファイル名とソースをキーにキャッシュする。同じファイルを読み込む Worker が 1,000 個あっても、変換は 1 回で済む。
- 変換をホストで行うので、Worker ごとの JS のランタイムに変換器を読み込まずに済む。
- 代わりに greent のバイナリが 15.3 MB から 22.5 MB になる（swc の分）。

## Worker 1 個あたりのメモリ

待っている Worker 1,000 個の RSS から、1 個あたりの量を出した（Apple M5 Pro、コンパイル結果がキャッシュされた状態）。ビルドした直後の 1 回目は、コンパイラが使ったメモリがプロセスに残るので、90 MB ほど多く出る。

| | 1 個あたり |
| --- | --- |
| 最初（`worker-wasi.patch` のみ） | 約 194 KB |
| 小さいブロック用のプールの最初のページを小さくする（`small-arenas.patch`） | 約 141 KB |
| 組み込みを使われたときに作る（`lazy-intrinsics.patch`） | 約 114 KB |
| Web Worker の API（`web-worker.patch`） | 約 118 KB |
| 参考: ネイティブの qjs（OS のスレッド） | 約 250 KB |

ほぼ全部が wasm のメモリの中にある。greent 側のファイバーのスタックは、待っている間は返している。

### 小さいブロック用のプール

QuickJS は malloc の上に、大きさで 31 区分に分けたプールを持つ。使った区分ごとに 4 KB のページを取る。作ったばかりのランタイムはほとんどの区分を使うので、92 KB 分のブロックのために 4 KB のページを 42 枚（166 KB）抱えていた。

各区分の最初のページを 512 バイトにし、使われるにつれて 4 KB まで倍々に増やすようにした。

| 最初のページ | 1 個あたり | Worker 1,000 個を作る時間 |
| --- | --- | --- |
| 4 KB（もとのまま） | 194 KB | 80〜86 ms |
| 256 B | 141 KB | 110〜115 ms |
| 512 B（採用） | 143 KB | 88〜90 ms |
| 1 KB | 156 KB | 95 ms |
| プールを使わない | 125 KB | 約 710 ms |

ページを小さくするほど、Worker を作る時間が延びる。wasi-libc の malloc は全スレッドで 1 本のロックを共有していて、malloc を呼ぶ回数が増えるからだ。greent のワーカーを 1 本にすると、どの版も約 120 ms で同じになる。プールを使わない版は、Octane の typescript でも 9% 遅くなった。

### 組み込みを使われたときに作る

組み込みを 1 つずつ足して、増える量を wasm で測った。

| 部分 | 増える量 |
| --- | --- |
| ランタイム（組み込みの atom 約 230 個と表） | 20.5 KB |
| コンテキスト（組み込みなし） | 5.2 KB |
| 基本の組み込み（Object、Function、Array、String、Error など） | 19.8 KB |
| TypedArray・ArrayBuffer | 11.7 KB |
| Date / Map・Set / Promise / atob・btoa / RegExp | 各 3〜4 KB |
| qjs:std・qjs:os | 5.9 KB |

Date、RegExp、Map/Set、TypedArray（ArrayBuffer、DataView、Atomics を含む）、WeakRef を後回しにした。対象を作るきっかけは次の 2 つ。
- グローバルの名前を初めて読んだとき
- QuickJS の中でそのクラスが要ったとき（正規表現のリテラル、`"abc".match("b")`、TypedArray の入ったメッセージを受け取ったとき）

作り方は次のとおり。
- 作るまでも、グローバルの名前は同じ属性と同じ順番で並べておく。QuickJS の AUTOINIT（初めて読んだときに作るプロパティ）を使う。
- 作るときは、`ctx->global_obj` を一時的な入れ物に差し替えてから `JS_AddIntrinsicX` を呼ぶ。
- Promise は後回しにしない。モジュールを読み込むときに必ず使うからだ。
- atob/btoa と Atomics は、もともと AUTOINIT だった。

確かめたこと:
- `Reflect.ownKeys(globalThis)` の 78 個は、属性と値の種類も含めて変更前と一致した。
- QuickJS 付属のテストの出力も一致した。
- Octane の typescript の命令数は変わらなかった（108.1〜108.2G）。

### atom は共有しなかった

atom（組み込みの名前の表、約 31 KB）は全 Worker で同じ中身だが、共有しなかった。理由は次のとおり。
- atom の文字列は、JS の文字列の値としてそのまま使われる。たとえば `typeof x` が返す `"number"` は atom そのものだ。
- 使うたびに参照カウントを書き換える。共有すると、複数のスレッドが atomic でない命令で同時に書き換える。数がずれて、0 になると使用中の文字列が解放される。
- 組み込みの Symbol は WeakMap のキーにでき、そのときも atom の中身を書き換える。
- 参照カウントを atomic にするか、共有かどうかを毎回確かめると、値を複製するたびの処理が重くなる。

## 並列の伸び方

Octane の 4 種目を、Worker 1 個あたり同じ回数だけ回した。Worker 6 個のときにかかった時間を、1 個のときと比べた倍率（1.00 が理想）。Apple M5 Pro（高性能コア 6 個）で、負荷が高い中で測った。

| 種目 | greent（Cranelift） | greent（LLVM） | ネイティブ |
| --- | --- | --- | --- |
| richards（確保が少ない） | 1.07 | 1.15 | 1.08 |
| deltablue | 1.08 | 1.09 | 1.11 |
| raytrace | 1.12 | 1.13 | 1.11 |
| splay（確保と GC が多い） | 1.52 | 1.60 | 1.50 |

並列の伸び方はネイティブとほぼ同じだった。malloc のロックも greent の仕組みも、6 並列までは足を引っ張っていない。splay が伸びないのはネイティブも同じで、マシン側の限界と見ている。

1 本あたりの速さは、LLVM でネイティブより 3〜21% 遅い。差がいちばん大きいのは raytrace（+21%）。Math の関数を測ると、差が大きいのは sin（+35%）だけで、ほかは 0〜13% だった。raytrace は sin をほとんど使わないので、差は JS を解釈して実行する部分全体のものと見ている（docs/13 と同じ）。

## Web Worker の API（`web-worker.patch`）

`os.Worker` の上に、標準の Web Worker の API を C で足した。ブラウザ、Deno、Bun と同じコードが動く。

```ts
// main.ts
const w = new Worker("./square.ts", { type: "module" });
w.onmessage = (e: MessageEvent<number>) => { console.log(e.data); w.terminate(); };
w.postMessage(7);

// square.ts
self.onmessage = (e: MessageEvent<number>) => postMessage(e.data * e.data);
```

- メッセージに種類（通常、エラー、終了）を持たせた。
  - Worker が捕まえなかったエラーは、親の `onerror` にファイル名と行番号付きで届く。
  - Worker が終わると、親はその Worker を待つのをやめる。今までは、親が `onmessage` を設定したままだと永遠に待っていた。
- `terminate()` は、Worker の入力のパイプに印を付けて起こす。Worker の割り込みのハンドラが、走っているコードも止める。`Atomics.wait` で止まっている Worker は、待ちが終わるまで止まらない。
- Worker の中から Worker を作れるようにした。Worker が終わると、その Worker が作った Worker も止まる。
- 最初は JS の薄い層で書いた。Worker ごとにコンパイルするので、1 個あたり +45 KB、作る時間が倍になった。そのうえ層の中の正規表現のリテラルが、後回しにした RegExp を作らせた。そこで C で書き直した。
  - 増える量は 1 個あたり +4 KB、Worker 1,000 個を作る時間 +約 10 ms。
  - メッセージの往復は 0.9 µs から 1.0 µs になる。イベントに `type` と `target` が付く分だ。
- 次のものは無い: `MessageChannel`、`importScripts`、`name` などのオプション、`structuredClone`。転送リストは受け付けて無視する（コピーで渡す）。

## 残り

- Worker 1 個あたり約 118 KB の大半は、JS のランタイム 1 つ分だ。内訳は、ランタイムと atom で 20 KB、基本の組み込みで 20 KB、Promise、qjs:std/os、スタックなど。Worker ごとにランタイムを持つ限り、goroutine（数 KB）には届かない。
- wasi-libc の malloc はロックが 1 本で、Worker を一度にたくさん作ると、そこで待つ。
