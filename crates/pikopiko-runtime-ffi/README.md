# pikopiko-runtime-ffi

pikopiko のイベント列バイナリ（`pikopiko build` で作る）を、マイコンの C のプロジェクトから鳴らすための C の口。
`no_std`・ヒープなしで、状態は**呼ぶ側が渡したメモリ**に置く。静的ライブラリ（`libpikopiko_runtime_ffi.a`）と、
cbindgen で作ったヘッダー `include/pikopiko_runtime.h` で使う。MML の翻訳は含めない。

```c
#include "pikopiko_runtime.h"

static _Alignas(8) uint8_t mem[4096];          /* piko_rt_state_size() 以上、piko_rt_state_align() の倍数の番地 */
PikoRt *rt = NULL;
if (piko_rt_init(mem, sizeof mem, song, song_len, 22050, PIKO_RT_SYNTH_AUTO, &rt) != PIKO_RT_STATUS_OK) {
    /* 誤り：PikoRtStatus の値で分かる */
}
piko_rt_render_i16(rt, buf, 256);              /* 左右を交互に並べた int16_t を 256 フレーム */
```

- 曲のデータ（`song`）は複製しない。状態を使う間は持ち続ける（フラッシュに置いたままでよい）。
- どの関数も確保しない。誤りは `PikoRtStatus`（0 が成功、負が誤り）。
- 音源はクレートの機能で組み込む（`ay`・`buzzer` が既定。`sn76489`・`apu2a03`・`scc`・`dmg`・`fm4`・`pcm`・`sfx`）。状態の大きさは、
  組み込んだ音源のうち最大のもの。使わない音源を外すと小さくなる。
- `PIKO_RT_SYNTH_AUTO` は、バイナリの音源の割り当て表の名前か、ヘッダーの番号（AY・YM2149）で選ぶ。それ以外の音源の曲は、
  音源を指定する（効果音音源 `sfx` の曲は `PIKO_RT_SYNTH_SFX`。`AUTO` では選ばない）。
- トラックは 8 本まで（内蔵の音源のチャンネルはどれも 8 以下）。状態の大きさは PC（64 ビット）で既定の機能なら約 2.7KB、`sfx` のほかの全部の音源で約 3.6KB。
  効果音音源 `sfx`（`sfx` 機能）は 1 トラックあたり約 4.6KB と大きく、入れると状態は約 39KB になる（トラック 8 本分。既定では入れない）。
- 音源を組み合わせた曲（割り当て表に音源が 2 つ以上）と効果音の割り込みは、今は扱わない。
- 組み立て：`cargo build -p pikopiko-runtime-ffi --release --target thumbv6m-none-eabi --features sn76489`（例）。
  マイコンではパニックしたら止まる。
- ヘッダーを作り直す：このフォルダーで `cbindgen --config cbindgen.toml --output include/pikopiko_runtime.h`。
  試験（`cargo test -p pikopiko-runtime-ffi`）は、`cbindgen` があればヘッダーが新しいことを、C のコンパイラ `cc` があれば
  `tests/smoke.c` をリンクして走らせることを確かめる。
- PC（std）向けの C の口は `pikopiko-ffi`（ライブラリが確保する、命令は文字列）。
