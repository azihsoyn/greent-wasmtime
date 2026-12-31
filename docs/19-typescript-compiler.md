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
- 副作用のある関数でも、`for` のカウンタは、条件が int32 の値と比べているなら i32 のまま回す（`counters.rs`）。足した結果が int32 を超えたら、条件は必ず偽なので、そこでループを抜ける。引数も、ほかの数を渡す呼び出しが見つかるまでは i32 にする（値として渡される関数の引数は f64）。`a[y * w + x]` の添字は i64 で正確に計算する
- 型付き配列（`Uint8Array` など 9 種類。`BigInt64Array` 系はまだ）は、`typed_array.ts` の雛形から、使う型の分だけ作るクラス。要素は i8・i16・i32・f64 の WasmGC の配列に置き、`a[i]` はその場で読み書きする（`typed.rs`）。`ArrayBuffer` は、最初に付いたビューの要素の大きさで中身を持つ。違う大きさのビューから読み書きするときだけ関数を呼ぶ。範囲外への書き込みは JavaScript と同じく無視し、範囲外の読み出しは配列と同じくトラップする。`DataView`・`TextEncoder`・`TextDecoder`（UTF-8）も `library.ts` にある。Node の `Buffer` と `atob`・`btoa` は `buffer.ts` にあり、これらを使うプログラムにだけ、名前が出てくるメソッドだけを入れる。`fs.readFileSync(path)` は `Buffer` を返す
- オーバーロード（`overloads.rs`）は、本体のない宣言を上から順に見て、引数に合う最初のものの戻り値の型を呼び出しの型にする。本体は 1 回だけコンパイルし、戻り値（多くは union）は呼び出し側で変換する。関数やブロックの中のオーバーロードは、関数と一緒にトップレベルへ移す。外の変数を使う関数なら、本体のある宣言だけで呼ぶ
- `node:fs`（と `fs/promises`）・`node:path`・`node:process`・`node:events`・`node:assert`（と `assert/strict`）・`node:util`・`node:url`・`node:os`・`node:tty`・`node:crypto`（乱数、MD5・SHA-1・SHA-256、HMAC、`timingSafeEqual`）・`node:perf_hooks`・`node:timers/promises`・`node:readline`（と `readline/promises`）・`node:stream`（と `stream/promises`）・`node:zlib`・`node:string_decoder`・`node:async_hooks`（`AsyncLocalStorage` だけ）・`node:querystring` は、コンパイラに内蔵した TypeScript のモジュール（`src/node/`）で、import したプログラムにだけ一緒に入る。`process` は import なしでも使える。`process.stdin` と `fs.createReadStream` は使うプログラムにだけ入る（`modules.rs` の `streams`）。`process.on` で起きるのは `exit` と `beforeExit` だけで、ほかの名前は登録できるが何も起きない。例外で終わるときの `exit` も起きない。読むときはその場で待つので、同じスレッドのほかの処理は止まる。`readline` の `question` は、まとめて届いた次の行を捨てずに次の答えにする（Node は捨てる）。WASI は組み込み関数で直接呼ぶ（`system.rs`）。`node:child_process` は import できるが、関数を呼ぶと例外になる。JavaScript では、モジュールにない関数を呼んだときも同じ。見えるのは `greent --dir` で渡したディレクトリだけ。`fs/promises` は、読み書きをその場で済ませ、結果だけを後で渡す。`process.exit` や `never` を返す関数を呼ぶと、その後ろのコードは終わる扱いになる（`desugar.rs`）。`x ?? fail()` や `c ? fail() : x` の型は、もう片方の型になる
- `node:stream`（`node/stream.ts`）は、Node のストリームの状態と、イベントの起きる順番を写したもの。`Duplex` は `Readable` でも `Writable` でもあるので、`Writable` を `Readable` の子クラスにしてある。そのため `new Writable() instanceof Readable` は `true` になる（Node では `false`）。`fs.createReadStream`・`fs.createWriteStream`・`process.stdin` もこのストリームになる。`process.stdin` を読むだけで、`.pipe` や `node:stream` を使わないプログラムには、小さい版（`stdin_stream.ts`）が入る（`STREAMS`）。`pipeline` の `signal`、`Readable.toWeb`、`writev`、`construct` はまだない
- `node:zlib`（`node/zlib.ts`）は TypeScript で書いた deflate・zlib・gzip で、Node と互いに読める。圧縮した結果のバイト列と長さは Node と同じとは限らない。Brotli と zstd はない。ストリーム版（`createGzip` など）は入力を最後まで溜めてから処理し、使うプログラムにだけ入る（`zlib_streams.ts`）
- `AsyncLocalStorage` を使うプログラムでは、後で動く仕事（タイマー・promise・`nextTick`）が、頼まれたときの値を覚えて動く（`library.ts` の `//%K ` の行）。`go` で始めたスレッドには引き継がない
- `class L<T> extends Array<T>` は、配列を 1 つ持つクラス `__ListOf<T>`（`list_of.ts`）を継ぐ。クラスにないメンバーはその配列のもので、`T[]` が要る所にはその配列を渡す。`map`・`filter`・`slice` などの結果は `L` ではなく普通の配列になる（`console.log` の表示と `instanceof` が Node と違う）。穴のある配列から始めること（`super(3)`）はできず、TypeError になる
- `[...string[], number]` のように配列を含むタプル型は、要素の型を合わせた配列（`(string | number)[]`）になる
- `os.availableParallelism()` は greent が同時に動かすスレッドの数を返す。これを使うプログラムは greent でしか動かない
- `Date` は、時刻を 1 つのフィールドに持つライブラリのクラス。WASI にはタイムゾーンがないので、現地時刻は UTC とする。`<`・`-`・`+d` は、そのフィールドを読む（`date_time`）。`toLocaleString` の仲間が書くのは、アメリカ英語の形だけ。`Date.now()` しか使わないプログラムには、クラスは入らない
- JavaScript のクラスのうち、`Object.assign(this, o)` や `this[k] = v` のように、実行するまで分からない名前で書き込むものは、辞書のフィールドを 1 つ持つ（`grown.rs`）。ふつうのフィールドになるのは、コンストラクタがその書き込みより前に代入する名前だけ。関数に渡した先で `o[k] = v` とされるクラスも、推論が見つけて同じ扱いにする。そのインスタンスは `any` として扱い、名前での読み書き・列挙・表示・JSON は辞書も見る。ほかのクラスとプログラムは変わらない
- `tsc` やバンドラーが書き出した JavaScript は、最初に元の形へ戻す（`compiled.rs`）。`__awaiter(this, void 0, void 0, function* () { ... })` は `async` 関数に、`__extends(B, _super)` は `extends` に、モジュールの種類を選ぶ関数で包まれたファイルは CommonJS のモジュールになる。補助関数は名前で見分ける。Babel の `_interopRequireDefault` と `_interopRequireWildcard` は使える。`__generator`、`tslib`、Babel のほかの補助関数にはまだ対応していない。
- `URL` と `URLSearchParams` は、URL Standard のとおりに書いたクラス（`url.ts`）で、名前を使うプログラムにだけ入る。ASCII 以外のホスト名は、変換の表が要るので `TypeError` にする
- 自分自身を含む型の別名（`type E = { k: "neg"; e: E } | …`）は、中のオブジェクト型を interface にする（`cycles.rs`）。`type Json = string | Json[]` や `type V = number | ((x: V) => V)` のように、オブジェクト型を挟まずに自分を含むところは `unknown` になる。`unknown` を受ける関数型に、別の型を受ける関数を渡した時は、アダプターが値を変換する（`given`）。`{ k: x, … }` が union のどの型かが `x` の値で決まるときは、実行時に選ぶ（`chosen_literal`）。`{ ...o, a: 1 }` は `o` の型と同じになる（`spread_member`）。自分自身を含む `{ pos } & (A | B)` は、先に交差を中へ配って、オブジェクト型の union にする（`cycles.rs` の `Joined`）
- 型ガード（`x is T`、`asserts x`、`asserts x is T`）は、条件と文の後で型を絞る（`guards.rs`）。`xs.filter((x) => x !== null)` は、TypeScript と同じ条件で、残る要素の型の配列になる。`unknown` を絞った先がオブジェクト型や配列なら、読むたびに `as` と同じ変換を通る（`takes.rs`）
- 型ガードは、宣言した所から探す（`guards.rs` の `Guards`）。関数の中、引数、クラス・interface・オブジェクトのメソッド、`this is T`、`type Guard<T> = (x: unknown) => x is T` のような名前つきの型でもよい。`X extends Guard<infer T>` のように条件型が `infer` で尋ねるプログラムでは、関数の型も何を見分けるかを覚える（`Sig::tells`）
- `#x` は、名前が `#` で始まるフィールドかメソッドになる（`private.rs`）。親クラスにも `#x` があるときのために、子クラスの側には位置の番号が付く。表示・JSON・`Object.keys` には出ない。static な getter と setter は関数になり、`C.x += v` は両方を呼ぶ（`desugar.rs`）。`WeakMap` と `WeakSet` は、WebAssembly に弱い参照がないので、キーを持ち続ける。`structuredClone` は、struct と配列をそのまま写してから中の参照を写し直し、写したものを番号で覚える（`views.rs`）。クラスのインスタンスは同じクラスのまま写る（Node ではただのオブジェクトになる）
- `JSON.parse(s) as T` と `const x: T = JSON.parse(s)` は、`T` が配列かオブジェクトの型なら、型ごとに作った関数で文字列から直接 `T` を作る（`reads.rs`）。フィールドは型の順に探す。型にない名前は、そのオブジェクトが `any` として見られることがあれば隠れた表（`__more`）に入れ、なければ読み飛ばす。文字列が型と合わないときは例外で抜け、汎用の値を作ってから変換する方法（`takes.rs`）で最初からやり直す。だからエラーは今までと同じものが出る。
- 型としての `typeof x` は、そのファイルの定数や関数の宣言から分かる型に置き換わる（`queries.rs`）。`as const` の中は、リテラルの型になる。`(typeof NAMES)[number]` や `(typeof Level)[keyof typeof Level]` も、同じところで union に書き換える。import した定数の `typeof` は、まだできない。`Parameters<typeof f>` と `ConstructorParameters<typeof C>` は宣言から読む。戻り値の型を書いていない関数の `ReturnType<typeof f>` は、前のコンパイルで見つけた型になる。`async` 関数の型は、すべての `return` を読み終えるまで広がるので、毎回のコンパイルで見つけ直す
- enum のメンバーは定数になり、`Object.values(E)` や `for (const k in E)` のように enum そのものを値として使うと、メンバーを持つオブジェクトを 1 つ作る（`desugar.rs`）。値の数から名前への項目も入る
- `(...a: A) => R` の `A` は、関数の引数を並べたタプルに推論する。`f(k: K, ...a: E[K])` のように、文字列の引数が残りの引数の型を決めるときは、`K` がその文字列そのものを表すインスタンスを作る（`Ty::Lit`）
- TypeScript の配列は、`push` で伸びるか `[]` から始まる型なら、終わりのすぐ次への代入で要素が増える。それより先への代入は、間を埋めてから入れる。間の要素は、代入するまで `xs[i] === undefined`・`xs[i] ?? d` では `undefined` になる。ただし穴ではなく要素なので、`forEach` や `map` は飛ばさず、`console.log` は数なら `NaN`、オブジェクトなら `null` と出す。`T | null` の配列では、間の要素は `null` になる。真偽値の配列だけは、`false` と見分けられないので、すぐ次より先への代入でトラップする
- TypeScript の、`break` も `continue` も無いループは、本体で代入する変数でも、毎回の終わりに絞り込んだ型になっているなら、その型を保つ（`keep_narrow`）。まずそうだと決めてコンパイルし、違っていたら `Spec` に記録してもう一度コンパイルする
- 無いかもしれない要素を読むと、範囲の外ではトラップする。ただし、無いかもしれないとプログラムから分かる所（`xs[i] ?? d`、`a?.[i]`、`xs[i] === "x"` などのリテラルとの比較）では `undefined` になる。-1 のような、添字にならない数でも同じ。`console.log(xs[i])` と `` `${xs[i]}` `` も `undefined` になる。文字列の終わりより後の `s[i]` は、同じ所では `undefined`、ほかの所では `""` になり、トラップはしない。`peek() { return s[i]; }` のように返した先で `undefined` と比べるプログラムでは、この `""` を専用の文字列（`$no_char`）にして、`=== undefined` と `??` で見分ける。`console.log(peek())` と `typeof peek()` は見分けない
- 値の型は1つなので、関数の中で宣言したジェネリック関数は、まわりの関数のものを使っていなければトップレベルへ移す（`nested.rs`）。使っていればエラーにする
- `o` がレコードでないときの `o[k] = v` と `o[k] += v` は、フィールドごとにコンパイルし、実行時に `k` の名前で選ぶ（`store_by_key`）。代入すると型エラーになるフィールドではトラップする。`k` がその名前でないことは TypeScript が確かめているため
- 自分のフィールドを持つ関数の型（`{ (x: number): number; label: string }` や `F & { cache: C }`）は、関数そのものを隠しフィールド `%call` に持つオブジェクトにする。普通の関数の型が要る所では、そのフィールドの値を渡す。`f as Named` と `Object.assign(f, { ... })` は、このオブジェクトを新しく作る。そのため、元の `f` にはフィールドが付かず、結果と `f` を `===` で比べると違うものになる。関数の宣言や `const` の関数への `f.n = 0` は、関数を値として使っていても `n` をほかで使っていなければ、変数 `f%n` にする（`function_props.rs`）
- 型の付いたオブジェクトのフィールドは、型に書いた順ではなく、その型のオブジェクトを作るリテラルに書いた順に並べる（`written`、`Spec` の `orders`）。`console.log`・`Object.keys`・`JSON.stringify` に出る順が、Node と同じになる。順が違うリテラルが2つあるときは、先にコンパイルしたほうの順になり、もう一方は Node と違う順になる。スプレッドの元に無いことがあるフィールドも、いつも同じ順に並ぶ
- 型の付いたコードの `[Symbol.toPrimitive]`・`valueOf` は、型が分かっている所ではメソッドの直接の呼び出しになる（`Compiler::primitive`）。型の無い値では、ライブラリの `__primitive` がクラスの番号で分かれる関数（`$v_primitive`）を呼ぶ。`[Symbol.toStringTag]` も同じ（`$v_tag`）。どちらも、これらを定義したプログラムにだけ入る。`Object.prototype.toString.call(x)`・`Object.prototype.hasOwnProperty.call(o, k)`・`Array.prototype.slice.call(x)` などは、ふつうの呼び出しに書き換える（`known.rs`）
- 型の無い引数 `{ times = 3, when = (x: unknown) => true } = {}` は、既定値の式から型を作る（`defaults.rs`）。ほかに型を決めるものが無い関数（宣言、クラスのメソッド、型の無い `const` の関数）だけ
- 型を書かずに作ったリテラル（`const ps = [{ x: 1, y: 2 }]`）を `Point[]` の引数に渡すと、配列の要素の型が合わない。そのときだけ、次のコンパイルでリテラルの型と `Point` を同じ型にする（`merged.rs`）
- 正規表現は照合の途中の状態を持つので、スレッドのあるプログラムでは、スレッドごとに自分の写しで照合する（`library.ts` の `__ownPattern`）。`lastIndex` は `RegExp` のものなので、`g` や `y` の付いた正規表現を複数のスレッドで `exec` すると、位置は混ざる
- TypeScript が同じと見る型が、ここでは別の型になることがある（`Box<any>` と `Box<number>`、再帰する型 `Json` の内と外の `Json[]`）。まず別の型のままコンパイルし、エラーになったプログラムだけ、`Box<any>` を `any`、`Json[]` を `unknown[]` として、もう一度コンパイルする（`or_any`、`cycles.rs`）。再帰する型があれば、3 回目は `Json` から作った配列（`Json[]`）も `unknown[]` にする。それでもだめなら、最初のエラーを出す
- 定数のシンボルのキーは説明を含む（`symbols.rs`）。`console.log` はそこから `Symbol(tag)` を表示する。そのための行は、シンボルを使うプログラムにだけ入る
- `K` が型引数の `Pick<T, K>` と `Omit<T, K>` は、どのフィールドも無いことがある型になる。`pick(o, "a", "b")` のように呼ぶ側がキーを文字列で書いていれば、結果をそのフィールドだけの新しいオブジェクトに写し、フィールドの型も決まる（`picked`）。`delete r[k]` する `const r = { ...o }` は `Partial` になる（`deletes.rs`）。ジェネリック関数の具体化の番号は、コンパイルをやり直しても変わらない（`Numbers`）。前のコンパイルで分かったことは、その名前で覚えているため
- `using x = e` は `try`／`finally` に展開する（`usings.rs`。ファイルの一番外側では未対応）。関数の中のジェネリック関数が外の変数を使うときは、その変数を引数にして外に出す（`closed.rs`。変数が代入されず、関数が呼ばれるだけのとき）。`static make<T>(this: new () => T)` は、クラスを引数に取る関数になる（`static_this.rs`）。`(...a) => { log(a); return f(...a); }` の `a` は、期待される関数の引数のタプルになる（`in_tuple`）
- 型を書いていないオブジェクトリテラルで、`return this` だけを返すメソッドの戻り値は、そのオブジェクト自身の型になる（`c.inc().inc()`）。`const n = { v, next: null }` の `next` の型は、`n` が入る先の型から決める（`null_fits`。同じ形のリテラルは 1 つの型にしかならない）
- `xs.sort(by((x) => x.v))` のように関数を返すジェネリック関数の型引数は、渡す先の引数の型からも決める。どの引数にも出てこない型引数は、制約の型か `unknown` にする。オーバーロードは型引数を持てる。引数は、選んだオーバーロードの型でコンパイルする（`overloads.rs`）
- `const m = ok && re.exec(s)` の `m` は、真なら `ok` ではない（`never_true`）。`xs.flat(n)` の `n` は、数か `Infinity` のリテラルに限る
- `{ ...o }` は、`o` の型にない欄も、値がその欄を持つ別の型なら写す。写すのは、できるオブジェクトの型にある欄だけ（`spread_more`）。どの型にもないプロパティは、隠れた表から表へ写す（次の項）
- タプルの省ける要素（`b?: number`）は、型の要素に印を付けて `number | undefined` と区別する（`LEFT_OUT`）。末尾の、値が `undefined` の省ける要素は、長さにも表示にも数えない。明示して入れた `undefined` も数えないところは Node と違う。`Array.isArray` はタプルでも真
- `{ ...o, x: 1 }` と `const { a, ...rest } = o` は、`o` の型に無い欄も写す（`wide_spread`、`object_rest`）。`o` の値になりうる型（`implementers`）のうち欄が多いものごとに、`ref.test` で分けてリテラルを1つずつ作る。展開が2つ以上あると組み合わせの数だけ作り、512 個を超えたら、欄を落とさずエラーにする（`MOST_COPIES`）
- `function f(this: T, …)` が `f.call`・`f.apply`・`f.bind` でだけ使われるなら、`this` を最初の引数にする（`applied.rs`）。`this` の無い関数と、`o.m.bind(o)` の形のメソッドにも使える。コンストラクターの `this.m = this.m.bind(this)` は、メソッドを別の名前にして、それを呼ぶ関数をフィールドに置く
- ほかの使い方をする `function f(this: T, …)` と、`(this: T, x: X) => R` という型の関数も、`this` を最初の引数に持つ（`Sig::this`）。`o.f(x)` は `o` を、`f.call(o, x)` は `o` を渡す。その型の場所に書いた関数の中の `this` は `T` になる（`taking_this`）。`this` を持たない関数をその型として使うと、`this` を捨てて呼ぶ（`adapter_funcs`）。`any` を通して呼ぶと、`this` は `null` になる
- 型のある `new Proxy(target, handler)` は、`target` の型のメンバーごとに、handler の `get`・`set` を呼ぶ getter・setter を持つオブジェクトになる（`typed_proxies.rs`）。関数の Proxy は `apply` を呼ぶ関数、`Record<string, V>` の Proxy は `__ProxiedRecord` になり、`has`・`deleteProperty`・`ownKeys` も呼ぶ。`get` が呼ばれるのは、型にあるメンバーを Proxy から読んだときだけ。オブジェクトリテラルのメソッドの中の `this` は元のオブジェクトのままなので、そこからの読み書きでは呼ばれない。配列とクラスのインスタンスの Proxy はコンパイルエラー、ほかのトラップは実行時に `TypeError` になる
- `number[]` を、読むだけの引数 `xs: unknown[]` に渡すと、写しを渡す（`read_only.rs`）。逆の `unknown[]` から `(number | V)[]` も同じ。メソッドでは、上書きしたものも全部読むだけの時に限る。配列を変えたり、どこかに残したりする時は、今までどおりエラー
- 型を書いていないフィールドの関数（`get = (id) => this.repo.find(id)`）は、`async` の関数が何を返すかが分かった次のコンパイルで、型をもう一度決める（`relearn`）
- ジェネリック関数に渡すオブジェクトリテラルは、プロパティごとに型引数を決める（`infer_object`。`visit(s, { circle: (c) => c.r })`）。`Object.fromEntries(e) as T` は、型の欄を持つオブジェクトを新しく作る（`entries_as`）。型にない欄は落ちる
- `a?.f(() => a.b)` の引数の中では、`a` は `undefined` でない。クラスの欄の型 `C<T>["f"]` は、その欄の型の別名にする（`cycles.rs`）。`typeof x` は、関数やブロックの中の定数と引数にも使える（`queries.rs`）
- `static make(n: number) { return new this(n); }` は、`this` の型を書かなくても、呼んだクラスのインスタンスを作る（引数の型はコンストラクタのもの）。`Array(n)` は `new Array(n)`、`Array.from({ length: n })` は `new Array(n).fill(undefined)` として扱う。関数の型の `this` 引数は、型が `void`・`unknown`・`any` なら無視する
- static ブロックの中の `this` はクラスになる。ほかのクラスに継承されていないクラスの static メソッドでも同じ（`static_this.rs`）。ほかのクラスを継ぐクラスは、`this` を使う static メソッドを自分用に複製して持つ。ただし、`this.x` に代入するもの（そのクラスが自分の `x` を持つなら写しを作る）、private な名前を使うもの、どこかの static メソッドが `super` を使うプログラムは除く。親の static フィールドは子クラスから読める。子クラスを通して書き換えるとエラーになる。`return this` で終わる static メソッドの `R.add(a).add(b)` は、`(R.add(a), R.add(b))` に直す。型を書いていないフィールドは、コンストラクタで代入する引数の型になる（`untyped_params.rs`）
- `[new Square(), new Circle()]` は union の配列になる。`Shape[]` が要る所に渡すと、次のコンパイルで `Shape[]` にする（`Spec::above`）。子クラスの配列は、読むだけの引数（`read_only.rs`）と `concat` には、コピーして渡す。
- `const g = globalThis as { db?: Db }` は取り除き、`g.db` をライブラリのレコードを読む `(__globals["db"] as { db?: Db }["db"])` に書き換える（`global_this.rs`）。レコードはスレッドごとに別。`g` は `g.name` の形でしか使えない。`f(xs: [...T])` に配列リテラルを渡すと、`T` はタプルになる。`[...{ [K in keyof T]: P<T[K]> }]` でも同じ。
- `Map` と `Uint8Array` のあまり使われないメソッドは、`Set` と同じくライブラリの関数にした（`__map_getOrInsert`、`__u8_toHex`）。`performance.now()` はその場で命令になり、それ以外の `performance` はスレッドごとの `__performance` になる。最上位の `using` より後の文はブロックに入るので、後ろに export があるとエラーになる。
- `localeCompare` は、文字、アクセント、字形の順に比べる（`__Collated`）。ラテン文字、ギリシャ文字、キリル文字、かなは、ロケールが `en` の Node と同じ順になる。ほかの文字は文字コードの順。`assert.throws(f, C)` は `assert.throws(f, new __Thrown("C", (e) => e instanceof C))` に書き換える（`node_forms.rs`）。
- `[{ v: 1 }, { v: 2, tag: "a" }]` は `{ v: number; tag?: string }` の配列になる。こういうリテラルを返す関数の戻り値も同じ（`with_optional`）。型のない変数のオブジェクトリテラルを名前付きの型の所に渡し、型が合わないときは、その型で作り直す（`Spec::record_vars`）。`m(...a: A[])` を上書きする `m(a: A)` は、同じくリストを受ける形にする（`rest_overrides.rs`）。
- `[{ a: 1 }, { b: 2 }, { a: 3, b: 4 }]` のように形が 3 つ以上あるときは、フィールドが重なるものを、省略できるフィールドを持つ 1 つの型にまとめる（`with_literal`）。フィールドの中のオブジェクトも同じ（`values_joined`）。`t: "a" as const` のようなフィールドで見分けられるリテラルは、ユニオンのままにする。
- `unknown` を複数の型のどれかに変えるとき（`take_union`）は、必要なフィールドが多い型から先に試す。配列は、要素が全部合う型を選ぶ（`item_test`）。ユニオンの一部の型だけが持つフィールドは、それを持つ型から先に読む（`union_field`）。`{ a, b }` は `{ a }` の判定にも通ることがあるため。
- `s[i]` と 1 文字の文字列の比較は、文字列を作らずに文字コードで比べる。`s.charAt(i) === "a"`、`switch (s[i])`、クロージャの外でこういう比較にしか使わない変数 `const c = s[i]` も同じ（`units.rs`）。範囲外の `undefined` は -1 で表す。`s.codePointAt(i)` は、サロゲートペアの片方でなければその場で読む。`undefined` かもしれない数の `x!` は、オブジェクトを作らない。
- 文字列の部分をつなぐ、初めてハッシュを計算する、といったまれな処理は、専用のテーブル（`$rare`、`$rare_hash`）を通して呼ぶ。Cranelift はこれをインライン化しない。`Set` から文字列を探す時間は、この処理が中に入らないだけで半分になる。等しいと分かった 2 つの文字列は、以後は文字の配列を共有する。同じ単語をもう一度探すときは、すぐに比べ終わる。`(h * 31 + s.charCodeAt(i)) | 0` の和は、f64 で丸めが起きない範囲なら i32 で計算する（`sum_bits`）。範囲外の文字コードで和が NaN になるときは 0 になる。
- メソッドの中の `new (this.constructor as any)(a)` は、そのクラスと下のクラスのそれぞれに足したメソッド `__again<n>` を呼び、自分と同じクラスのものを作る（`again.rs`）。`typeof (Uint8Array as any).fromHex` などの問い合わせには、Node と同じ答えを返す（`natives.rs`）。メソッドは、引数の型がより狭いもので上書きできる（`copy(to?: Shape)` に対する `copy(to?: Circle)`）。配列を返すメソッドをタプルを返すメソッドで上書きしたときは、配列を返す。`new Map(entries)` と `new Set(values)` は、要素の型がより狭い配列の写しを受け取る。JavaScript では、Peggy が生成するエラーのクラスと継承の関数をクラスに書き直す（`peg.rs`）。
- `Object.getPrototypeOf(x)`・`C.prototype`・`Object.prototype` のプロトタイプは比べられる（`kinds.rs`）。クラスの名前で区別するので、同じ名前の 2 つのクラスのものは同じになる。メソッドの中の `Object.create(Object.getPrototypeOf(this))` は、自分と同じクラスのものを、コンストラクターを呼ばずに作る（`again.rs`）。ジェネリックな関数と型付き配列のクラスは、関数の型が要る場所で値になる。`any` としてプロパティを足した関数は、呼び出しの型とそのプロパティを持つ型として渡せる（`function_props.rs`）。ほかのファイルの定数も、`{ [KING]: boolean }` のように型とクラスのキーに書ける（`symbols.rs`）。`undefined` を渡した引数は、関数の整数版でも既定値になる。
- 文字列や数値に名前を付けた定数（`const ADD = "add"`、`const Kind = { ... } as const`）と、TypeScript が JavaScript にコンパイルした enum のメンバーは、`case`・`===`・オブジェクトリテラル・`typeof ADD` でリテラルに置き換える（`named_literals.rs`、`js_enums.rs`）。型の絞り込みがリテラルを見るため。プログラムの中で 2 回以上宣言した名前は置き換えない。ループの中の絞り込みは、`break` と `continue` があっても効く（`narrow.rs`）。`Uint32Array` を取る `swap` の `swap as unknown as (u: Int32Array) => void` は、その型用に作った関数の写しになる（`retyped.rs`）。`Function.prototype.call.bind(C.prototype.m) as (c: T, x: number) => R` は、メソッドの本体を持つ関数になる（`uncurried.rs`）。より広い型を通して代入したフィールドは、そのオブジェクトの型が持つかもしれないフィールドになる（`Spec::more_fields`）。
- 値として使う `import * as ns` は、定数のオブジェクトになる（`modules.rs`）。`import("./a.ts").T` は型だけの import になる（`import_types.rs`）。`Iterable<T>` の引数は、配列かどうかを関数の中で聞かれるときだけ `Iterable<T> | T[]` として扱い、包む前の値を覚えておく（`asked.rs`）。要素が 1000 個以上で文字列や配列を含む配列リテラルは、JSON の文字列に畳んで実行時に読む（`long_lists.rs`）。1 要素ずつコードにすると、2 万個の文字列で起動に約 7 秒かかったため。
- `import("./a.ts")` は、名前が文字列で書いてあれば動く（`dynamic_imports.rs`）。ファイルはコンパイル時に入れておき、最初の `import(...)` が呼ばれたときに 1 回だけ実行する。ファイルがなければ、Node と同じく `ERR_MODULE_NOT_FOUND` で reject する。計算で作った名前はエラー。
- `import.meta` の `url`、`filename`、`dirname`、`main` は、コンパイルしたときのパスになる（`import_meta.rs`）。`process.argv[1]` も、プログラムが自分のパスを尋ねるときはそのパス。`import.meta.resolve` はまだない。
- 型が合わずに通らないプログラムは、型引数を減らしてコンパイルし直す（`compile_to_wat_with`）。最後の段（`generics::ERASED`）では、プログラムのジェネリッククラスは 1 つのクラスになり、型引数はすべて `unknown` になる。rxjs のように、`any` と `Observable<T>` を混ぜて書くコードはこの段で通る。値を `any` として扱うので遅い。表示するエラーは、いつも最初の段のもの。クラスがインスタンスごとに差し替えるメソッドは、別のフィールドに置く（`method_slots.rs`）。`return` を持つイテレーターは、ループを途中で抜けたときに `return` を呼ぶ（`flow.rs`）。
- 公開されているパッケージの古い書き方は、普通の書き方に直してから読む。`declare class C` と `function C(this: C)` と `C.prototype` への代入の組は、1 つのクラスになる（`declared_classes.rs`）。`typeof C.prototype`、`typeof C.field`、`Symbol.dispose` を探す型は `published.rs` が直す。型を書いていない `const m = new Map()` は、最初に使われる場所の型になる。`{ ...defaults, ...given }` のように展開される定数の中の、空の `[]` と `{}` も同じ（`filled.rs`）。最初の段で通っても、`any` から `Box<unknown>` を取り出すプログラムは最後の段でもコンパイルし、通ればそちらを使う。最初の段のものは `Box<number>` が来ると実行時に止まるため。
- 公開されているパッケージは、書いた人の頭の中では分かっている型を、書かずに済ませていることが多い。`interface Tree<T> extends Map<string, T | Tree<T>>` のようにメソッドの型だけを足した型は `Map` として扱う。`const createMap = () => new Map()` は、使う場所ごとに `new Map()` として読む。`reduce` で `{}` に集めるレコードは、`{}` に代入する形に直す（ここまで `published.rs`）。`C<T>["get"]` のように、戻り値の型を書いていないメソッドの型は、メソッドをコンパイルして調べる（`returns.rs`）。`x === true` が偽なら残る真偽値は `false` だけで、`if (x)` の中なら残らない。フィールドについて分かったことは、ループの中でも、代入されるまで保つ（`narrow.rs`）。
- いくつかの型のうちの 1 つであるオブジェクトは、スプレッドも `new Proxy` も、どの型かを実行時に調べて型ごとのコードに分ける。`x[k]` で実行時のキーを読むと、値の型は `unknown` になる。`options as Defaulted` は、`h?: string` のように欠けるかもしれないフィールドがあっても同じオブジェクトのまま扱い、欠けていたフィールドを読むと trap する。`Object.defineProperties` で後から足すプロパティは、足す関数と元のリテラルが並んで見えるときに、最初からリテラルにあるものとして書き直す。どんなオブジェクトでも受け取る関数（`x: object` や `x: T`）の中では、`TypeError` を投げる（`published.rs`）
- `xs[i] === ys[k]` は、どちらかが配列の終わりを過ぎていても trap しない。`undefined` どうしだけが等しい。数は「無い」という印の付いた f64 のまま、文字列は null のまま比べるので、箱は作らない。`const Maybe: MaybeConstructor = Impl as MaybeConstructor` のように、クラスにコンストラクターのインターフェースを付けた定数は、そのクラスの別名として書き直す。ブラウザーにしかない型（`Window`、`Element` など）は `any` になり、`window` や `document` を読むと `ReferenceError` を投げる（`published.rs`、`browser.rs`）
- `k in x` は、プロトタイプから来る名前（`toString`、クラスのメソッド、配列の `map` など）にも true を返す。型の決まらない `x` の `typeof x[k]` も同じ。レコードでは、キーの長さと最初の文字で先にふるい分けるので、普通のキーは遅くならない。`"extra" in p` は、オブジェクトのクラス番号だけで決まるときは、フィールドの名前を比べない。`interface Ok<T> extends Omit<Impl<T>, "error">` のように、クラスを一部だけ見せるインターフェースは、そのクラスとして扱う。`return other;` のあるコンストラクターは、空のコンストラクターと、`new` の代わりに呼ぶ関数に分ける（`given_back.rs`）。型引数の `{}` は `unknown` になる（`published.rs`）
- 省略できるフィールドでは、「無い」と「`undefined` を渡された」を区別する。どちらも `$Und` 型の値で、無いときは `$undef`、渡されたときは `$given` が入る（`begun.rs`）。普通の `undefined` の比較は型だけを見るので、両方で成り立つ。`in`、`Object.keys`、`{ ...o }`、`...rest`、`Object.assign`、表示だけが 2 つを区別する。TypeScript のファイルでも、`any` を実行時のキーで読むとき（`(this as any)["on" + name]`）は、クラスのメソッドと、配列・文字列・数値のメソッドも見つかる。総称クラスのメソッドなど、値にできないものがあってコンパイルできないときは、この仕組みなしでコンパイルし直す（`by_name.rs`）。組み込みの `Error` などを継いだクラスも値にできる
- 変数を使うクラスを値として使うこと（`return class { … }`）ができる。クラスは `(...a) => new P(k, ...a)` という関数になる（`captures.rs`）。関数を呼ぶたびに別のクラスになるので、`x instanceof P` は、どの関数で作ったかを比べる。そのために、関数を入れるオブジェクトを呼び出しごとに 1 つ作り、ほかの変数と同じようにインスタンスへ渡す。静的メンバーは、まわりの関数の変数と関数になり、`Object.assign` で関数に付ける（`made_statics.rs`）。代入される静的フィールドは、まわりの関数の変数を読み書きする getter と setter になる。型が宣言から分からないものと、`P.name` は、まだできない
- 渡されたクラスを継承する関数（`mixins.rs`）は、クラス以外の引数も取れる。`class extends N(A, "x")` では、`"x"` をクラスの前の定数に入れる。引数がクラスの親でなくても、`extends f("x")` と書かれていれば、同じようにクラスを作る。型の呼び出しの形が複数ある定数（`{ <A>(a: A): A; <A, B>(…): B }`）は、オーバーロードした関数の宣言になる（`call_forms.rs`）。名前空間の中の名前空間と、`node:path` などの Node のモジュールも、値として使える
- rxjs を TypeScript のソースからコンパイルできる。オーバーロードの宣言のうち、`BooleanConstructor` や `PromiseConstructorLike` を取るものは、同じ名前の宣言がほかにあれば使わない（`constructor_types.rs`）。`x is S` を返す関数を取る宣言は、渡された関数がそれを言わないときは使わない。`interface I<T> extends C<T>` の値を、`any` に入れた `new C<T>()` に足して作る関数では、`I` はクラスになる（`grown_results.rs`）。`Iterable<number>` を含むユニオンを `Iterable<any>` を含むユニオンの所に渡すと、その値だけを変換する。`this: any` を取る関数型は、`this` を取らない関数型の所にも渡せて、`this` は `undefined` になる
- 静的メンバーを持つクラスを値として使える（`static_values.rs`）。`typeof C` や `{ new (n: number): T; zero: T }` の型の所に渡すと、呼び出しと静的メンバーを持つオブジェクト `C%whole` になる。これは、静的メンバーがクラス以外のものから読まれるときだけ作る。継承した静的フィールドへの代入は、この値を通すと `TypeError` になる。関数の中で作ったクラスの `x instanceof C` は、関数のどの呼び出しが作ったクラスかも見る。クラスの後ろで宣言した定数を、静的フィールドの初期化より後に使えるように、オブジェクトに入れて持つ（`captures.rs` の `late`）。オブジェクトを `Record<string, any>` として読むだけの関数には写しを渡し、読むだけかどうかは、中の関数、別名の定数、戻り値を捨てる呼び出しも追って決める（`read_only.rs`）
- 関数の中で作ったクラスは、関数を呼ぶたびに自分の静的フィールドを持つ（`made_statics.rs`。型の無い JavaScript では `js_statics.rs`）。クラス自身が使う静的フィールドの変数は先に宣言し、先に作ったインスタンスからも後のフィールドが見えるようにする。JavaScript の `x instanceof C` も、どの呼び出しが作ったクラスかを見る。`IField<bigint>` を `IField<any>` として見るときは、`bigint[]` を受け取るか返すメソッドと関数を、配列を写して呼ぶ。引数の配列を変える・持ち続ける関数や、新しくない配列を返す関数ではコンパイルエラーにする（`read_only.rs` の `can_copy`・`plain_function`）。読むだけのときは、呼ぶと `TypeError` を投げる関数になる。`get(o, k)` の `k` が 1〜8 個の決まった名前なら、名前ごとの呼び出しに分ける（`type_maps.rs` の `by_each_key`）。プログラムがパッケージの `.ts` ファイルを指すと、そのプログラムのほかの import も、パッケージの `src/` に TypeScript があればそちらを使う（`modules.rs` の `sources_of`）
- `bigint` は、2^53 − 1 までは数 1 つで持ち、それより大きい値は 32 ビットずつの配列で持つ（`bigint.ts`）。足し算・掛け算・割り算などのループは、wasm の 64 ビット整数の命令で書いてある（`big_kernels.rs`）。256 ビットどうしの掛け算と、256 ビットの数で割った余りには、途中の値を全部ローカル変数に置く専用の関数がある。`@noble/curves` の ed25519 の署名は 0.40 ms、検証は 0.96 ms（Node は 0.2〜0.3 ms と 0.6 ms）
- 関数の中で作るクラスの `static #n` は、名前に `#` を付けた普通の静的フィールドとして扱い、クラスの値には載せない（`made_statics.rs` の `unhidden`）。`{ [Color.Red]: 1 }` と型の `[Color.Red]: number` のキーは、enum の値になる（`desugar.rs`）。`xs.forEach(function (this: C, x) { … }, c)` は、`this` を `c` と書いたアロー関数にする。`c` が変数か `this` のときだけ（`this_args.rs`）
- `any` の値として渡るジェネリック関数には、型引数を全部 `any` にした版を足す。制約のある型引数を持つ関数には足さない。足したせいでコンパイルできなくなったときは、足さずにもう一度コンパイルする（`generic_members.rs` の `want_any_versions`、`by_name.rs` の `goes_without`）
- 型にないプロパティは、オブジェクトの隠れた表（`__more`）に入る。`Object.keys`、スプレッド、`JSON.stringify`、`any` からの変換は、この表も見る（`grown.rs`、`takes.rs`）。TypeScript では、`any` や JSON から作られうる型（`Spec::extras`）のうち、`JSON.stringify` などで `any` として見られるものと、そこへスプレッドされるものだけが表を持つ（`extras.rs`）。`const { token, ...rest } = s` や `{ ...rest, at: 1 }` でも残る。`{ limit: 1, ...options }` の `limit` は、`options` の型に無くても表にあればそちらになる。表のプロパティは、型の欄より後に並ぶ（JavaScript では書かれた順）
- JavaScript の `P.prototype.x = null` のあとでインスタンスが `x` に代入するとき、プロトタイプの値は `%x` という名前で持ち、`o.x` は `"x" in o ? o.x : o.%x` として読む（`proto_values.rs`）。`P.prototype.constructor = Q` もここで扱う。同じ名前のメソッドやゲッターを持つクラスがあるプログラムでは使わず、コンパイルエラーになる
- `x.m === P.prototype.m` は、`x` のクラスを調べる式になる（`same_methods.rs`）。メソッドの値を作らずに済む。`["a", "b"].every((m) => this[m] === proto[m])` は、名前ごとの比較に開く
- JavaScript で、`next` を持つオブジェクトや `[Symbol.iterator]` を代入したオブジェクトは、`for...of` やスプレッドで回せる（`own_iterators.rs`）。`new Boolean(x)`・`new Number(x)`・`new String(x)` は、値を 1 つ持つオブジェクトになる（`wrappers.rs`）。kind-of が見る `[object Arguments]` はまだなく、`arguments` は配列に見える
- `f.apply(x, args)` の `args` は、`undefined` や `null` でもよい（`apply_lists.rs`）。`f(...xs)` は、`f` が関数の中の関数でも、長さの分からないリストを渡せる
- getter や setter を持つオブジェクトリテラルに、プログラムがほかの名前のプロパティを足すときは、隠れた表（`__more`）を持つ型にする（`grown_literals.rs`）
- `name in x` は、JavaScript でも、クラスのメソッドと、`constructor`・`toString` のような継承した名前を見つける（`records.rs`）。`x` がオブジェクトでなければ `TypeError`。以前はエラーなしに `false` になっていた
- 数値を取る組み込みの関数やメソッドに、型の分からない値を渡すと、JavaScript と同じ規則で数値に変える（`xs.slice("1", undefined)`）。以前は実行時に止まっていた
- `module.exports` のないスクリプトを関数の中で `require` すると、最初にそこを通ったときに 1 度だけ実行する
- 実行時に継承元のクラスを選ぶもの（@babel/parser）と、`fs` そのものを書き換えるもの（graceful-fs と、それを使う fs-extra・exceljs）は、事前コンパイルに向かないので、QuickJS に任せる
- エラーなしに結果が違う所は、JavaScript の適合テスト test262 で探すようにした。分野ごとに最大 20 個の決まったテストを使う。`eval`・非 strict モード・Temporal は除き、Node が通るものだけを数える。2026-12-30 の時点（下の項目より前）で、約 45% が合格、39% はエラーで断り、15% は結果が違った。全部を通すことは目標にしない
- JavaScript の `x; let x = 1` は、同じ関数の中で宣言より前に使っていれば `ReferenceError` を投げる（`early.rs`）。早く動きすぎたクロージャは、まだ `undefined` を読む
- ジェネレーターの引数は、最初の `next()` ではなく、呼び出しのときに既定値を入れて分解する。`const {} = null` と `const { ...r } = null` は投げ、`const [] = x` は `x` から何も取り出さない
- `x.a ||= v`・`&&=`・`??=` は、入れるものがあるときだけ setter を呼ぶ。JavaScript の private な getter と setter は、どの代入演算子でも動く。前は `NaN` や `undefined` になった
- `this` を使わず何も返さない関数の `new F()` は、`F` のインスタンスを作る。前は `undefined` になった。JavaScript の `Object.create(null)` は、`constructor` や `toString` を持たない
- `then` に渡す 2 つの関数は、違う型の値を返してよい。前は、そこでプログラムが止まることがあった
- 渡された prototype にメソッドを足す関数（`define(Rgb, rgb, extend(Color, { ... }))`）は、同じファイルにあれば、呼び出しの場所に展開する（`proto_helpers.rs`）
- `Math.pow` の最後の段に 2 つ目の表を使う。よくある 7,016 組のうち、Node と桁が違うのは 661 組から 13 組に減った。速さも上がった（500 万回で 130 ms から 94 ms、Node は 27 ms）
- 名前が決まっている `createRequire(import.meta.url)` は import になる（`create_require.rs`）。`fs.Stats` に日付が入り、`node:fs` から `promises` を import できる
- 組み込みクラスの `X.prototype` を値として読むと、メソッドを「`this` を取る関数」として持つオブジェクトになる（`builtin_protos.rs`、44 個の名前）。`Object.getPrototypeOf([])` も同じオブジェクトで、`const { hasOwnProperty } = Object.prototype` も動く
- よく出るエラーの文面は V8 と同じにした。呼び出しや読み取りの式も入る（`Cannot read properties of undefined (reading 'x')`）。型の分からない値を使う前に、その場所を記録する
- 型の分からない値に入った `BigInt` は、プリミティブとして扱う。前は、2 つを `a + b` で足すと、エラーなしに文字列になった
- JavaScript で互いに上書きするメソッドは、引数の数をいちばん多いものに揃え、どれかが値を返すなら全部が値を返す（`overrides.rs`）。前は、親のクラスを通した呼び出しで、引数や結果がエラーなしに消えた。足した引数は `length` にも数えられる
- エラー・Promise・Map・Set・Date・正規表現は、型にないプロパティも持てる（`e.code = 1`、`promise.cancel = f`）。プログラムがその名前で書き込む場合に限る
- コンストラクターの `this[k] = this[k].bind(this)` は、名前を `Object.getOwnPropertyNames(P.prototype)` から取っても、クラスのメソッドとインスタンスのものを区別する
- `P.prototype.x = 1` があり、インスタンスも `x` を書き込むとき、別のクラスに `x` というメソッドがあってもよい。そのような `P` がブロックの中や `P` を返す関数の中にあるときと、プログラムのどこかで `x` をパターンで取り出す（`{ x } = o`）か `o.x++` で変えるときは、まだエラーになる
- `node:fs` のよく使う 17 個の関数に、コールバックを取る形を足した。処理はその場で済ませ、結果を `setImmediate` で渡す
- 値として読んだメソッドは、JavaScript と同じくクラスと名前ごとに 1 つの関数になる（`method_objects.rs`）。`a.m === b.m` と `a.m === A.prototype.m` は `true` で、`on("x", this.m)` で足したものを `off("x", this.m)` で外せる。`this` は呼び出しから受け取るので、`const f = a.m; f()` は `TypeError` になる。前は、読むたびに `a` に束縛した新しい関数を作っていた。`this` がそのクラスのインスタンスでない呼び出しは、そのことを書いたエラーになる。`this.m = this.m.bind(this)` のあとの `a.m` は、そのインスタンスの束縛した関数になり、`a.m()` は今までどおりメソッドを直接呼ぶ
- JavaScript がシンボルを文字列や数値に変えようとする所（`"" + s`、`+s`、`[s].join()`）では `TypeError` を投げる。`String(s)` と `s.toString()` は使える
- `C` を継承しないコンストラクター関数の中の `C.call(this, x)` は、`C` の本体の写しを新しいオブジェクトに対して実行する。`arguments` を使う関数は、まだこの形で借りられない
- コンストラクターが途中の `return` より後で書き込むフィールドは、そこで戻ったときには「ない」。前は `0` や `false` になっていた
- `String(f)` と `f.toString()` は、それを使うプログラムではソースの文字列を返す（`sources.rs`）
- 正規表現の `v` フラグは、集合の演算と `\p{RGI_Emoji}` などの文字列のプロパティまで使える。`\q{...}` はエラーになる。`Intl.Segmenter` は書記素に分ける。単位が `word` と `sentence` のときは例外を投げる
- `Object.freeze`・`seal`・`preventExtensions` の後の書き込みは、Node と同じメッセージの `TypeError` になる（`fixed_stores.rs`）。これらを使うプログラムだけ、書き込みの前に「変えてよいか」を聞くコードを足す。型から凍結されないと分かる値には聞かず、残りも、番号の付いていない（`Map` の鍵になったことがない）物ならすぐ終わる。strict でないコードで、凍結された物への代入の値を使うところは、コンパイルできないと知らせて止まる
- 関数が、宣言より前に呼ばれて `let`・`const`・`class` を読むと、`Cannot access 'x' before initialization` になる（`tdz.rs`）。宣言より前に動きうる関数が読む名前だけ、宣言が済んだかを覚える。`switch` の中の宣言は、まだ見ていない
- JavaScript の `for...in` は、プロトタイプに足された列挙できるメンバーも並べる（`shown.rs`）
- `Buffer`・`URL` などが `globalThis` にあるかを尋ねる式（`"Buffer" in globalThis`、`const { Buffer: B } = globalThis`）は、コンパイル時に決まる（`given_globals.rs`）。結果が決まっていて実行しない枝と、esbuild や Babel が書く決まった形は `idle.rs` が片付ける
- `x.constructor` は、プログラムが名前を書いていないクラスなら、クラスごとに 1 つの関数になる。`name` と `===` は使えて、呼ぶと `TypeError`（`__nativeClass`）
- `f.length` と、`this` を取るかどうかは、ファイルごとに名前を付け直したあとの名前で持つ。別のファイルに同じ名前の関数があってもよい
- JavaScript の `obj[name]` と `name in obj` は、クラスのメソッドも見つける。表に入れるのは、プログラムのどこかに文字列かキーとして書いてある名前のメソッドだけ（`by_name.rs`）
- `const C = process.env.NODE_ENV !== "production" ? A : B` の `A` と `B` がクラスのときは、`NODE_ENV` がないものとしてコンパイル時に選ぶ。実行時の `NODE_ENV` で別のクラスになるときは、始めに例外を投げる（`env_classes.rs`）
- JavaScript の配列には穴がある（`gaps.rs`）。`[1, , 3]`・`new Array(3)`・`delete a[1]`・`length` を伸ばした所の要素は、`undefined` と区別する。`forEach` や `map` は飛ばし、`1 in a` は false になる
- JavaScript では、型付き配列と `Buffer` にも、名前の付いたプロパティを足せる
- `f.prototype = C.prototype` とした関数は、`x instanceof f` に使える。実行するまで分からない関数やクラスにも、`typeof`・`instanceof`・`.prototype` が使える
- 非同期ジェネレーターの `return`・`yield*`・`it.return(v)` は、仕様と同じ数のジョブを待つ。ほかの Promise と混ざったときの順番が Node と同じになる
- クラス自身を返す `static get [Symbol.species]()` は、書いていないのと同じに扱う。同じファイルの中でそのクラスを継承していれば残す。別のファイルで継承しているかは見ない（`symbols.rs` の `Species`）
- 配布版の JavaScript のまま Node と同じ結果になるのを確かめたもの: redux、reselect、tldts、`@tanstack/form-core`、`@noble/post-quantum`、`@scure/btc-signer`
- `{ ...base }` で写した、`this` を使うメソッドは、新しいオブジェクトを `this` にする（`spread_this.rs`）。オブジェクトリテラルのメソッドは自分のオブジェクトをキャプチャしているので、写すときに、新しいオブジェクトをキャプチャした関数を作り直す。欄の型が変わって元のメソッドの `this` に合わないときは、コンパイルエラーになる。getter は、写すとその値の欄になる。setter だけの性質は、写すと `undefined` の欄になり、`Object.keys` には出ない
- `const M = <T extends Ctor>(B: T) => class extends B { ... }` のように、もらったクラスを継承する関数（`mixins.rs`）は、`M(A)` ごとに 1 つのクラスになる。`constructor(...args: any[]) { super(...args); ... }` の引数は、親のコンストラクタの引数と型になる。使えるのは、同じファイルの一番外側にある関数を、クラスの名前か別のそういう呼び出しを渡して呼ぶときだけ
- `[[1, 2], [3, 4]] as const` の行はタプルになる（全部の行が同じ型のとき）。`f(o, "name")` の `K extends keyof T` は、`T` が決まってから文字列そのものになるので、`T[K]` はその欄の型になる。`c ? xs : []` の `[]` は `xs` の型になる。関数の中の `const f = () => v; f.set = ...;` は `Object.assign(f, { set: ... })` になる（すぐ後ろに並ぶ代入だけ）
- オブジェクト型のジェネリックなメソッド（`interface Box { get<T>(k: Key<T>): T }`）は、プログラムが呼ぶ型ごとに 1 つの欄になる（`get__g0`、`get__g1`。`generic_members.rs`）。番号は `Spec::method_instances` に `%` という名前で貯め、`get` を持つ全部の型で共通なので、値は欄の名前だけで別の型に渡せる。クラスも同じ番号の版を作る。ジェネリック関数の値は、`%call` というメソッドを持つオブジェクトになる。関数はその場に書くか名前で渡す必要があり、引数と結果に型が要る。一度も呼ばれないメソッドの欄は無いので、`console.log` に出ない
- `f<K extends keyof M>(k: K, x: M[K])` のように、引数の型に `M[K]` があるジェネリックな関数やメソッドを、文字列リテラルで呼ぶと、`K` はその文字列だけを表す（`bind_literals`）。文字列ごとに実体を1つ作り、その中の `o[k]` は、その名前のフィールドとして読み書きする（`keyed_body`）。`k` に代入する関数ではしない
- `string & { readonly __brand: "Id" }` のような、文字列や数との交差型は、その文字列や数として扱う
- `const s = { list: <T>(x: T) => [x] }` のジェネリック関数は、`s` を `s.list(...)` の形でしか使っていなければ、関数 `s%list` にする（`generic_props.rs`）。`export` した `s` ではまだしない
- `AbortController`・`AbortSignal`・`EventTarget`・`Event` は `events.ts` にあり、使うプログラムにだけ入る。イベントの伝播（capture や bubble）は無い
- タプルの `length`・メソッド・`for...of`・スプレッドは、要素を並べた配列を作って処理する。そのため、タプルを変えるメソッド（`push` や `sort` など）はエラーにする。`Object.assign(o, ...)` は、`o` の型が分かっていれば、フィールドを1つずつ代入する。`Partial<C>` は、クラス `C` の宣言の中でも使える
- 型から計算する型（`type_maps.rs`）は、型引数が決まった実体ごとに計算する。`{ [K in keyof T]: ... }`（`as` での改名、`?`・`-?`）、`A extends B ? X : Y` と `infer`、`Exclude`・`Extract`・`Parameters`・`InstanceType`・`Uppercase` などが使える。文字列の型はリテラルを覚えていないので、型引数が表すリテラルは別に持つ。ジェネリックな関数の型引数のリテラルは、まだ伝わらない。`` `${infer A}/${infer R}` `` は文字列のリテラルから取り出し、`[H, ...T]` はタプルをつなぐ
- ジェネリックな関数の中の `typeof x === "string"`・`x instanceof C`・`Array.isArray(x)` は、その実体の型だけで決まるなら、実行されない側を訳さない（`decided.rs`）。`T` が数値の実体では `x.toUpperCase()` を訳せないため
- `class Schema<T> { array(): Schema<T[]> }` のように自分のクラスを包んで返すメソッドは、呼ばれた分だけ訳す（`growing.rs`）。全部を訳すと `Schema<T[][]>` … と終わらない
- `number | "auto"` のように、文字列がリテラルだけの型は、その文字列を型の横に覚えておく。`x === "auto"` でない側では数になる（`auto_or.rs`）。同じ形のオブジェクトの型が、別の所で `number | string` と書かれていれば、絞り込まない
- `peek() { return this.ts[this.i]; }` のように、要素を 1 つ読むだけのメソッドや関数の呼び出しは、その読み取りに置き換える（`peeks.rs`）。無いときに `undefined` でよいかは、呼んだ側の使い方で決まる。サブクラスがあるクラスでは、`#peek` と `private` のものだけ。オブジェクトの外からの呼び出し（`p.peek()`）は置き換えない
- `{ x: undefined }` の `x` は、キーにも表示にも出る。同じ形のオブジェクトの型に `x` が無いものが 1 つでもあれば（`x?: T` や `Partial`）、区別できないので出ない（`Spec::left_out`）
- `const { value, done } = x` のように 1 つのオブジェクトから取り出した変数は、`done` を調べると `value` も絞り込まれる（`linked.rs`）。調べる式を `x.done` に読み替えて `x` の型を絞り、残った型の `value` を使う。どちらかに代入するプログラムでは絞り込まない
- `const ok = typeof x === "string"; if (ok) x.length` のように、テストを入れた定数でも絞り込む（`held.rs`）。TypeScript と同じく、テストの中の変数が代入し直されないときだけ。内側の関数の中と、フィールドのテストでは絞り込まない
- `type Token<T> = symbol & { [brand]: T }` のような印付きの型は、値としては symbol や文字列のまま。`T` は変数ごとに覚えておき、`get<T>(t: Token<T>): T` を呼ぶときに使う（`phantom.rs`）
- `k === "amount" ? f(e[k]) : ...` の `e[k]` は `e["amount"]` に置き換える（`known_keys.rs`）。`w[kind](v)` は、引数の合うメソッドごとの呼び出しに分け、実行時に名前で選ぶ
- `{ ... } as const` の表を `Record` を取る関数に渡すと、その場で `Record` を作って渡す。表に書き込む関数を呼んでも、元の表は変わらない（TypeScript の型では、書き込みは普通できない）
- `{ [k: string]: V; a: A }` や `Record<string, V> & { a: A }`、それと同じ形の interface は、一部のプロパティの型を知っている `Record` になる（`__Named`、`records.rs`）。wasm では `Record<string, V>` と同じ struct なので、どちらがどちらの場所に来ても写さずに渡せる。型の分かっているプロパティは、読むときに変換する
- 関数は、後ろで宣言する `const` を使える（`const f = () => g(); const g = () => 1;`）。その定数を値なしで先に宣言し（`desugar.rs` の `early`）、型は、型を書いていない変数と同じように推測する
- 型の上では文字列に `null` はないが、`x as string` は `null` を持ちうる。その検査をするのは、そういう cast のあるプログラムだけ（`Spec::null_strings`）
- 無い文字列（`split` の足りない部分、当てはまらなかったグループ、範囲の外の `words[i]`）は、`string` 型のまま内部では `null` で持ち、プログラムには `undefined` に見える（`Spec::lost_strings`）。変数・フィールド・引数・戻り値・`Map` のキーのどこに置いてもよい。`.length` やメソッドの呼び出し、`<` での比較はトラップする。`null` を文字列に cast するプログラム（`Spec::null_casts`）では、`null` は `null` のまま
- 範囲の外の数値は、計算と大小比較では `NaN` になる（`xs[i]!` と書いても同じ）。`const x = xs[i]` のように変数へ置く所や、`[xs[i - 1], x]` のような配列の中では、今もトラップする
- `for (let i = 1; i < xs.length - 1; i++)` の中の `xs[i - 1]`・`xs[i]`・`xs[i + 1]` は必ずあるので、無い場合のコードを作らない（`records.rs` の `Each`）
- `{} as User` は、フィールドを後から入れる `User` になる。ジェネリック関数の中の `{} as T` も同じ。無いことがありうるフィールドには、無いことを表す値を入れる（`Spec::begun`）。数値は専用の NaN、真偽値は 2、ほかは `null`。表示・比較・検査では `undefined` に見え、`Object.keys`・`in`・JSON には出ない。型に `null` があるフィールドは `undefined` との union で持つ。ほかの型のフィールドには費用がかからない（`begun.rs`）。`const out: Partial<User> = {}; …; return out as User` では、`out` のリテラルを最初から `User` として作り（`Spec::made_as`）、キャストは同じオブジェクトを返す。2 つの型の `Partial` が同じ形になるときは、どちらとして作るか決められないので、フィールドの足りないオブジェクトのキャストはトラップする
- `T extends Record<string, (s: S, n: number) => S>` への `create({ add: (s, n) => s + n })`: 関数の引数の型は制約から取り、`T` はそうして決まるリテラルの型になる（`arms.rs`）
- 型を書かない `const out = [];` は、`push`・`unshift`・`splice`・`out[i] = x`・`out = xs` で入れる値の配列になる。内側の関数で入れる場合や、`rows[y].push(x)` も同じ。前のコンパイルが知らなかった型を記録して、次のコンパイルで使う（`Spec::guesses`、`filled.rs`）。そのあと、async 関数の戻り値の型は学び直す。何も入れない配列は数値の配列になる
- 型を書かない `let best = null;` は、あとから入れる値の型と `null` の union になる。型を書かない `const counts = {};` は、`counts[k] = x` で入れる値の `Record` になる。学び方は `const out = []` と同じ（`filled.rs`）
- 型を書かない引数は `any` になる（rest は `any[]`）。クラスの型のないフィールドも `any` で、`items = []` は `any[]`、`table = {}` は `any` の `Record` になる（`untyped_params.rs`）。引数の型が使う側で決まる `xs.map(x => …)` のような関数は変わらない
- 戻り値の型を書かずに自分を呼ぶ関数は、中では自分の結果を `unknown` と見る。それで結果が数値・文字列・真偽値に決まればその型に、決まらなければ `any` になる（`returns.rs`）
- `const xs = []; xs.push([k, v]);` が `new Map(xs)` か `Object.fromEntries(xs)` に渡るとき、`xs` の要素は組になる。見るのは `xs` を宣言したブロックの中だけ（`pairs.rs`）
- オブジェクトの中のジェネリック関数は、結果の型を書かなくてもよい（`array: <T>(of: Schema<T>) => new List(of)`）。結果の型は型引数ごとに学んで `Spec::guesses` に貯める（`generic_members.rs` の `RESULT`）。制約に合わない型引数の版は呼ばれることがないので、中身は `throw` だけになる
- ジェネリックな型の外で書いた `Task<T>["run"]` は `Task%run<T>` という別名になり、引数から `T` を推論できる（`cycles.rs` の `Members`）
- 表示するフィールドの順番は、同じ型のリテラルの順番がどれも矛盾しなければ、全部に合う 1 つの順番にする（`Spec::literal_orders`、`objects.rs`）
- `Omit<A | B, K>` と `Pick<A | B, K>` は `A` と `B` のフィールドを全部持ち、片方にしかないものは無くてもよい。`Array.fromAsync(xs, f)` は `for await` のループとしてコンパイルする（`resume.rs`）
- `P | false` は、真偽値との union として持つ。`p ? p.x : 0` や `p !== false` で真偽値を除くのは、プログラムがその union を `false` で書いていて、同じ型の union で真偽値が `true` になりうるものを、書きも作りもしないときだけ（`narrow.rs` の `only_false`）
- `[T, ...T[]]` は `T[]` になる。配列の rest を持つほかのタプルは、まだ使えない
- クラスは、型引数 `S extends string` がどの文字列かを知らない。そのため `{ [P in S]: V }` は、クラスの中では `Record`、外ではオブジェクトになる。それが理由でコンパイルできないときは、その型をどこでも `Record` にする（`Spec::wide_maps`）
- `new Machine(table)` の型引数がフィールドから決まらないときは、`const table: Table<S, E>` の別名の引数から取る（`alias_args`）
- `table[xs[i]]`・`xs[i] in table`・`map.get(xs[i])`・`set.has(xs[i])`・`list.includes(xs[i])` は、`i` が終わりを越えていれば `undefined` を探す。`table[x] > 0` は、`Record` に `x` がなければ false になる。配列の `xs[i] > 0` も false になる
- `v` に型のない `(v = start()) => ...` は、既定値を返すだけの関数を作り、その戻り値の型を使う（`defaults.rs` の `computed`）。その関数は呼ばれない。既定値が名前で使えるのは、ファイルの一番外で 1 回だけ宣言したものに限る
- `Record` や添字シグネチャのある型を継承する `interface` は、名前の付いた項目を持つ `Record` になる。`interface C<T> extends Iterable<T>` は `[Symbol.iterator]` を持つ（`heirs.rs`）
- 上のクラスのフィールド（抽象も含む）を下のクラスが getter で実装するとき、またはその逆のとき、その一族は全部 getter で読む。下のクラスのフィールドは `size%stored` という名前で持ち、表示や JSON では `size` に戻る。以前は、上のクラスから読むと違う値が出ていた
- `Object.values(o)`・`Object.entries(o)` は、省略できるフィールドがある型や、もっと多くのフィールドを持つかもしれない型では、そのオブジェクトが実際に持つものだけを返す
- `Object.assign(new Error(m), { code, path })` は、そのフィールドを持つ `Error` の子クラスのインスタンスを作る（`error_fields.rs`）。`Error & { code?: string }` と `NodeJS.ErrnoException` は、`name`・`message`・`stack`・`cause` とそのフィールドを持つオブジェクト型になる
- `catch (e)` の `e` は、`unknown` と同じ変換でオブジェクト型になる。クラスのインスタンスから `e as { code: string }` にすると写しができるので、そこへの書き込みは元に届かない
- `unknown` の `Set`・`Map` は、`Set<string>` などとして使うと新しいものになる（配列や `Record` と同じ）。`Object.assign(new Game(), JSON.parse(s))` は、`Game` が持つフィールドだけを写す
- `string[] | Set<string>` のように、どれも反復できる型の union は、`for...of` と `[...xs]` に使える
- 正規表現のグループが一致に加わらなかったとき、TypeScript は `string` と言うが、値は `undefined`。`const [, a, b] = m` や `m[2]` は `string` として使え、`b === undefined`・`b ?? "x"`・`string | undefined` の引数・表示では `undefined` になる。型のないリテラル `{ a, b }` に入れると、そのフィールドは `string` なので、読んだ所でトラップする
- `[name: string, ...args: string[]]` のような名前付きの残りは、`[name: string, ...string[]]` と同じ
- `(a, b = 0) => …` を関数型が決まっている所に書くと、`b` の型は既定値からではなく、その関数型から決まる。`(...a: T[]) => R` が決まっている所には `(first, ...rest) => …` も書ける
- `const c = { Cookie: "x" }` を `Record<string, string>` の引数に渡すと、`c` は最初から `Record` になる（ほかに方法がなくコンパイルが通らないときだけ）
- `EventOf<K>` のような別名も、中で `K` を添字に使っていれば、`on("paid", …)` の `"paid"` から型が決まる。省略した型引数の既定値（`K extends keyof Events = keyof Events`）も、名前の一覧を持つ
- `` S extends `${string}:${infer N}` `` の `S` の中身をコンパイラーが覚えていないとき、`N` はどんな文字列でもよいとみなす。`{ [K in N]: string }` は `Record<string, string>` になる
- `Handler<any>[]` に入れた `(e: Event<User>) => …` を呼ぶと、`Event<any>` は `Event<User>` の写しになる（`instances.rs`）。書き込みが失われないように、プログラムがその型のフィールドのどれかに書き込むときは写さず、これまでどおりトラップする
- `T[]` は `any[]` として使えない。写しになり、`push` や `sort` が元に届かないから。`(rows: Order[]) => …` を `(rows: any[]) => any[]` として使うこともできない。`any` なら使える
- 例外は、`deps: readonly Target<any>[]` のように `readonly` と書かれた引数に、プログラムがどこでも変えない配列の変数を渡すとき。写しができるが、変わらないので違いは見えない（`read_only.rs`）。`Target<number>` の要素は、`Target<any>` として代入できて、そのフィールドに書き込む所がないときだけ
- フィールドの多いオブジェクトの配列（`readonly { price: number }[]` に渡す `Order[]` など）は、プログラムの関数がそれを読むだけなら渡せる。同じオブジェクトが入った新しい配列を渡す。`Order[]` を受ける関数が要る所に、もっと少ないフィールドだけを読む関数を置くこともできる。配列をしまっておくコンストラクタにも、引数が `readonly` で、プログラムがその配列をどこでも変えないときは渡せる
- `createStore({ n: 1 }, { add: (s, k: number) => ... })` の 2 つ目の型引数が `A extends Record<string, (s: S, ...args: any[]) => S>` のとき、`s` の型はこの制約から決まる
- `MailJob | ReportJob` の `job.tries++` のように、共用体のプロパティに書き込むときは、オブジェクトがどれなのかを調べて書く。どれにもそのプロパティが要る
- `(o as Record<string, unknown>)[k] = v` は、`k` が指す `o` のフィールドに書く。そのフィールドが無いときと、`v` がそのフィールドの値にならないときはトラップする。`const r = o as Record<string, unknown>` のように変数に入れたときも、`r` への書き込みで `o` が変わる（`aliases.rs`）。`r["extra"] = 1` のように、`o` のフィールドにない名前がプログラムに書いてあると、`r` は写しになる
- `unknown` の `u as Point` は、別の型のオブジェクトでも `Point` のフィールドを持っていればそのまま使うので、どちらの名前も同じオブジェクトを指す。その型のフィールドがどれも省略できるとき、そのオブジェクトにないフィールドにプログラムが書き込むとき、写しにしないとコンパイルできないときは、写しになる
- `x is Record<string, unknown>` と宣言した `isObject` で `if (isObject(u))` と調べたあとも、`u` は `unknown` のままで、`u[k] = v` は元のオブジェクトに書く。フィールドを持つオブジェクトに新しいプロパティを足すと `TypeError` になる
- `Record` の `r as { limit?: number }` は、その中身を持つ新しいオブジェクトになる
- 上のクラスにメソッド `area()` があるときの `area = () => ...` は、メソッドとフィールドの両方になる。呼び出しはメソッドを使い、`xs.map(c.area)` はフィールドを読む。その名前のフィールドに書き込む所があれば、フィールドだけになる
- インターフェースの `transform?(m: M): S` に対して、メソッド `transform` を持つクラスは、そのインスタンスで呼び出す関数を返す。JavaScript の `const f = s.transform` は `this` を失うが、ここでは失わない
- `providers.get(key) as Provider<T>` のような、`any` のインスタンスから別のインスタンスへの型変換も写しになる。条件は `Handler<any>` と同じ
- `(...ns: number[]) => …` は `(...args: any[]) => …` として使える。残余引数の配列は呼び出しごとに新しいので、写してよい
- `xs[0].kind === "text"` のあと、`xs[0]` はその種類として読める。配列を変えるかもしれない呼び出しや、`xs[i] = …` のあとは忘れる
- `T` が `Token<T>` のような総称クラスの引数から決まるとき、期待される型が広くても `T` は変えない
- `Promise<number>` を `Promise<unknown>` として `Map` などに入れると別の Promise になるが、受け手が付いているかは 2 つで 1 つと数える。以前は、処理した拒否が「処理されていない」としてプログラムを止めていた
- 型の違う Promise の `Promise.allSettled([a, b])` は、`Promise.all` と同じく組（タプル）を返す
- `T extends { default: unknown }` は、`T` に `default` が必ずあるときだけ成り立つ。`command({ options: { port: { kind: "number" } } })` の `options: O` のように、引数の型の中にある `O` でもリテラルの型が残る
- `o.short ? a : b` で、`o` の型引数に `short` が無ければ、`a` はコンパイルしない（`decided.rs`）
- `unknown` の場所に置いた `[]` や `{ … }` は、同じ場所への型変換（`(v.a as string[]).push("x")`）が 1 種類だけなら、最初からその型で作る（`empties.rs`）。以前は型変換が写しを作り、書き込みが黙って消えていた。同じ場所を 2 種類以上の型に変換するときや、別の名前から変換するときは、今も写しになる
- `return { values: values as Record<string, V> }` のように、その関数が `{}` から作った `Record<string, unknown>` を最後に型変換するときは、別の `Record` に作り替える（`last_uses.rs`）
- `r.exec(s) ?? []` の `[]` は、グループの無い一致になる
- `x instanceof Map` のあとの `x.get(k)` は、キーの型が合わない `Map` では `undefined` になる
- 条件型の `infer` は、メソッド（`run(i: I): infer O`）と `O | Promise<O>` の中でも使える。以前は当てはまらないとされ、値が黙って `undefined` になることがあった
- `number` を入れる `Record`・`Map`・`Set` は、`unknown` を入れるものと持ち方が違う。引数を読むだけの関数には、配列と同じように写しを渡す（`read_only.rs`）。関数がそれを書き換えるか、取っておくか、返すなら、その呼び出しはエラーになる。`xs.map(f)` のように作ったばかりでほかに持ち主のない配列は、いつでも広い型の配列にできる
- 関数の値（`tests.every(t => t(row))` の `t` など）に渡すオブジェクトや配列も、同じように写しを渡す。どの関数が呼ばれるかは分からないので、その引数の型を受け取る関数の値のうち 1 つでも、引数を変えたり取っておいたりするなら、エラーのままにする（`Spec.changing`）。引数をそのまま名前のある関数に渡すときは、渡した先も調べる
- 自分の関数の中で自分を使う表（`const FN = { SUM: …, AVG: … FN.SUM(xs) … }`）は、`satisfies` が付いていても、`keyof typeof FN` を先に使っていてもよい
- `undefined as T` は、後で値を入れる変数やフィールドのためのもので、型は `T | undefined` になる
- `(t["n"] as number)++` や `(o.n as number) += 2` は、`t["n"] = (t["n"] as number) + 1` と同じになる（`pairs.rs`）。`f().n` のように 2 回読むと結果が変わりうるものは、まだエラーになる
- `const { [k]: _, ...rest } = x` の `k` は、文字列リテラルの型か、フィールドの名前のどれかになる。どれかは実行するまで分からないときは、フィールドごとに場合分けする（`records.rs`）。フィールドが 17 個以上の型では、まだエラーになる
- `function (this: unknown, ...a: A) { return f.apply(this, a); }` の `this` は、`f` に渡すだけなら使える。関数の値は `this` を持たないので、渡しても結果は変わらない（`applied.rs` の `hands_on`）。`this` をほかのことに使うと、まだエラーになる
- `typeof xs[i] === "function"` は、`i` が配列の終わりより先なら `undefined` を調べたことになる。以前は、ユニオン型の要素で止まっていた
- `const ts: Token[] = words.map(w => c ? { t: "num", v: 1 } : { t: "op", v: w })` のように、結果に求められる型が、文字列リテラルで見分けるオブジェクトのユニオンなら、関数が返すオブジェクトをその中の 1 つとして作る（`generics.rs`）
- `new (class extends A { … })()` のように値として書いたクラスは、その文の前で宣言したものとして扱う（`nested.rs`）
- 関数の中のクラスは、その関数の変数と型引数を使える。変数は、コンストラクターが先頭の引数として受け取り、private フィールドに持つ（`captures.rs`）。その型は、`new` する場所で分かった型を `Spec` が覚えて、次のコンパイルで使う。途中で変わる変数は、共有のオブジェクトに入れる。型引数は、クラス自身の型引数として受け取る（`around_types.rs`）。変数を使うクラスは、値としても使える（上の「変数を使うクラスを値として使うこと」の項）
- `on<K extends Ev["type"]>(k: K, f: (e: Extract<Ev, { type: K }>) => void)` の `K` は、呼び出しが渡す文字列そのものを表す。その関数の中の `k === "x"` は、コンパイルするときに決まる（`type_maps.rs`、`decided.rs`）
- `string[] | number[]` のメソッドは、型ごとに 1 回ずつコンパイルする。その中で型の合わない `===` は偽になる。関数の配列の合併型は実行中に見分けられないので、`unknown` として呼ぶ
- mixin の作るクラスの `this.speak?.()` は、上下のどのクラスにも `speak` がなければ `undefined` になる（`mixins.rs`）
- 引用符や数字の名前（`"content-type": string`、`404: string`、クラスの `"max-age" = 0`）は、前処理でふつうの名前にする（`quoted.rs`）。名前の中の `.` は、narrowing の道筋では別の文字にする（`narrow::part`）
- `is(t, "word")` のように、型引数がすべてリテラルの引数で決まる型ガードは、その型で `t is Extract<Token, { kind: K }>` を計算して絞る（`guards.rs` の `by_literals`）。決まらないときは `null`・`undefined` だけを除く
- `t === "end" ? { t, code: 0 } : { t }` は 1 つの型 `{ t: string, code?: number }` になる。`{ t: "start" } | { t: "end", code: number }` が要る所には、文字列だけが見分ける値として、そのまま渡せる（`objects.rs` の `told_by_strings`）。中身の文字列は確かめない
- `if (!o[k]) o[k] = []; o[k].push(x)` のように、変数 `k` で選ぶ要素やフィールドの型も絞り込む。`k` が変わったとき、どれかの要素に代入したとき、ほかの関数を呼んだときは忘れる（`narrow.rs`）
- `(o[k] ??= []).push(x)` の `??=` は、`k` が指すフィールドが空のときだけ右辺を計算する。結果の型は、右辺が `undefined` にならなければ `undefined` を含まない（`records.rs`）
- `x: number[] | string[]` の `x[i]` は、どちらの配列かを調べてから読む。型は `number | string` になる
- `{}` から始まる変数の型を調べている間は、`yield` や `await` の型の推測を取り消すことがある。必要なクラスがまだ無いだけの回で取り消すと、コンパイルが終わらなくなる（`Filled::missing`）
- `() => Promise<number>` は `() => Promise<unknown>` として使える。関数が返すときに Promise を変換する（`promises.rs` の `promise_as`）。どの変換が要るかは `Spec` が覚える。`Promise<number>[]` を `Promise<unknown>[]` にすることはまだできない
- 型を書かない `const api = { a() { api.b(); } }` は、型をリテラルから決める。中の関数が使う `api` の型は、次のコンパイルで決まる（`own_name.rs`）
- `Record` でないオブジェクトの `(p ?? {}) as Record<string, unknown>` は写しになる。そこへ書き込んでも `p` は変わらない
- タプルは、`pair[i] += v` のように実行時にしか分からない数でも読み書きできる。数を各添字と比べる。`[...pair, c]` もタプルになる
- `const c: Cache<string, number> = new Lru(3)` では、`Lru` が `Cache<string, number>` になるような型引数を選ぶ。親をたどり、`implements` を書いていなければメンバーで合わせる（`generics.rs` の `heir_env`）。`xs.map(() => new Map())` と `Array.from(n, () => new Set())` は、期待される配列の型から決める
- `Pick` と `Omit` のキーが決まらないときは、どのフィールドも省略できるものとして扱う。キーのリスト（`const K extends readonly (keyof T)[]` の `K[number]`）は決められる
- `e instanceof Error && "status" in e` のあとの `e.status` は `unknown` になり、読むときに名前で探す
- 関数の中の変数の `typeof x` は、宣言から型が読めないときは、コンパイラがその変数に付けた型になる（`Compiler::with_queried`）。そういう変数を使う `type V = typeof m extends …` は、`V` と書いた所へそのまま入れる
- `{ 0: "zero", 1: "one" }` はタプルではなくオブジェクト。メンバーの名前は同じなので、形の名前を分ける（`NUMBERED`、`tuple_shape`）
- `a && f((p = 2))` の右側で代入した変数の型は、全体が真のあとも残る（`note_right`）。`for await` に渡した `AsyncIterable<T> | Iterable<T>` は、中の型ごとに `AsyncIterator<T>` にする（`as_async`）
- `many(): Parser<T[]>` を持つ `Parser<T>` は、`Parser<T[]>`、`Parser<T[][]>`…と終わりなく増える。型引数が 8 段を超えたら、その宣言と、それを名指しする宣言を `Spec::shallow` に入れてやり直す。`shallow` にある宣言の型引数は 2 段までで、それより深い所は `unknown` になる。いちばん深い版の中でコンパイルできない文は、`TypeError` を投げる文になる（`not_too_deep`、`deepest`）
- 自分を呼ぶ関数がオブジェクトを返し、その中にジェネリックなメソッドがあると、結果の型は自分を名指しする（`const lazy = <T,>(xs: T[]) => ({ map: <U,>(f: (x: T) => U) => lazy(xs.map(f)) })`）。結果にインターフェイスを付ける（`name_results`）。関数がブロックの外へ出る前に付ける
- `get: <K extends keyof S>(k: K) => …` のように結果がキーで決まるメソッドは、キーごとに版を持つ（`BY_KEY`）
- `const f = encodeURIComponent` のように、グローバル関数を値として使うと、それを呼ぶ型付きの関数になる（`global_value`）
- `{ opts: A } & { opts: B }` の `opts` は、両方のメンバーを持つオブジェクトになる（`objects_joined`）
- `xs.map((x) => [a, b] as const)` は、`a` と `b` の型が同じでも組の配列になる（`fixed_pairs`）。組を配列の引数に渡すと、関数がその引数を読むだけのときは写しが渡る（`copy_as`）
- `{ [K in keyof T]: Schema<T[K]> }` に渡した値からは、フィールドごとに `T[K]` を読み取って `T` を決める（`unmapped`）。`...ps: { [K in keyof T]: P<T[K]> }` では、引数の 1 つずつが組 `T` の要素になる（`of_each`）
- `type R<T> = T extends (infer U)[] ? readonly R<U>[] : T extends object ? { readonly [K in keyof T]: R<T[K]> } : T` の `R<Node>` は、`Node` が自分を含むとき、中でもう一度同じ `R<Node>` になる。メンバーが変わらない写像なら `R<Node>` は `Node` そのもので、変わるなら 2 度目は `unknown` になる（`begun_aliases`）。ユニオンの引数は、メンバーごとに分けてから合わせる
- `const { sqrt } = Math`、`const log = console.log`、`const B = Box`（クラス）は、使っている所をそれぞれ `Math.sqrt`、`console.log`、`Box` に置き換える（`aliases_typed`）。型を付けた変数と、代入される変数はそのまま
- `const l: Logger = console` は、`Logger` が持つ名前（`log`・`info`・`debug`・`warn`・`error`）の関数を持つオブジェクトになる（`console_object`）
- `id<number>` を値として使うと、同じファイルの関数なら `(x: number) => id<number>(x)` になる（`instantiated.rs`）
- `namespace N { ... }`（`namespaces.rs`）の宣言は、`N%x` のような名前でトップレベルに移す。`N` は、それらを export するファイルを `import * as N` したものとして扱うので、型・入れ子・ほかのファイルへの export は import と同じしくみで動く。名前空間そのものを値として使うことと、同じ名前のクラスや関数に足すことは、まだできない
- TypeScript で値として使うクラスは、インスタンスを作る関数 `C%new` になる（`ctors.rs`）。`new (...) => T` と `typeof C` はその関数の型で、変数 `c` の `new c()` はその呼び出しになる。`===`・`instanceof`・`name`・`console.log` はクラスとして働く。型引数のあるクラス、抽象クラス、ライブラリのクラス（`Map` など）を値にすることと、値を通した静的メンバーの読み書きは、まだできない
- `console.group` や `console.table` などは、ライブラリの関数（`__console_group` など）になる。`console.group` を使うプログラムだけ、`console.log` の行に字下げを付ける。オブジェクトリテラルの `get x()` と `set x(v)` は、`get.x` と `set.x` というフィールドの関数になる。タグ付きテンプレートは、文字列の配列を最初の引数にした呼び出しになる。`s.raw` は JavaScript のファイルだけで使える。イテレーターの `map`・`take`・`toArray` など、`Set` の `union` などもライブラリの関数（`__iter_map`・`__set_union`）で、呼ばないプログラムには入らない
- 正規表現は `library.ts` の `__Pattern`。パターンは実行時に、リテラルごとに 1 回だけ数の列へ翻訳し、後戻り式の照合がそれをたどる。戻り先は呼び出しスタックではなく配列に積む。1 文字や文字集合の繰り返しには専用の命令があり、探すときは一致の先頭になれない文字を飛ばす。`/a/.test(s)` や `s.replace(/a/, t)` は、毎回同じオブジェクトを使う（`desugar.rs`）。パターンを取る文字列のメソッドは `patterns.rs` にある。一致しなかったグループは、TypeScript の型どおり `string` として読むとトラップする。先に `undefined` と比べる。`\p{…}` の表は `icu_properties` から作り、プログラムの正規表現・文字列・テンプレートに書いてある名前の分だけ入れる（`unicode.rs`）。`v` フラグの集合演算と、ラテン・ギリシャ・キリル文字以外の大文字小文字の同一視はまだない
- クラスは WasmGC の struct。先頭のフィールドがクラス番号の i32。メソッドの実装が 1 つなら直接呼び、複数ならクラス番号を比べて `ref.cast` してから呼ぶ
- クロージャは、関数の番号と取り込んだ変数を持つ struct。呼び出しは、関数の表を引く `call_indirect`。関数への参照を持って `call_ref` で呼ぶより速く、struct を shared にするときに関数まで shared にしなくて済む
- `switch` は、`case` が近い整数ばかりなら `br_table` で 1 回で飛び、ほかは上から順に比べる。`for...of` は、配列と文字列なら添字で回し、ほかはイテレータで回す
- `undefined` は専用のオブジェクトで、union の中で `null` と区別できる。省略できる引数とフィールド、`??`、`?.`、値としての `||` と `&&` が使える
- union の絞り込みは、テストと代入をプログラムの流れに沿って追う。フィールドも `p.next.name` のような道筋で絞り込む。TypeScript と同じく、関数呼び出しでは絞り込みを忘れない。呼び出しが実際に中身の型を変えていたら、次に読む所でトラップする（JavaScript ならそのまま進む）
- `interface`・`type P = { … }`・オブジェクトリテラルも struct。リテラルは、置かれた場所で期待される型のインスタンスになるので、フィールドは直接読める。ほかのクラスの値がその interface として渡される所が見つかると、その型だけを「開いた型」にして、クラス番号を見る関数を通して読み書きと呼び出しをする。型の一致は、TypeScript と同じく名前でなくフィールドとメソッドで決める。`x.kind === "a"` のような比較と `switch (x.kind)` で、オブジェクトの union を絞り込む
- `--strict` を付けると、扱えない構文はその場所を示すエラーになる。付けなければ、`greent-tsc` コマンドは残りをコンパイルし、その場所を警告に出す（`lenient.rs`）。実行がその場所に来ると、何が足りないかを出して終了コード 1 で終わる。プログラムの側では捕まえられないので、間違った結果のまま進むことはない。公開パッケージでは、誰も呼ばない関数の中にだけそういう場所があることが多い。ライブラリの `compile` と greent 本体は、前と同じく全部コンパイルできなければエラーにする

## マイルストーン

| # | 内容 | 状態（2026-12-14） |
| --- | --- | --- |
| 1 | 数と真偽値 | 済（#178）。fib(30) × 4 は 10.8 ms |
| 2 | 整数版 | 済（#178）。fib(30) × 4 は 6.5 ms |
| 3 | クラス | 済（#181）。Richards は既定で 30.0〜31.6 µs（整数の引数以降。整数のフィールドで 34.4〜35.7 µs、#186 で 41.6〜42.5 µs、それまでは 84〜109 µs） |
| 4 | 配列と rope 文字列 | 途中。配列のメソッドは TypeScript で書いたライブラリ（`library.ts`）を一緒にコンパイルして動かす。使った分だけ出力に入る。`map`・`filter`・`reduce`・`sort`・`splice` など主なものと、スプレッド・`new Array(n)`・`Array.from` は済。`new Array<number>(n)` の要素は、書き込むまで `undefined` でなく 0。100 万個の `push`・合計・`pop` × 20 は起動込みで 135 ms（Bun 129 ms、Node 290 ms）。文字列は連結・`length`・`charCodeAt`・`===`・大小比較、メソッドの `slice`・`substring`・`charAt`・`indexOf`・`lastIndexOf`・`includes`・`startsWith`・`endsWith`・`repeat`・`trim`・`trimStart`・`trimEnd`・`concat`・`split`、`String.fromCharCode`、テンプレート文字列、数値と文字列の `+` まで済。数値は JavaScript と同じ、読み戻して同じ値になる最短の桁で書く（`console.log` も同じ）。100 万文字の連結と `charCodeAt` での読み出し、短い文字列の連結と比較 20 万回を × 10 で 73 ms（Bun 52 ms、Node 234 ms）。100 万文字の rope を作って平坦化する × 100 は 197 ms（Bun 186 ms）。`Map`・`Set` も `library.ts` に書いた：追加順の配列と、そこを指すハッシュの索引。反復中に追加・削除されても仕様どおりに動く（詰め直した表は、古い表から新しい表へたどる）。オブジェクトのキーは、先頭フィールドのクラス番号の上のビットに識別番号を入れてハッシュにする。配列をキーにするプログラムでは、配列も同じように番号を持つ（`$V` の 3 つめのフィールド）。関数のキーはハッシュがすべて同じなので、数が多いと遅い。残りの文字列メソッド（`padStart`、文字列での `replace`、`toUpperCase`、`at` など）、`Number` と `Math` の関数、`**` も `library.ts` にある。`toFixed`・`toPrecision`・`toExponential`・`toString(radix)`・`Number(s)` は、乱数 2 万個で Node と同じ結果になる。`Math` の関数は fdlibm のもので、精度は Node と同じ。ただし `pow` は誤差が最大 0.74 ulp（Node は 0.50）。最後の 1 ビットは Node と違うことがある。`localeCompare` は ASCII の文字の順だけを知っている。文字列の終わりより後ろ（`s[9]`）は `undefined` でなく `""` |
| 5 | クロージャ・union・ジェネリクス・例外・import | ほぼ済。クロージャは済：アロー関数と関数式を値にでき、関数の型 `(x: number) => number`、トップレベルの関数を値として渡すこと、外の変数の取り込み（宣言した関数と同じ値を読み書きする）、アロー関数の中の `this` が使える。`for` の `let` の変数も取り込める。仕様どおり、周回ごとに別の変数になる（取り込まれる変数だけ、周回ごとに新しいセルへ写す）。宣言のあと誰も代入しない変数は、セルを作らず、値をそのままクロージャに入れる。クロージャを作る関数と呼ぶ関数には整数版を作らない。union も済：`number | string` のような型は `eqref` で持ち（数値は箱に入れる）、`typeof`・`instanceof`・`null` との比較で `if`・`?:`・`&&` の中と、return する `if` の後で絞り込む。例外も済：`throw` はどの値も投げられ、`try`・`catch`・`finally` と `Error`（とその派生クラス）が使える。`catch` の変数は `instanceof` か `typeof` で絞って使う。`finally` は 1 回だけ書き出し、どう抜けてきたか（終わりまで来た・例外・`return`・`break`・`continue`）を覚えておいて、`finally` の後で続きをする。ジェネリック関数も済：型引数の組ごとに 1 つずつ関数を作る。型引数は書いても、引数の型から推論させてもよい（クロージャの引数は、ほかの引数から分かった型で型を付けて最後に推論する）。ジェネリックなクラスも済：型引数の組ごとに 1 つずつクラスを作る。型引数は書くか、代入先の型、コンストラクタの引数の順に決める。新しい組が見つかると、クラスに足して初めからコンパイルし直す（2000 組まで）。`instanceof` にジェネリックなクラスを書くと、どの組のインスタンスかは問わない。メソッドの型引数も同じ仕組みで、型引数の組ごとにメソッドを 1 つ足す（派生クラスで上書きもできる）。`interface`・型エイリアス・`implements`・オブジェクトリテラル（スプレッドとメソッドも）も済。リテラルの中の getter・setter はまだ。`Record<string, V>` とインデックスシグネチャの型は、ライブラリのクラス（`records.rs`）で、キーが 8 個までは名前の配列と値の配列、それより多ければ中の `Map` に持つ：キーでの読み書きと `delete`、`in`、`for...in`、`Object.keys`・`values`・`entries`・`fromEntries`・`assign`・`hasOwn` が使え、JavaScript と同じく整数のキーが先に並ぶ。ないキーを読むと、プログラムがそれを調べている所（`r[k] === undefined`、`r[k] ?? x`、`if (r[k])`、`r[k]` で始めて後で調べる変数）では `undefined` になり、ほかの所（TypeScript の型に `undefined` がない所）ではトラップする。配列の範囲外の要素も同じ。`Partial`・`Required`・`Pick`・`Omit`・`NonNullable`・`keyof T`・`T[K]` も済。`JSON.parse` と `JSON.stringify` は `library.ts` にあり、エラーの文面は V8 と同じ。`JSON.stringify` は、伸びる 1 つの配列に書く（`json.rs`）。getter・`toJSON`・置き換えの関数・字下げが無いときは、クラスごとにコンパイル時に作った関数が書き、当てはまらない値に出会ったら `library.ts` の書き手がやり直す。10 進の文字列から数への変換は、Lemire の方法で 1 回の掛け算から決め、決まらないときだけ多倍長で比べる（`numstr.rs`）。`any` は `unknown` と同じ扱いで、プロパティの読み書き・メソッドと関数の呼び出し・`delete`・演算子・`for...of` を使える点が違う（`dynamic.rs`）。演算は値の種類を見て `library.ts` の関数がするので、型のある数の計算よりずっと遅い。メソッドは名前と引数の数ごとに関数 `$dm_<名前>_<数>` を作り、オブジェクトのクラス番号で分ける。名前でのプロパティの読み書きも同じ形の関数で、クラス番号からフィールドを直接読む。関数の呼び出しは 引数の数ごとの `$v_call_<数>` が、関数の型ごとに引数を合わせて呼ぶ。`any` の変数に入れるオブジェクトリテラルは、後からプロパティを足せるようにレコードになる（`this` を使うメソッドか getter・setter があるときは別）。ほかのオブジェクトに型にないプロパティを足したり、省略できないプロパティを消したりすると `TypeError`。`unknown` は、ほかの型が要る所にそのまま渡せる（`takes.rs`）：その型の値ならそのまま使い、`JSON.parse` が作ったレコードや配列なら、その型の新しいオブジェクトにする。だから `const p: Point = JSON.parse(s)` と書ける。合わない値はその場でトラップし、型にないフィールドは失われる。ジェネレータも済（`resume.rs`）：本体を、途中で抜けて次に呼ばれたとき続きから動けるクロージャにする。`yield` で局所変数と場所の番号をクロージャ自身に残し、次の呼び出しではその番号を見て、済んだ文を飛ばし、その場所を含む分岐・ループ・`case`・`catch` に入り直す。式の途中の `yield` は、先に式を文に分けておく。`next(x)`・`return`・`throw`・`yield*`・`finally`・オブジェクトリテラルとクラスのメソッドで使える。`Iterable<T>`・`Iterator<T>`・`[Symbol.iterator]()` も済で、`next()` を自分で書いたオブジェクトも `for...of`・スプレッド・分割代入で使える。`yield*` は、`next(x)` の値と `throw` を中のジェネレータへ渡さない。`case` の式の中の `yield` はまだ。戻り値の型が `this` のメソッドも済。`async` 関数・`await`・`Promise`・タイマーも済（`resume.rs`・`promises.rs`）：ジェネレータと同じ、途中で抜けられるクロージャを使い、`await` で待つ相手が決まるとジョブとして続きを呼ぶ。`Promise`・ジョブの列・タイマーは `library.ts` に書いてあり、ジョブが走る順は Node と同じ。`_start` の最後に、ジョブとタイマーがなくなるまで回す（待つ間は WASI の `poll_oneoff` で眠る）。トップレベルの `await` は、その場で相手が決まるまでジョブを回す。`Promise.all` の型は、要素の型がそろっていれば配列、違えばタプルになる。`async function*` と `for await` も済。失敗したまま誰も受け取らない Promise は、Node と同じくプログラムを終わらせる。`then` を持つだけの自作のオブジェクトは Promise として扱わない。`await` の無い async 関数は、中断のためのクロージャを作らず、Promise をその場で決める。`await` は 1 回 35〜50 ns ほどで、Node の 2 倍ほどかかる。クラスのフィールドは、初期値があれば型を省ける。`import` と `export` も済：読み込むファイルを JS が実行する順（import される側が先）に並べ、1 つのプログラムにまとめる。ほかのファイルで別の意味を持つトップレベルの名前だけを付け替える。名前付き・既定・`* as`・再 export・循環・`import type` が使える。読み込めるのは `./` か `../` のファイルだけで、パッケージはまだ構文の書き換え（`desugar.rs`）で済むものは、コンパイルの前に簡単な構文へ直す：分割代入、引数の既定値、`constructor(private x: T)`、関数の中の関数宣言（最初に使う文の直前で作る）、`static` メンバー、`enum`（メンバーは定数になる）。`static` の getter・setter はまだ。タプルは、フィールド `0`・`1`… を持つオブジェクト型。クラスの getter・setter も済。戻り値の型は省ける：本体から決める（自分の戻り値の型が分からないと決まらない関数だけは書く）。残余引数と引数のスプレッドも済。`Error` に `name` と `toString()` があり、`TypeError`・`RangeError`・`SyntaxError`・`ReferenceError` も使える。`unknown` と `object` も済：実行時に、値の種類・名前・フィールドを答える関数がある（`views.rs`）。オブジェクト・配列・`Map`・`Set` の `console.log` は、これを使って `library.ts` に書いてあり、改行の位置まで Node と同じ。違うのは 3 点：フィールドはリテラルでなく型の順に並ぶ、値が `undefined` の省略可能なフィールドは出ない、エラーのスタックは出ない |
| 6 | 型の無い部分を QuickJS と混ぜる | 混ぜずに、プログラム全体を QuickJS に回す形にした。`any` の値は greent-tsc の中で扱えるので、2 つのエンジンで値を行き来させる必要が薄れた。環境変数 `GREENT_QUICKJS` に `qjs.wasm` を指定しておくと、コンパイルできないプログラムは、理由を標準エラーに出してから QuickJS で動く（ずっと遅い）。指定しなければ、エラーで終わる |
| 7 | `greent app.ts` で動かす | 済。`.ts`・`.mts`・`.js`・`.mjs`・`.cjs` は greent の中で wasm にしてから動かす（`src/typed_ts.rs`）。できた wasm は、ソースと import したファイルのハッシュを付けて greent のキャッシュに置き、どれも変わっていなければ使う（コンパイルエラーも同じ）。2 回目からの起動は、1 行のプログラムで 16 ms（Node 190 ms） |
| 8 | マルチスレッド（shared struct・Worker・Atomics） | 途中。`go` で、関数を別のスレッドで動かせる。オブジェクトは共有する。`node:worker_threads` の `Worker` も動く |
| 9 | 型の無い JS: プログラム全体で型を推論する | 途中。`.js`・`.mjs`・`.cjs` のファイルは、書かれていない型を構文木に書き足してから、TypeScript と同じようにコンパイルする（`untyped.rs`）。型は、変数・引数・戻り値・フィールドごとに、入りうる値をすべての JavaScript のファイルの代入と呼び出しから不動点まで集めて決める（`infer.rs`）。1 種類（数・文字列・真偽値・1 つのクラスのインスタンス）に決まればその型、決まらなければ `any` になる。ライブラリに渡した関数の引数は `any`。`any` の値への `.x = v` は、`x` を持つ全クラスのフィールドに `v` が入ったものと数える。コンストラクタが必ず先に設定しないフィールドには `undefined` も入ると数える。型の合わない演算・引数の数の違い・配列の範囲外の読み書きは、コンパイルエラーでなく実行時に JavaScript のとおりに動く。`fib(27)` は 0.3 ms（Node は 1.1 ms）。配列は、作る場所（リテラル・`new Array`・`map`）ごとに、入る要素を集めて型を決める。JavaScript では範囲外を読むと `undefined` になるため、数の要素は「数か `undefined`」の型 `Ty::Opt` で持つ。箱に入れず f64 のままで、`undefined` は決まった 1 つの NaN で表す（`opt.rs`）。どこからでも触れる配列には、`any` への代入の値もすべて入ると数える。30 万までのふるいは 2.2 ms（Node は 1.7 ms）、200×200 の行列積は 19 ms（6.9 ms）、30 万個のクイックソートは 38 ms（26 ms）。オブジェクトリテラルは、書いた場所ごとに名前のないクラスとして扱い、同じ所で出会うリテラルは、プロパティの名前と順番が同じなら 1 つにまとめる。プロパティの追加・`delete`・計算したキーでの読み書きがあるものは辞書とみて、キーが文字列の表（`Record<string, any>`）にする。形の違うオブジェクトが出会う所は、8 種類まではその union になる。プロパティを読むときは、どの形かを順に見て、その形のフィールドを読む。無い形なら `undefined`。メソッドは値としても読め、いつも元の `this` を持つ(読むたびに新しい関数になる)。型の分からない値の `for...of` は、反復子から 1 つずつ取り出す。`reduce` の積算値には、最初の値と関数の結果を合わせた型が付く。`{ ...a, x: 1 }` は、`a` の形が分かればプロパティの並びも決まるので、同じように型が付く。分割代入のパターンには、入ってくる値の型からプロパティごとの型を付ける。`{ x, y }` を 100 万回作って足す計算は 1.7 ms（Node は 1.8 ms）。推論は、全ファイルの名前を 1 つにまとめたあとで行う（`modules.rs`）ので、import や export があっても変わらない。自分で書いた TypeScript のファイルも混ざるプログラムでは、そちらで何が代入されるかを見ないので、フィールドと、TypeScript 側が名前で使う関数の引数は `any` になる。クラスのインスタンスに、クラスの中にない名前のプロパティを足すと TypeError になる。関数に `prototype` でメソッドを足す書き方（継承・静的メンバーを含む）は、ファイルの一番上の階層にあるものを、推論の前にクラスへ書き換える（`prototypes.rs`）。関数や条件の中で足すもの、メソッド以外の値を足すものは、コンパイルエラーになる。`arguments` は残余引数に書き換えるので、引数への代入は `arguments` に映らない。`Math.max` や `parseInt` を値として使うと、それを呼ぶ関数になる。`Object.getOwnPropertyNames` は `Object.keys` と同じものを返す。`Object.freeze`・`seal`・`preventExtensions` は引数を型ごとそのまま返すので、凍結したオブジェクトもほかと同じ速さで読める。`Proxy`・`Object.create`・`Object.defineProperty`・`Object.getOwnPropertyDescriptor`・`Object.getPrototypeOf`・`Reflect` も使える（`reflect.rs`・`reflect.ts`）。そのためのコードは、使うプログラムにだけ入る。親クラスから受け継いだ static フィールドに子クラスを通して代入すると、子クラスは自分のフィールドを持つ（`class_values.rs`）。`Proxy` と、`Object.create(p)` で作ったものは、ライブラリのクラスのオブジェクトで、型は `any` になる。関数の `Proxy` で使えるトラップは `apply` だけで、表示もただの関数と同じ。配列の `Proxy` では、読み書きのトラップがあると、`push` 以外の配列を変えるメソッドは TypeError になる。トラップにシンボルのキーは渡らない。`Object.create(A.prototype)` は、コンパイルエラーになる。クラスの中の `Object.defineProperty(this, "x", { value })` はフィールドになり、`enumerable` でなければ表示や `Object.keys` に出ない（`prototypes.rs`）。クラスのインスタンスへの getter と setter の定義はエラーになり、`writable: false` は見ない。`Object.getPrototypeOf` は、クラスそのものを渡すと TypeError になり、`Object.create(null)` で作ったものには `null` でなく普通のオブジェクトのプロトタイプを返す。`===` で比べる `A.prototype` も使える。`Object.isFrozen` などは凍結したかどうかを答えるが、凍結したオブジェクトへの代入は止まらず、値が変わる。関数やブロックの中で宣言したクラスと型は、まわりの関数の変数を使わなければ、ファイルの一番上に移す（`nested.rs`、TypeScript も同じ）。使うクラスは、その関数がファイル全体を包む `(function () { ... })()` のときだけ、関数をほどいて動かす。`require` と `module.exports` は、`import` と `export` に書き換える（`commonjs.rs`）。ファイルの文は、最初に `require` された所で動く。関数や条件の中で `require` され、文が何かをするファイルは、そこに来たときに動く（`lazy.rs`）。export する名前が分からないファイルや、`exports` を値として使うファイルでは、export を 1 つのオブジェクトにする（`exports.rs`、名前で読むより遅い）。パッケージは、`package.json` の `main` と `exports` を見て `node_modules` から探す（`packages.rs`）。JSON のファイルも `require` できる。コンパイル時に分からない名前の `require` は、実行時に例外になる。JavaScript のコンストラクタは、ほかのオブジェクトを返してもよい。ただし、そのクラスを継承するクラスがあるとエラーになる（`makers.rs`）。クラスのメソッドでない関数の `this` は、呼ぶ側が渡す（`this.rs`）。`f.call(t)`・`f.apply(t, xs)`・`f.bind(t)`・`o.f = f; o.f()`・`xs.forEach(f, t)` が使える。オブジェクトリテラルのメソッドは、値として読まれたり、ほかのオブジェクトへ写されたりしうるときだけ、同じやり方に変わる（そうでなければ、自分のオブジェクトを知っているので速い）。`this` なしで呼ぶと、いつも strict モードと同じく `undefined`。クラスは値としても使える（`class_values.rs`）。値になったクラスは、インスタンスを作る関数で、その番号からどのクラスかが分かる。`new C()`・`x instanceof C`・`x.constructor`・`C.kind`・クラス式が動く。値を `new` なしで呼んでもエラーにならない点は、まだ違う。クラスを引数に取って継承する関数（mixin、`const M = (B) => class extends B { ... }`）は、コンパイル時に `M(A)` ごとに 1 つのクラスになる（`mixins.rs`）。呼ぶファイルの一番上の階層にあり、コンパイル時に分かるクラスだけを渡して呼ぶものに限る。`A.prototype.m.call(x)` のように値として読んだ `A.prototype.m` は、メソッドと同じ本体を持つ関数になる（`super` や private メンバーを使うメソッドは除く）。サブクラスにしかないフィールドも、メソッドから読める。`const e = new Error("x"); e.code = 1` のように、作ったエラーや受け止めたエラーに値を入れるプログラムでは、`Error` がその名前のフィールドを持つ。JavaScript の関数の中のクラスは、関数の変数を使える。インスタンスが変数を隠しフィールドとして受け取り、書き換わる変数は共有のオブジェクトに入る（`captures.rs`）。値として返すクラスは、変数を渡しておいた関数になる。同じクラスを関数の 2 回の呼び出しで作っても、`instanceof` は 2 つを区別しない。クラスの `static { ... }` は、その場所で動く文になる。クラスは `Map` と `Set` も継承できる（キーと値の型は `any`）。元のメソッドと引数の数が違う上書きと、`Array` の継承は、コンパイルエラーになる。`Symbol()` は値としても、プロパティの名前としても使える（`symbols.rs`）。ファイルの一番外側の `const k = Symbol()` は、名前がコンパイル時に決まるので、`x[k]` は `x.k` と同じ速さになる。`console.log` はシンボルのプロパティを出さず、`Symbol.iterator`・`Symbol.asyncIterator`・`Symbol.toPrimitive`・`Symbol.toStringTag` のほかに言語が使うシンボル（`Symbol.hasInstance` など）を定義するとエラーになる。演算子は、オブジェクトの `valueOf`・`toString`・`Symbol.toPrimitive` を使う（`primitives.rs`）。そのためのコードは、どれかを定義したプログラムにだけ入る。`f.count = 1` のような関数のプロパティは、関数の隣の変数にする（`function_props.rs`。同じ名前のものがほかになく、関数のプロパティが `f.count` の形でしか使われないとき）。`p.extra = 1` のように外から足したフィールドは、クラスのフィールドにして、`undefined` の間は無いものとして見せる。どこかで `delete` されるフィールドも同じ。`this["visit" + n.type](n)` のように、クラスのメソッドの名前を計算で決めてもよい（static なメソッドはまだ）。配列・文字列・数のメソッドも、その名前が文字列かプロパティの名前としてプログラムのどこかに書いてあれば呼べる（`"sort"` は呼べて、`"so" + "rt"` は呼べない）。`error.stack` は、1 行目だけが Node と同じで、作られた場所は載らない。テンプレートの `raw` は、プログラムが `raw` というプロパティを読むときだけ持つ（`templates.rs`）。`WeakRef` は対象を手放さず、`FinalizationRegistry` は関数を呼ばない。BigInt は `bigint.ts` のクラスで、絶対値が 2^53 未満なら数のまま、それ以上なら 24 ビットずつの配列で持つ（`bigint.rs`、TypeScript も同じ）。そのためのコードは、BigInt を使うプログラムにだけ入る。JavaScript では型が `any` になり、BigInt を使うプログラムでは `any` どうしの `-` や `*` の結果も `any` になる。掛け算は桁数の 2 乗の時間がかかる。公開されているパッケージも、そのまま動くものがある。`moment.js`（圧縮済みの 60 KB）は、書式・解析・計算・期間・言語の 20 項目で Node と同じ結果になる。1 つのインスタンスで差し替えたメソッド（`a.m = f`、`this[k] = f`）は、インスタンスの表に入り、クラスのメソッドが先にそれを見る（`own_methods.rs`）。計算した名前で差し替えられるのは、名前がオブジェクトのキーか文字列としてプログラムに出てくるメソッドだけ。`P.prototype` の別名やそこへ続けて入れる値は `protos.rs` が分け、言語の機能があるかどうかを調べる条件はコンパイル時に決める（`known.rs`、`by_name.rs`）。npm の 26 個のパッケージのうち acorn・js-yaml・marked・qs・validator など 25 個は、公開されたままで Node と同じ結果になる（immer はまだコンパイルできない）。別の 51 個（yaml・semver・date-fns・rxjs・ramda・handlebars・micromatch・tslib など）では 47 個が同じになる。webpack が 1 つにまとめたファイルは、元のモジュールに分けてから読む（`bundles.rs`）。残る理由は、関数の変数を使うクラスをその関数の中で作ること（argparse・immutable）、実行時に作るクラスのプロトタイプを差し替えること（http-errors）、`new Function`（ejs）などである。クラスを作る関数が 1 度だけ呼ばれ、その中で自分の名前も使うもの（big.js の `_Big_`、decimal.js の `clone`）は、呼ばれる場所に中身を展開する（`factories.rs`）。もう一度呼ぶと例外を投げる。`Object.create(P.prototype)` はコンストラクタを通らないインスタンスを作る（`reflect.rs`）。配列に付けた名前つきのプロパティは、配列をキーにした表に入る（`grown.rs`）。0 より小さい添え字の要素と、正規表現・`Map`・`Set`・`Date`・`Promise` のプロパティも同じ。`Object.setPrototypeOf` は、オブジェクトと関数にも使える。関数の `prototype` を渡してもよい（`set_protos.rs`。使うプログラムだけに、プロトタイプのフィールドとそこを探すコードが入る）。これで chalk が動き、lodash の 1 メソッドずつのモジュール（`lodash/chunk` など）は 101 個のうち 99 個が Node と同じ結果になる（残りは `Function(text)` を使う `template` と、配列のメソッドを計算した名前で取り出す `invoke`）。`A.prototype.m = f` の `f` が `this` に入れるものは、クラスのフィールドになる（`protos.rs`）。`P.prototype[k] = f` のように実行時に決まる名前のメソッドは、クラスごとの表に入り、インスタンスの表に無い名前をそこで探す。`new Function(text)` は、呼ばれると例外を投げる。`typeof x.map === "function"` のように見るだけの組み込みメソッドは、`x` が `any` でも見つかる。読まれる名前ごとに、`this` の同じ名前のメソッドを呼ぶ関数を 1 つ作り、それを返す（`modules.rs` の `MethodNames`）。 |
| 10 | 推論が外れる所にガードと戻り道を置く（整数版と同じ形） | 今の推論には要らない。プログラム全体を見て決めるので外れることがなく、決まらない所は `any` になる。実行時の情報で型を決めるとき（11）に、改めて考える |
| 11 | greent の中で実行時にコンパイルする（JIT）。9 と 10 で届かない分を測ってから | |

9〜11 は型の書いていない JS のため。型を推論できれば、型付きの TypeScript と同じ経路でコンパイルできる。推論が外れる所は、整数版と同じく確かめてから戻る。

## マルチスレッドの型とヒープ（2026-12-23、実験）

マイルストーン 8 に進む前に、スレッドの間で渡すオブジェクトをどう表すかを決めるため、greent-tsc が出した wat を書き換えて測った。コンパイラはまだスレッドを使うコードを出さない。

Richards 1 回の時間（µs、Apple M5 Pro、交互に 5 回の中央値）。8 スレッドの列は、8 本がそれぞれ別の Richards を回したときの、1 本あたりの時間。負荷平均が 14〜18 の状態で測ったので、絶対値は上の表より遅い。列や行どうしの比較に使う。

| | 1 スレッド | 8 スレッド |
| --- | ---: | ---: |
| いまの出力（自分のメモリ、スレッドなし） | 35.0 | |
| shared なメモリを import、GC ヒープはスレッドごと | 35.1 | 37.8 |
| 共有 GC ヒープ、型は shared でない | 47.9 | 54.4 |
| 共有 GC ヒープ、型はすべて shared | 45.5 | 56.1 |
| 共有 GC ヒープ、型は shared でない、`GREENT_EPOCH=false` | 34.4 | |

- shared な型そのものに、測れる遅さは無い。遅くなるのは共有 GC ヒープを使うとき
- 原因は、回収のために全スレッドを止める場所（[17](17-shared-everything-threads.md) の段階 2b）。関数の入口とループの先頭にあり、生きている参照をそのたびにスタックへ書いて読み直す。`GREENT_EPOCH=false` でこの場所を無くすと、差が消える。プリエンプションと回収もなくなるので、直し方にはならない
- 同じ日のうちに、この書き込みと読み直しを、回収のときだけ通るブロックへ移した（`wasmtime-cold-safepoints.patch`、[17](17-shared-everything-threads.md)）。型がすべて shared のとき、1 スレッドは 40.5 → 31.8 µs、8 スレッドは 45.3 → 34.5 µs になり、スレッドごとのヒープ（30.5 µs）との差は 1 スレッドで約 4%
- 1,000 スレッドの起動から終了までは、共有ヒープで 30 ms、スレッドごとのヒープで 55 ms。スレッドごとに 4 GiB を予約して解放する分が無くなる

`tests/tsc` の 14 本の出力をすべて shared な型に書き換えても、Node と同じ結果になった。クロージャの struct は、関数への参照を持つと shared にできない（関数も shared にする必要があり、shared な関数は shared でない global・import・データセグメントを使えない）。関数の番号を持たせて `call_indirect` で呼べばよい。メインスレッドの作ったクロージャを 8 スレッドが 100 万回ずつ呼び、例外を投げて捕まえ、回収も起きるプログラムも、正しい答えになった。

スレッドの間でオブジェクトを取り合うプログラムは、まだ測っていない。

## スレッド: `greent:threads` の `go`（2026-12-24）

```ts
import { go } from "greent:threads";
const results = await Promise.all([30, 31, 32].map((n) => go(() => fib(n))));
```

`go(f)` は `f` を自分専用の green thread で動かし、結果の Promise を返す。`f` が使うオブジェクトはコピーしない。どのスレッドも同じものを見る。`qjs:tasks` の `go`（[15](15-typescript-workers.md)）は引数をコピーし、export した関数だけを受け取るので、別の名前のモジュールにした。

- `go` を使うプログラムだけ、最後に WAT を書き換える（`threads.rs`）。GC の型をすべて shared にし、共有メモリと `thread-spawn` を import する。使わないプログラムの出力は変わらない。
- プログラムのトップレベルの変数は、全スレッドで共有する。ジョブやタイマーのようなライブラリの状態は、スレッドごとに作る。出力バッファと作業用のメモリも、スレッドごとに 8 KiB ずつ持つ。
- 終わったスレッドは、結果を渡すジョブを元のスレッドの受信箱に入れて起こす。Promise は、どのスレッドからでも待てるし、解決もできる。待っている側の続きは、待ったスレッドで動く。状態は、Promise を作ったスレッドの鍵で守る（最初から値を持つものには要らない）。スレッドは、`go` に渡した関数が終わるまで残る。
- `node:fs` などのモジュールが使うメモリは 1 つなので、使えるのは同時に 1 スレッドだけ。

Apple M5 Pro（高性能コア 6 個）で、それぞれ 3 回測った。

| | 1 本ずつ 6 回 | `go` で 6 本 | 倍率 |
| --- | ---: | ---: | ---: |
| `fib(35)` | 100〜115 ms | 19.3〜20.5 ms | 4.9〜5.8 |
| 小さいオブジェクトを 500 万個作る | 123〜128 ms | 19.4〜21.1 ms | 6.1〜6.4 |

- `go(() => 1)` を 1,000 本起こして全部待つと 2.6〜3.1 ms。
- `go` を使うプログラムは、1 スレッドだけで動く部分も遅くなる。`fib(35)` は 13.7 から 15.5 ms、オブジェクトを作る方は 16 から 19 ms になった（Node は 45.5 ms と 20.5 ms）。GC が全スレッドを止める場所のため。

### `Mutex` と `Channel`

2 つのスレッドが同時に `count++` や `Map` への書き込みをすると、値が壊れることがある。配列の終わりより後への `out[i] = v` と `push` も同じで、書いた値が消えることがある（長さを決めた配列の別々の要素に書くのは安全）。そのために `greent:threads` には次の 2 つがある。

```ts
const m = new Mutex();
m.run(() => { count++; });
const ch = new Channel<number>(8);
await ch.send(1);
for await (const v of ch) console.log(v);
```

- `Mutex` の `lock()` は、取れるまでその green thread を止める。空いているかどうかは GC の配列のアトミック命令で調べ、待つときだけ線形メモリの語（64 個を使い回す）で待つ。眠る前に、空くかどうかを 40 回見る。たいていの持ち主は、眠って起きるより短い時間で手放す。
- `m.run(f)` の `f` が `await` したあとの部分は、ロックの外で動く。
- `Map` がオブジェクトを探すための番号は、そのオブジェクトが初めてキーになるときに付く。複数のスレッドが同時にそうすると、アトミック命令で最初の 1 つの番号だけが残り、全員がそれを使う。`Symbol.for` は、どのスレッドにも同じシンボルを返す（表を共有し、ロックで守る）。
- すべてのスレッドがチャネル・ロック・`Atomics.notify` を待って止まると（デッドロック）、`Error: deadlock: all threads wait` を出してコード 1 で終わる。期限なしで待つスレッドを数え、起こす側がその数から外す。全員が数に入っていれば、起こせるスレッドは残っていない。`Worker` を使うプログラムは調べない。メッセージを待つ Worker は、Node でもプログラムを終わらせないため。
- `Channel` の `send` と `recv` は Promise を返す。値はコピーしない。2 つのスレッドの間の往復は 1.1〜1.6 µs。
- async 関数の `finally` は、起きた例外をオブジェクトに入れておく。shared の struct は `exnref` を持てないので、スレッドを使うプログラムでは、投げられた値そのものを持って投げ直す。
- greent では、共有の `i31` に `ref.test (shared eq)` をすると誤って 0 になる。そのため、真偽値の `===` は別に比べる。

### `Atomics`

- `Int32Array` への `Atomics` の操作は、GC の配列のアトミック命令になる。`SharedArrayBuffer` は `ArrayBuffer` と同じ中身で、どちらもスレッド間で共有できる。
- ほかの整数の配列と、別の大きさの要素で使ったバッファの view には、使える命令がない。バッファの中身が 4 バイトの要素なら、その語への `cmpxchg` を繰り返す。そうでなければ、ロックを取って読み書きする（1 回 約 19 ns）。このときのバッファへの普通の書き込みとは、アトミックにならない。
- `BigInt64Array` と `BigUint64Array` は、要素を 2 つの語としてバッファに置く（`big_array.ts`）。読むたびに BigInt を作るので、数の配列より遅い。`Atomics` は、いつもロックを取る。
- そのようなバッファを作らないプログラムでは、`Int32Array` の操作に、その処理の呼び出しを入れない。入れると、ループで値を退避するので、1.4 ns の操作が 3 ns になる。
- `Atomics.wait` は、待っているスレッドの一覧に自分を入れて、自分のメモリの語で待つ。`Atomics.notify` は、一覧の古い順に、指定された数だけ起こす。`Atomics.waitAsync` も同じ一覧に入り、Promise は待ち始めたスレッドで決まる。Node と同じく、残りがこれだけになると、プログラムは待たずに終わる。`go` を使うプログラムでは、スレッドはそれを待つ。

### `Worker`

- `new Worker(new URL("./w.ts", import.meta.url), { workerData })` のファイルは、コンパイル時に決まる。相対パスの文字列と、自分自身（`import.meta.url`、`import.meta.filename`、`__filename`）でもよい。
- worker のファイルと、それが import するファイルは、別の名前でもう一度プログラムに入る（`modules.rs`、名前に `$w`）。トップレベルの文は 1 つの関数（`$worker_0`）になり、新しいスレッドがそれを呼ぶ。変数は共有しない global なので、スレッドごとに別になる。
- メッセージは `structuredClone` で写して、相手のスレッドのキューに入れる。`SharedArrayBuffer` は写さずに共有する。
- 何も捕まえなかった例外は `error` になり、そのスレッドだけが終わる。`process.exit()` も同じ。`terminate()` は、相手が次のジョブに移るか待つときに効くので、計算を続けている worker は止まらない。
- M5 Pro で、起動から終了まで 1 つ 6〜10 µs（Node は 20 ms）、メッセージの往復は 1.3〜2.2 µs（Node は 7.8 µs）。

まだないもの:

- `Worker` のファイルの中での `greent:threads`、`eval`、`stdout` などのオプション。

## 残り

Richards は 42 µs で、Node（43.3 µs）に並んだ（#186）。差の大半は数の型ではなかった。プロファイルでは、GC オブジェクトのフィールドを読むたびに、GC ヒープの範囲チェックとヒープの先頭番地の読み直しが付いていた。greent は例外を使うモジュールのために、GC ヒープを 1 MiB の移動するものにしていたからだ。いまは GC の型を自分で定義するモジュールだけ、Wasmtime の既定（4 GiB の予約、32 MiB のガード、移動なし）にし、インライン化もする。

次のプロファイルでは、`TaskControlBlock.run` の約 2 割が、`state` フィールドの f64 を i32 に変える命令と範囲の確認だった。`state` はビット演算にしか使わない。そこで、定数とビット演算の結果と i32 のフィールドしか入らない `number` のフィールドを i32 で持つようにした。ほかの値を入れる所が 1 つでもあれば、次のコンパイルで f64 に戻す（整数版の関数と同じ、やり直しのコンパイル）。i32 のフィールドどうしの `+` などは、整数版の関数の中でなければ f64 で計算するので、int32 を超えても JS と同じ結果になる。Richards は 42 µs から 34.6 µs になり、Bun（40 µs）より速い。

`id` や `priority` のフィールドは、コンストラクタの引数を入れるので f64 のままだった。そこで、メソッドとコンストラクタの `number` の引数も、どの呼び出しも int32 を渡し、中で int32 以外を代入しないうちは i32 にした。上書きするメソッドは、最初に宣言したクラスのメソッドと同じ型の引数を持つ。Richards は 30.6 µs になった。残る f64 のフィールドは、`count++` のような数え上げで、int32 を超えうるもの。

次は、プロファイルで次に大きいものから詰める。GC の型を定義するモジュールがスレッドを作ると、スレッドごとに 4 GiB の予約と解放が起きるので、マルチスレッドに進むときに見直す。
