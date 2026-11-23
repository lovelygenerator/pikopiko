# pikopiko-ffi

pikopiko のイベント列バイナリ（`pikopiko build` で作る）を、C のゲームエンジン・アプリから鳴らすための
C の口。静的ライブラリ（`libpikopiko_ffi.a`）と共有ライブラリ（`cdylib`）にして、ヘッダー
`include/pikopiko.h` で使う。MML の翻訳は含めない（翻訳は CLI か Rust で済ませ、バイナリを渡す）。

```c
#include "pikopiko.h"

PikoSeq *seq = piko_seq_new(data, len, 48000, "");   // 音源の名前。空ならバイナリのヘッダーの番号で選ぶ
piko_seq_command(seq, "loop", 1, 0);
piko_seq_render(seq, out, frames);                    // 左右を交互に並べた float を frames フレーム書く
piko_seq_free(seq);
```

- 描き出し（`piko_seq_render`）は確保しないので、オーディオのコールバックから呼べる。1 つの `PikoSeq` は
  同時に 1 つのスレッドからだけ使う。
- 命令・通知の名前は WebAssembly の口（`pikopiko-wasm`）と同じ。効果音の割り込みはない。
- 誤りは `NULL`・`0` で返り、文は `piko_last_error`（スレッドごと、英語）。
- 組み立て：`cargo build -p pikopiko-ffi --release` で `target/release/` に `libpikopiko_ffi.a` と
  共有ライブラリができる。試験は `cargo test -p pikopiko-ffi`（C のコンパイラ `cc` があれば、
  `tests/smoke.c` をリンクして走らせる）。
- このクレートだけ `unsafe` を許している（C のポインターを受け取る境界のため。各所に理由を書いた）。
- PC（std）向け。マイコン向けの `no_std`・ヒープなしの版は別。
