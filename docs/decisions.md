# 決めたこと

greent の方針として決めたことを、新しいものから書く。理由と、詳しい記録の場所も残す。

## 2026-12-23 greent-tsc は、スレッドを使うプログラムのオブジェクトをすべて shared にする

- **決めたこと**: スレッドを使う TypeScript のプログラムは、すべての struct と array を shared な型にし、共有 GC ヒープで動かす。スレッドを使わないプログラムの出力は、今までどおり shared でない型にする
- **理由**: shared な型そのものに、測れる遅さは無かった。すべて shared にすれば、渡せるオブジェクトと渡せないオブジェクトの区別も、渡すときの変換も要らない
- **失うもの**: 共有 GC ヒープを使うと、Richards は 1 スレッドで 3 割ほど遅い。回収のためにスレッドを止める場所で、参照をスタックに書いて読み直すため。この分は別に減らす（同じ日のうちに約 4% まで減った。`wasmtime-cold-safepoints.patch`、docs/17）
- **記録**: [19](19-typescript-compiler.md)

## 2026-12-18 LLVM 入りのビルドは、2 回目の実行から LLVM のコードを使う

- **決めたこと**: `--features llvm` でビルドした greent は、1 回目を Cranelift で動かし、その後に LLVM でコンパイルしてキャッシュに置き、次の実行から使う。`GREENT_TIER=false` で切れる。LLVM なしのビルドは今までどおり Cranelift だけ。2026-12-08 の「LLVM はオプトイン」を、LLVM 入りのビルドについて変える
- **理由**: QuickJS と zstd の時間が 7〜17% 縮み、遅くなる種目は無かった。Cranelift との差は多くの関数に散らばっていて、Cranelift を 1 か所直しても埋まらない
- **失うもの**: LLVM のコードは、Cranelift ほど検証されておらず、NaN のビット列が仕様と違うことがある。信頼できないモジュールでは切る
- **記録**: [12](12-llvm-backend.md)

## 2026-12-15 コンパイル済みのコードは greent 自身がキャッシュする

- **決めたこと**: Wasmtime のキャッシュはやめ、書き換える前の Wasm を鍵にした greent のキャッシュを使う。当たったら書き換えとコンパイルを飛ばし、コードをファイルから mmap で読む。512 MiB を超えたら、使ってから時間が経ったものから消す
- **理由**: Wasmtime のキャッシュは書き換えた後の Wasm が鍵なので、起動のたびに書き換えが走り、読み込みでも展開に時間を使っていた。2.7 MB の Go のモジュールで、greent は 56 ms、Wasmtime の CLI は 21 ms だった。変更後は 16.5 ms
- **記録**: #187

## 2026-12-15 GC の型を定義するモジュールは、GC ヒープとインライン化を Wasmtime の既定に寄せる

- **決めたこと**: struct や array の型を自分で定義するモジュールは、GC ヒープを Wasmtime の既定（4 GiB の予約、ガードあり、移動なし）にし、Cranelift のインライン化もする。ほかのモジュールは今までどおり
- **理由**: greent-tsc の Richards で、フィールドを読むたびに GC ヒープの範囲チェックが付いていた。変更で 84〜91 µs から 42 µs になり、Node（43.3 µs）に並んだ。小さい GC ヒープは、例外を使うモジュール（Ayu）がスレッドごとに 4 GiB を予約しないためのものなので、そちらには残す
- **記録**: [19](19-typescript-compiler.md)、#186

## 2026-12-14 型の無い JS も同じコンパイラで速くする

- **決めたこと**: greent-tsc のマイルストーンに、型の無い JS のための 3 段を足す。プログラム全体で型を推論する、推論が外れる所にガードと戻り道を置く、それでも届かない分を測ってから greent の中で実行時にコンパイルする（JIT）
- **理由**: 型の書いていない JS は、型付きの TypeScript の経路だけでは速くならない。推論できた型を使えば同じ経路でコンパイルできる
- **記録**: [19](19-typescript-compiler.md)

## 2026-12-14 TypeScript のコンパイラを自分で作る（greent-tsc）

- **決めたこと**: 型付き TypeScript を WasmGC の wasm に前もってコンパイルするコンパイラを、Rust と swc で作る
- **理由**: 手書きの wasm で Richards が Node・Bun に届くことを確かめた。既存のツールは、Node が要る（js2）、止まっている（Wasmnizer-ts）、wasm を出さない（Static Hermes）
- **記録**: [19](19-typescript-compiler.md)

## 2026-12-13 全ての使い方で最速を目指す

- **決めたこと**: wasm の計算、JS 1 スレッド、スレッド間の調整、I/O のそれぞれで比べる相手を決め、差が一番大きい使い方から詰める
- **比べる相手**: wasm の計算は本家 Wasmtime・Wasmer・WAMR・V8。JS 1 スレッドは Node・Bun。スレッド間の調整は Go。I/O は Go の net/http・Bun

## 2026-12-13 JS エンジンは QuickJS と NightMonkey の二本立てにする

- **決めたこと**: 大量の軽いスレッドは QuickJS、1 本の計算が重いものは NightMonkey（SpiderMonkey を実行中に wasm にする）を使う
- **理由**: 1 本あたり QuickJS の Worker は約 145 KB・35 µs、NightMonkey は約 11.7 MB・約 0.9 ms。速さは NightMonkey が Octane で QuickJS の 2.3〜16 倍。V8 を組み込む案は、wasm の中で動かす greent の作りを捨てるので採らない
- **記録**: [18](18-javascript-compiled-at-run-time.md)

## 2026-12-09 component はインスタンスを並べて並列にする

- **決めたこと**: `greent serve` は、リクエストごとに component のインスタンスを作り、greent の M:N で全コアに散らす
- **理由**: Component Model の仕様は、1 インスタンスの中を協調スレッドだけにしていて、並列は独立したインスタンスを別のスレッドで動かす想定。採らなかった案は、協調スレッドを greent で動かす（1 コアのまま）と、shared-everything-threads を先回りする（コンパイラが対応していない）
- **記録**: [16](16-embedding.md)

## 2026-12-08 コンパイラの既定は Cranelift、仕様は全部満たす

- **決めたこと**: 既定は Cranelift。LLVM（`GREENT_LLVM=true`）は、信頼できるコード向けのオプトインと、Cranelift の差を見つける答え合わせに残す。速さを保ったまま wasm と WASI の仕様を全部満たす。新しい仕様を使うモジュールだけ別の経路にし、今の速い経路の機械語は変えない
- **理由**: Cranelift は本家の fuzzing と検証で安全を担保できる。LLVM の経路は SIMD・GC・例外・末尾呼び出しなどを扱えない
- **順番**: greent の経路で wast を流す仕組み → multi-memory → WASI 0.2 と 0.3 → memory64。memory64 は使う人が少なく、範囲チェックが毎回要って遅いので最後にした
- **記録**: [12](12-llvm-backend.md)

## 2026-12-08 Ayu の性能を優先する

- **決めたこと**: 性能の作業は、Ayu のモジュールが greent で速く走ることを先にやる
- **理由**: Ayu は greent を既定の実行環境にする。TypeScript を最終的に QuickJS で動かすかは、この時点で決まっていなかった

## 2026-12-06 Ayu には greent をライブラリとして組み込む

- **決めたこと**: `ayu` コマンドに greent をライブラリとして組み込み、`ayu run` が greent の M:N で動く。配布は、コンパイル済みの wasm と greent の実行部分を 1 ファイルに詰める。ネイティブコードは生成しない
- **理由**: Ayu の spawn・channel・join は `atomic.wait` と `notify` で作られていて、greent の M:N がそのまま効く。capability・データ競合の保証・記録と再生は wasm に乗っている
- **記録**: [16](16-embedding.md)

## 2026-12-02 最終目標は TypeScript のマルチスレッド

- **決めたこと**: greent で実現したいのは、TypeScript のコードを複数コアで並列に動かすこと。wasi-threads の M:N ランタイムはそのための手段。先に greent の性能を上げ、その後で TypeScript と WASI の実装に入る
- **進め方**: 研究用なので、上流に入りにくい・パッチが大きい・作りが変わることを理由に案を落とさない。性能が一番出る案を選ぶ。ただし unsafe の前提は設計で示し、テストで確かめる
