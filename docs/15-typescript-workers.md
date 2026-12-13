# TypeScript を Worker で並列に動かす（2026-12-05）

## 目的

TypeScript を複数のコアで並列に動かす。題材は QuickJS（quickjs-ng v0.18.0）で、Worker 1 個を greent のグリーンスレッド 1 本として動かす。ここでは次のものを扱う。
- Worker を wasm で使えるようにする
- TypeScript をそのまま動かす
- Worker 1 個あたりのメモリを減らす
- 標準の Web Worker の API と `node:worker_threads` にそろえる
- Worker より軽い単位のタスク（`go()`）と、タスク同士のチャネル
- スレッド 1 本あたりの速さ

コードは `guests/quickjs`（`build.sh` と 18 個のパッチ）と `src/ts.rs`。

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

### Worker ごとの割り当て器（`rt-malloc.c`）

wasi-libc の malloc は、全スレッドでロックが 1 本しかない。Worker 1,000 個を作る時間は、greent のワーカー 1 本で 92 ms、4 本で 44 ms、18 本で 88 ms だった。4 本を超えると、スレッドはほとんどそのロックを待っていた。

- Worker の JS ランタイムごとに dlmalloc の mspace（wasi-libc の dlmalloc を `MSPACES` 付きでビルドしたもの）を持たせ、そこからロックなしで確保する。ランタイムは自分のスレッドでしか確保・解放しないからだ。メッセージ、SharedArrayBuffer、チャネルはほかのスレッドが解放するので、今までどおり malloc を使う。
- mspace は malloc から 8 KB ずつの塊でメモリをもらう（ロックは塊ごとに 1 回）。塊はページの境界にそろえない（そろえると、その余白が malloc の中で無駄になった）。dlmalloc が空いた塊を探して塊を一つずつ見て回る処理は止めた（小さい塊が多いと、忙しい Worker 1 本で 7% 遅くなった）。
- Worker が終わったら mspace を取っておき、次の Worker に渡す。塊を malloc に返すと散らばって、Worker を作っては終えるたびにメモリが増えた。

| | 前 | 後 |
| --- | --- | --- |
| Worker 1,000 個を作る（greent のワーカー 18 本） | 87 ms | 37〜41 ms |
| 待っている Worker 1,000 個の RSS の最大 | 175.6 MB | 185.1〜185.9 MB |
| 何も import しない Web Worker 1 個（待っている間の 2,000 個と 1,000 個の RSS の差） | 107.6 KB | 116.9 KB |
| Worker 200 個を作って終えるのを 50 回の RSS | 111.6 MB | 90.9 MB |
| 割り当ての多いタスク、1 本 / 6 本同時 | 221 / 295 ms | 221 / 245 ms |

117 KB のうち、JS のランタイム自身が確保しているのは約 56 KB だ（`JS_ComputeMemoryUsage`: atom 20 KB、shape 11 KB、プロパティ 6 KB、オブジェクト 5 KB）。残りはその外にある（スレッドの libc のデータとスタックのページ、メッセージのパイプ、割り当て器）。`qjs:std` / `qjs:os` / `qjs:bjson` を import されたときだけ登録する変更も試したが、待っている間のメモリは測れるほど減らなかったので入れていない。


### ランタイムがたくさん確保してからプールを使う（`arena-lazy.patch`）

待っている Worker の 117 KB のうち、mspace は 98 KB だった。ところが JS のランタイムが数えた確保は 61 KB、dlmalloc の空きの塊は 5 KB しかなかった。残りは、起動の後に半分空いたままの QuickJS の小さいブロック用のプールだった（調べるためのビルドで `JS_ComputeMemoryUsage` と `mspace_inspect_all` を使った）。

- プールを使わないと、待っている Worker は 92.6 KB になるが、確保の多いタスクが 25〜35% 遅くなった（220 ms → 275〜294 ms）。
- `JS_ARENA_LAZY=16384`: ランタイムは最初の 16,384 個の小さいブロックを malloc（Worker なら mspace）からもらい、その後でプールを使う。解放するときは、大きいブロックと同じくブロックの頭で見分ける。
- 空になったプールのページは、その大きさの区分で最後の 1 枚なら捨てずに残す。起動時の長生きのブロックがプールに無いと、短命のブロックしか入らないページを捨てては作り直していた。直す前は、チャネルの `send` + `recv` が 0.32 µs から 0.48 µs になり、`arena_new` がサイクルの 25% を占めた。

| | 前 | 後 |
| --- | --- | --- |
| 何も import しない待っている Web Worker | 116〜117 KB | 92〜93 KB |
| 確保の多いタスク、1 本 / 6 本同時 | 220〜236 / 257〜274 ms | 222 / 256〜257 ms（命令数 +0.9%） |
| 待っているタスク 10 万個の RSS の最大 | 117.4 MB | 117.7 MB |

スレッドの C スタックの大きさは効かなかった（256 KB でも 64 KB でも同じ）。待っているスレッドのスタックの使っていない部分は、greent がもう OS に返している（Worker 1,000 個で 245 MB）。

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

1 本あたりの速さは、LLVM でネイティブより 3〜21% 遅い。差がいちばん大きいのは raytrace（+21%）。Math の関数を測ると、差が大きいのは sin（+35%）だけで、ほかは 0〜13% だった。raytrace は sin をほとんど使わないので、差は JS を解釈して実行する部分全体のものと見ている（docs/13 と同じ）。その後に分かったことは、下の「スレッド 1 本あたりの速さ」に書いた。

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
- 転送リストは受け付けて無視する（コピーで渡す）。`MessageChannel`、`importScripts`、`name`、`structuredClone` は後で足した（下の `web-apis.patch`）。

## `node:worker_threads`（`node-worker-threads.patch`）

Web Worker の API の上に、Node.js 向けのコードが動く JS のモジュールを足した。

```ts
// main.ts
import { Worker } from "node:worker_threads";
const w = new Worker("./square.ts", { workerData: { n: 7 } });
w.on("message", (m) => console.log(m));
w.on("exit", (code) => console.log("exit", code));

// square.ts
import { parentPort, workerData } from "node:worker_threads";
parentPort!.postMessage(workerData.n * workerData.n);
```

- `Worker` はイベントを出すオブジェクトで、`message`、`error`（Worker が投げたのと同じクラスの `Error`）、`exit`、`online` がある。`terminate()` は終了コードの Promise を返す。
- Node.js と同じく、Worker が終わるまでプログラムも終わらない。
- Worker は小さな起動用のモジュールから始まり、`parentPort` と `workerData` を用意してから指定のファイルを読み込む。

AddressSanitizer で、Worker の後片付けで解放済みのメモリを使う不具合が見つかった。Web Worker の API にもあった。ポートのリスナーを解放すると Worker のオブジェクトのファイナライザが走り、同じポートをもう一度解放していた。今は、ポートを外して解放してから、ポートが持っていた値を解放する。

## Web と Node.js の API を足す（`web-apis.patch`）

- `structuredClone`、`new Worker(url, { name })`（`self.name`）、`importScripts`（JS か TS を Worker のグローバルで実行する。Web の標準ではモジュールの Worker には無いが、ここの Worker は必ずモジュールなので用意した）。
- `MessageChannel` / `MessagePort`。ポートは、容量に上限の無いチャネル 2 本の片方の端で、一方で受け取り、もう一方へ送る。メッセージに入れたポートはチャネルと同じく参照で渡る（QuickJS の「参照で渡すクラス」を 4 クラスまで持てるようにした）。そのため転送リストは無視し、送った側のポートも使える。開始したポートは、閉じるまでそのスレッドのイベントループを生かす。全スレッドが MessagePort だけを待っているときは、デッドロックとして報告せず、終了コード 0 で終わる。
- これらのグローバルは、初めて読まれたときに作る（QuickJS に足した `JS_DefineLazyProperty`）。先に作ると Worker 1 個あたり約 8.6 KB 増えた（待っている Worker 1,000 個で RSS 175.2 MB → 183.8 MB）。読まれたときに作ると約 0.5 KB。
- `node:worker_threads`: Node のイベントのメソッドを持つ `MessageChannel` / `MessagePort`、`receiveMessageOnPort`、`SHARE_ENV`、`resourceLimits`（`maxOldGenerationSizeMb` と `stackSizeMb` を Worker の JS のメモリとスタックの上限として効かせる）、`eval: true`、`stdout` / `stderr`（Worker の console の出力を "data" イベントで受け取る）。
- `node:process`: `argv`、`env`、`platform`、`cwd`、`nextTick`、`hrtime`、`exit`（Worker の中では、その Worker をそのコードで終える）、`exitCode`。

### さらに足したもの（`api-more.patch`）

- 互いをキューに入れたチャネルも解放する。チャネルへの参照が全部キューからのものになったら、そのキューからたどれるチャネルを trylock でロックする（取れないものは使われているか、後でまた確かめる）。それぞれへの参照が全部その集まりのキューからなら、どのスレッドも届かないので、キューを解放する。ペアと 3 つの輪を 10 万〜30 万個捨てても RSS は 25 MB のまま（前は 10 万個で 69 MB）。
- `BroadcastChannel`: 全スレッド共通の「名前 → 受け箱（容量に上限の無いチャネル）」の表を持ち、送ると同じ名前のほかの受け箱すべてに値をコピーする。
- 転送リストに入れた MessagePort は、送った後で送り手から切り離す。送り手のほうのメソッドは何もしない。
- 組み込みモジュールの `require`（QuickJS に `JS_FindLoadedModule` を足した）。`eval: true` の Worker の中と、新しい `node:module` の `createRequire` から使える。`import` と同じ実体を返す（組み込みのモジュールにはトップレベルの await が無いので、読み込むと最後まで実行される）。

## タスク: `go()`（`tasks.patch`）

Worker は 1 個あたり約 118 KB、作るのに約 90 µs かかる。`qjs:tasks` は、呼び出しごとに Worker を作る代わりに、Worker のプールで関数を動かす。

```ts
// work.ts
export function fib(n: number): number { return n < 2 ? n : fib(n - 1) + fib(n - 2); }

// main.ts
import { go } from "qjs:tasks";
import { fib } from "./work.ts";
const results = await Promise.all([30, 31, 32].map((n) => go(fib, n)));
```

- `go(fn, ...args)` は結果の Promise を返す。引数と結果は、メッセージと同じくコピーされる。
- プールの Worker の数は `navigator.hardwareConcurrency`。WASI では CPU の数が分からないので、greent のワーカーの数を返す host import `greent.available_parallelism` を足した。
- 関数はスレッドをまたげない。`go` は関数のファイル・名前・行・列を送り、Worker はそのモジュールを読み込んで、同じ場所で定義された同じ名前の export を呼ぶ。
  - そのため、送れるのは export した関数だけで、メインのスクリプトの関数も送れない（Worker がメインのスクリプトをもう一度実行してしまう）。
  - モジュールは Worker ごとに読み込むので、モジュールの状態は Worker ごとに別々になる。
- 1 つの Worker が多数のタスクを、`await` ごとに切り替えて動かす。タスクは、動いているタスクがいちばん少ない Worker に入る。`await` しないタスクが止めるのは、同じ Worker のタスクだけ。
- タスクの中の `go` はプールの持ち主に回すので、プールは 1 つだけ。

Apple M5 Pro で測った。

| | 結果 |
| --- | --- |
| `fib(27)` を 6 回 | 順番に 80 ms、`go` で 16 ms |
| 10 万個のタスクが同時に待つ | 1 個あたり約 3.2 KB（RSS 339 MB） |
| 小さいタスク 1 万個 | 1 個あたり約 8〜9 µs |

待っているタスクは、すでにある Worker の中で止まっている async 関数とその Promise なので、goroutine（2〜8 KB）と同じくらいの量で済む。

## チャネル（`channel.patch`）

動いているタスク同士で値を渡す手段が無かった。`qjs:channel` で、Go と同じチャネルを Promise で使えるようにした。

```ts
// work.ts
import type { Channel } from "qjs:tasks";
export async function produce(ch: Channel<number>, n: number) {
    for (let i = 0; i < n; i++) await ch.send(i);
    ch.close();
}

// main.ts
import { go, Channel } from "qjs:tasks";
import { produce } from "./work.ts";
const ch = new Channel<number>(16);
go(produce, ch, 1000);
for await (const v of ch) console.log(v);
```

- `send(value)` は、値が受け取られたとき、または待っている値が容量より少なければすぐに完了する。`recv()` は `{ value, done }` を返す。`for await` は、チャネルが閉じられて空になるまで受け取る。
- `trySend(value)` と `tryRecv()` は、待たずに済むときだけ同じことをし、Promise を作らない。`ch.tryRecv() ?? await ch.recv()` と書けば、必要なときだけ待つ。
- チャネルは、全スレッドが共有する wasm のメモリの中にある。値はメッセージと同じくコピーして出し入れするが、チャネル自体は参照で渡る。`go` の引数、`postMessage`、別のチャネルのどれで渡しても、どのスレッドも同じチャネルを見る。
  - QuickJS は SharedArrayBuffer を参照カウント付きの参照でコピーする。`channel.patch` で `JS_SetSharedObjectClass` を足して、もう 1 つのクラスのオブジェクトも同じようにコピーされるようにした。どのスレッドも持たなくなったら解放する。
- チャネルを待つスレッドは、`worker-wasi.patch` の条件変数（メッセージで起こされるのと同じもの）で寝る。送信・受信・クローズのたびに、そのチャネルを待っているスレッドを起こす。
- QuickJS の `js_std_await`（トップレベルの `await`）は、まだ実行待ちのジョブがあっても、ジョブを 1 つ実行するごとにイベントを待っていた。走り続けるタスクがあると、Promise が決まった後も永遠に待つことがあった。ジョブが残っていないときだけ待つように直した。

### チャネルを速くする

最初の版は往復に 2.5 µs かかり、`postMessage` の往復の 2.5 倍だった。arm64 のランナーでプロファイルを取ると（`scripts/profile-ci.py qjs-chan`）、サイクルの行き先は次のとおりだった。

| | 往復に占める割合 |
| --- | --- |
| オブジェクトを作る・消す・プロパティを足す | 約 39% |
| Promise の仕組み（resolve 用の関数、reaction、ファイナライザ） | 約 8% |
| ロックと条件変数 | 約 10% |
| JS の実行（`JS_CallInternal`） | 約 7% |

スレッドやロックではなかった。送信と受信のたびに、resolve 用の関数 2 個付きの Promise を作り、それを `await` するとさらに作る。受信のたびに、空のオブジェクトにプロパティを 2 つ足して `{ value, done }` を作っていた。次の 4 つを順に試した（Apple M5 Pro、greent のワーカー 2 本、`guests/quickjs/js/chan/bench.ts`）。

| | 1 本のスレッドで `send` + `recv` | スレッド間の往復 |
| --- | --- | --- |
| 最初の版 | 1.00 µs | 2.50 µs |
| A. resolve 用の関数を持たない Promise（`JS_NewPromise`、`JS_SettlePromise`） | 0.63 µs | 1.84 µs |
| B. `{ value, done }` を一度だけ作る shape から作る（`JS_NewIteratorResult`） | 0.55 µs | 1.58 µs |
| C. メッセージのメモリを 2〜3 回でなく 1 回で確保する | 0.54 µs | 1.57 µs |
| D. `trySend` / `tryRecv`（Promise を作らない） | 0.23 µs | - |

- A: QuickJS は Promise を resolve 用の関数（Promise ごとに 2 個作る関数オブジェクト）で決める。チャネルは自分の Promise を自分で決めるので、その関数を作らずに、関数がするのと同じこと（thenable をたどることも含む）を直接する。
- B は QuickJS 自身のイテレータでも使う。配列のイテレータの `next()` は 111 ns から 64 ns、ジェネレータの `next()` は 124 ns から 77 ns になった。`for-of` はこのオブジェクトを作らないので変わらない。QuickJS 付属のテストの結果は同じだった。
- C の差は測れなかったが、確保に失敗したときの経路が減った。
- タスクからメインスレッドへ値を流すと（容量 1,024）、1 個あたり 0.51 µs、両側で先に `trySend` / `tryRecv` を試すと 0.35 µs。
- 往復は今も `postMessage` の往復（1.0 µs）の 1.6 倍ある。往復には操作が 4 つあり、それぞれに Promise と `await` がある。`postMessage` はメッセージ 2 つとイベントのハンドラ 2 回で済む。

デッドロックを報告するようにした（`deadlock.patch`）。Go の「all goroutines are asleep」と同じ考え方だ。

- プロセス全体で 2 つを数える。JS を動かすスレッドの数と、そのうち期限なしで待っていて、プログラムの外から起こされる見込みも無い（タイマー、ファイル記述子、シグナルのハンドラが無い）スレッドの数。
- 別のスレッドを起こすスレッドが、起こした時点で 2 つ目の数から外す。起こされてまだ走っていないスレッドは数えない。
- Worker は、作るスレッドが作る前に数える。起動中のスレッドは走っているものとして数える。
- 2 つが等しくなったら、どのスレッドもほかを起こせない。`qjs: deadlock: ...` を出して、終了コード 2 で終わる。スレッドが終わるときにも確かめる。残りがそのスレッドを待っていることがあるからだ。
- メインスレッドが終わったら確かめるのをやめる（`Atomics.wait` は、下の `channels-2.patch` から数える）。
- 唯一の Worker が、誰も送らないメッセージを待っているプログラムは、今までは永遠に待っていた。これも報告するようになった。

### `select`（`select.patch`）

```ts
import { select, trySelect } from "qjs:tasks";
const r = await select([jobs, quit, [results, value]]);
// r.index: 成立した候補の番号。r.value と r.done は recv() と同じ
```

- 一覧のチャネルは受信、`[チャネル, 値]` は送信の候補になる。`select` は、どれかの候補が成立できるまで待ち、その 1 つだけを行う。複数成立できるときは、Go と同じくランダムに 1 つ選ぶ。
- `trySelect` は待たない。成立できる候補が無ければ `undefined` を返す（Go の `default`）。
- 待っている間、`select` は各チャネルの待ち一覧に載り、どれかのチャネルが変わるたびにスレッドが確かめ直す。チャネルのロックはアドレスの順に取るので、同じチャネルを使う 2 つの `select` が互いに止め合うことはない。
- 送信の候補は、バッファに空きがあるか、`recv()` が待っているか、同じチャネルの受信の候補を持つ別の `select` が待っていれば成立する（逆も同じ。Go と同じ）。待っている `select` は「待機中」か「成立済み」の状態を持つ。それを見つけたスレッドが、atomic な compare-and-swap で状態を変えて値を直接渡すので、成立させられるのは 1 つのスレッドだけになる。待ち始めた `select` と `recv()` は、同じチャネルを待つスレッドを起こすので、待っている同士が必ず出会う。
- 1 本のスレッドで `trySend` と 2 本のチャネルの `select` を 1 回ずつ行うと 0.60 µs（`send` と `recv` は 0.45 µs）。

### `await` を速くする（`promises.patch`）

同じコストは QuickJS 自身の Promise にもあった。QuickJS が作る Promise には resolve 用の関数が 2 個付き、`await` のたびに async 関数を再開する関数をさらに 2 個作っていた。その関数をほかから見られない場所では、作らないようにした。

- `Promise.resolve(v)` と、Promise でない値の `await v`: 新しい Promise を直接決める。
- async 関数自身の Promise は、return や throw のときに直接決める。
- species が `Promise` の Promise の `then`: reaction が派生した Promise を直接決める。
- async 関数を再開する関数 2 個は、最初の `await` で作り、関数が終わるまで使い回す。

`Promise` のサブクラスや、`Promise` でない `Symbol.species` は、今までどおり resolve 用の関数を通す。Apple M5 Pro、greent のワーカー 1 本:

| | 前 | 後 |
| --- | --- | --- |
| 決まった Promise を `await` | 122 ns | 76 ns |
| `await 1` | 434 ns | 112 ns |
| `await Promise.resolve(i)` | 476 ns | 141 ns |
| `await f(i)`（async 関数） | 485 ns | 185 ns |
| `p.then((v) => v)` | 640 ns | 362 ns |
| チャネル: 1 本のスレッドで `send` + `recv` | 0.54 µs | 0.45 µs |
| チャネル: スレッド間の往復 | 1.57 µs | 1.39 µs |

test262（82,220 件、ネイティブで実行）のエラーは、前後とも同じ 40 件だった。

### チャネルの追加分（`channels-2.patch`）

- 文字列: メッセージに、直列化した形でなく文字そのもの（QuickJS の持ち方のまま 8 ビットか 16 ビット）を入れる。`JS_GetStringData` / `JS_NewStringData` で読み書きする。1 本のスレッドで短い文字列を送受信すると 0.24 µs → 0.12 µs、100 文字で 0.29 µs → 0.12 µs。
- 起こす相手: 値が入ったら受け手だけ、値が取られたら順番が来た送信だけを起こす。8 つのタスクから 1 つの受け手へ（容量 4）は 1 個あたり 0.95〜1.34 µs → 0.66〜1.00 µs、1 つの送り手から 8 つのタスクへは 1.13〜1.36 µs → 0.79〜0.91 µs。
- 自分自身を送ったチャネルは、自分を生かし続けていた。チャネルが、自分のキューの値が持つ自分への参照を数える。残りがそれだけになったら、どのスレッドも届かないので、キューを解放する（そういうチャネル 50 万個で RSS 104 MB → 24 MB）。
- `length`（バッファで待っている値の数。容量まで。Go の `len` と同じ）と `capacity`。
- 期限なしの `Atomics.wait()` も、デッドロックの検出で「待っている」と数える。QuickJS が待ち始めたとき、`Atomics.notify()` が起こしたとき（起こす側のスレッドで）、再び走るときにフックを呼ぶ（`JS_SetAtomicsWaitHooks`）。

### 待っている受信が取る送信（`channel-handoff.patch`）

- バッファなしの `send()` は、`recv()` がもう待っていても値が取られるまで待っていた。そのことを知るためだけに、送り手のスレッドがもう一度起こされていた。今は、バッファに収まるか `recv()` が待っていれば、送信はすぐ完了する（`取られた数 + 容量 + 待っている受信 >= その送信の番号`）。Go が値を渡して送り手が先へ進むのと同じだ。
- すぐ完了した送信は、新しい Promise を作らず、どれも同じ決まった `undefined` の Promise を返す（中身は変わらない）。

| （Apple M5 Pro、ワーカー 4 本） | 前 | 後 |
| --- | --- | --- |
| スレッド間の往復 | 1.13〜1.15 µs | 1.08〜1.11 µs |
| 1 本のスレッドで `send` + `recv` | 0.32〜0.33 µs | 0.28〜0.29 µs |
| 1 つの送り手から 8 つのタスクへ（容量 4） | 1.08〜1.10 µs | 0.96〜0.99 µs |
| 8 つのタスクから 1 つの受け手へ | 1.01〜1.12 µs | 1.06〜1.08 µs |

往復はあまり変わらなかった。各スレッドが 1 回ずつしか起こされなくなると、残るのは 4 つの操作そのもの（それぞれ Promise、`await`、`{ value, done }`）で、1 本のスレッドの数字から 1 回あたり約 0.14 µs だ。

### コピーの要らない値（`fast-paths.patch`）

ここまでの変更の後にプロファイルを取り直すと（arm64）、往復は 14,300 サイクルから約 9,100 サイクルになっていた。残りのうち 6〜10% は値の直列化で（`JS_WriteObject` がバッファを広げる処理）、数値 1 つでも通っていた。

- 数値、真偽値、`null`、`undefined` は、送る側のランタイムのメモリを持たない。そこでメッセージにそのまま入れ、受け取る側は `JS_ReadObject` を通さずに使う。`postMessage`、チャネル、`go` の引数と結果のどれにも効く。
- Promise の `await` は、毎回その `constructor` を探していた。自分のプロパティを持たず、プロトタイプが `Promise.prototype` で、その `constructor` が `Promise` のままの Promise なら、探すのを省く。
- 自分のチャネル操作で自分のスレッドを起こさないようにする変更も試したが、差が測れなかったので入れていない。

| | 前 | 後 |
| --- | --- | --- |
| チャネル: 1 本のスレッドで `send` + `recv` | 0.46 µs | 0.31 µs |
| チャネル: スレッド間の往復 | 1.36 µs | 1.08 µs |
| チャネル: タスクからメインスレッドへ値を流す（容量 1,024） | 0.52 µs | 0.40 µs |
| Worker の `postMessage` の往復 | 1.0 µs | 0.7 µs |
| 決まった Promise を `await` | 76 ns | 72 ns |

### ロックなしでスレッドを起こす（`futex-wakeup.patch`、2026-12-13）

往復の時間は、greent のワーカー 1 本でも 4 本でも同じだった（0.93〜0.97 µs と 0.97〜1.0 µs）。コアの間のやり取りではなく、1 コアの上の処理の量で決まっている。ワーカー 1 本のプロファイルでは、wasi-libc のロックと条件変数が、動いている時間の 16% を占めていた。スレッドを起こしうるメッセージ、送信、受信のたびに、そのスレッドのロックを取り、印を立て、条件変数で起こしていた。待っている側もロックを取り直していた。

今は、各スレッドが 32 ビットの数 1 つを `memory.atomic.wait32` で待つ。数は「何もない」「起こされ待ち」「寝ている」のどれかである。起こす側は「起こされ待ち」と交換し、前の値が「寝ている」だったときだけ `memory.atomic.notify` を呼ぶ。待とうとするスレッドは、「起こされ待ち」があれば寝ずに取る。なければ「何もない」を「寝ている」に compare-and-swap で変えてから待つ。この 2 つの命令は、greent がもう自分の待ちと起こしに置き換えている。

デッドロックの検出の数もロックの外に出した。スレッドの「待っている」の印は atomic な交換で取るので、起こす側とスレッド自身のどちらが取ってもよい。全スレッドが待っているかの確認は、数を「寝ている」に変えたあとでだけ行う。そこから先の起こしは、必ず先にそのスレッドを数から外す。そのため、もう来ていた起こしを見落としてデッドロックと報告することはない。

Apple M5 Pro、ワーカー 4 本。前と後は同じソースからビルドし、交互に 3 回ずつ測った。

| | 前 | 後 |
| --- | --- | --- |
| スレッドの間の往復 | 1.01〜1.07 µs | 0.94〜1.00 µs |
| 8 タスクから 1 つへ（容量 4） | 0.52〜0.55 µs | 0.49 µs |
| 1 つから 8 タスクへ（容量 4） | 0.50〜0.52 µs | 0.47〜0.49 µs |
| 1 スレッドで `send` + `recv` | 0.26〜0.27 µs | 0.26〜0.27 µs |
| タスクからメインスレッドへ流す | 0.41〜0.42 µs | 0.41〜0.42 µs |

最後の 2 つは他のスレッドを起こさないので変わらない。デッドロックのテストは 100 回ずつ回した。デッドロックのある 3 本は毎回報告し、無い 3 本は一度も報告しなかった。

## スレッド 1 本あたりの速さ

arm64 のランナーで Octane の raytrace をプロファイルすると、LLVM の `JS_CallInternal` で、バイトコードの命令 1 つごとにロードが 2 つあった。quickjs-ng は `NDEBUG` が無いと `ENABLE_DUMPS` を定義し、インタプリタは命令ごとに `JS_DUMP_BYTECODE_STEP` の設定を確かめる。ネイティブのビルドにも同じ確認があった。`build.sh`（と CI のベンチマーク。ネイティブも）で `ENABLE_DUMPS` を外した。assert は残している。

Apple M5 Pro、greent（LLVM）、ワーカー 1 本:

| | 前 | 後 |
| --- | --- | --- |
| Octane typescript ×4 の命令数 | 96.34 G | 87.22 G（−9.5%） |
| Octane typescript ×4 の時間 | 4.34〜4.36 s | 4.08〜4.10 s（−6%） |
| raytrace ×40 の命令数 | 25.78 G | 24.40 G（−5.4%） |

代わりに、このビルドでは qjs の `-D`（バイトコード・GC・リークの出力）が効かない。

arm64 のランナーでのネイティブとの差（どちらも `ENABLE_DUMPS` なし）:

| | ネイティブ（switch） | greent LLVM | 比 |
| --- | --- | --- | --- |
| typescript のサイクル / 命令数 | 20.9 G / 77.9 G | 24.8 G / 86.6 G | 1.18 / 1.11 |
| raytrace のサイクル / 命令数 | 9.10 G / 31.4 G | 11.9 G / 37.1 G | 1.31 / 1.18 |

残りの差は `JS_CallInternal` の中にあり、原因は docs/13 と同じだ。命令を取り出すたびに `pc` をメモリに書いて読み直すことと、アドレスに wasm のメモリの先頭を足すこと。どちらも、1 か所直せば済む箇所は見つからなかった。

Apple M5 Pro（greent のワーカー 1 本、LLVM。ネイティブは同じソースからビルド、3 回ずつ）:

| | ネイティブ（goto） | ネイティブ（switch） | greent LLVM |
| --- | --- | --- | --- |
| Octane typescript ×4 | 3.64〜3.93 s | 3.78〜4.07 s | 4.08〜4.20 s（switch より +8%） |
| raytrace ×40 | 0.74〜0.76 s | 0.77〜0.78 s | 1.02〜1.04 s（+34%） |

差を縮めようと試したが、効かなかったもの:

- NaN boxing をやめる（`-DJS_NAN_BOXING=0`）と、浮動小数点の多い raytrace でも 1.02〜1.03 s が 1.27〜1.29 s になった。typescript も遅くなっていた（docs/13）。
- QuickJS を `-O2` でなく `-O3` でビルドする: raytrace は同じ、typescript は 1% 遅い。
- Math の関数はネイティブより 14〜30% 遅い（呼び出し込みで sin が 29 ns 対 26 ns、pow が 51 ns 対 39 ns）。wasm には、ネイティブの libm が使う積和演算（FMA）が無い。greent のホスト関数で計算させると、呼び出しのほうが高くつく。


## 残り

- Worker 1 個あたり約 118 KB の大半は、JS のランタイム 1 つ分だ。内訳は、ランタイムと atom で 20 KB、基本の組み込みで 20 KB、Promise、qjs:std/os、スタックなど。Worker ごとにランタイムを持つ限り、Worker は goroutine には届かない。軽い単位はタスクが受け持つ。
