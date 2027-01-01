/*
 * pikopiko_runtime.h - マイコン向けの pikopiko のランタイムの C の口（クレート `pikopiko-runtime-ffi`）。
 *
 * イベント列バイナリ（`pikopiko build` で作る）を、ヒープを使わずに鳴らす：
 *   1. 状態の大きさと揃えを問う（piko_rt_state_size・piko_rt_state_align）。
 *   2. その大きさのメモリ（静的な配列でよい）を piko_rt_init に渡す。
 *   3. 音の割り込みかコールバックから piko_rt_render_i16 か piko_rt_render_f32 を呼ぶ。
 *
 * 呼ぶ側の約束：
 *  - 曲のデータは複製しない。状態を使う間は（フラッシュか RAM に）持ち続ける。
 *  - 1 つの状態は、同時には 1 つのスレッド・割り込みからだけ使う。別の状態どうしは関係しない。
 *  - どの関数もメモリを確保しない。誤りは PikoRtStatus（0 が成功、負が誤り）で返す。
 */

#ifndef PIKOPIKO_RUNTIME_H
#define PIKOPIKO_RUNTIME_H

/* cbindgen が crates/pikopiko-runtime-ffi から作ったファイル。手で直さない。 */

#include <stdarg.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>

/*
 受け取る通知のビット（[`piko_rt_set_notify`]。組み合わせて渡す）。値はランタイムの `NoticeMask` と同じ（試験が見張る）。
 */
#define PIKO_RT_NOTIFY_MARKER 1

/*
 小節の頭。
 */
#define PIKO_RT_NOTIFY_BAR 2

/*
 拍の頭。
 */
#define PIKO_RT_NOTIFY_BEAT 4

/*
 ループで戻った。
 */
#define PIKO_RT_NOTIFY_LOOP 8

/*
 マーカーへ移った。
 */
#define PIKO_RT_NOTIFY_JUMP 16

/*
 曲が終わった。
 */
#define PIKO_RT_NOTIFY_FINISHED 32

/*
 移調の折り返し。
 */
#define PIKO_RT_NOTIFY_TRANSPOSE 128

/*
 関数の結果（0 が成功、負が誤り）。
 */
typedef enum PikoRtStatus {
  /*
   成功。
   */
  PIKO_RT_STATUS_OK = 0,
  /*
   ポインターが NULL。
   */
  PIKO_RT_STATUS_NULL_ARGUMENT = -1,
  /*
   渡したメモリが [`piko_rt_state_size`] より小さい。
   */
  PIKO_RT_STATUS_SMALL_MEMORY = -2,
  /*
   渡したメモリが [`piko_rt_state_align`] の倍数の番地でない。
   */
  PIKO_RT_STATUS_MISALIGNED = -3,
  /*
   バイナリが壊れている・形式が新しすぎる・トラックが多すぎる。
   */
  PIKO_RT_STATUS_BAD_BINARY = -4,
  /*
   バイナリの音源が分からない（`AUTO` でヘッダーが音源を決めていない、など）。
   */
  PIKO_RT_STATUS_UNKNOWN_SYNTH = -5,
  /*
   選んだ音源をこのライブラリに組み込んでいない（クレートの機能）。
   */
  PIKO_RT_STATUS_UNSUPPORTED_SYNTH = -6,
  /*
   音源を組み合わせた曲（割り当て表に音源が 2 つ以上）。今は扱わない。
   */
  PIKO_RT_STATUS_MULTI_SYNTH = -7,
  /*
   値が範囲の外（マーカーの番号など）。
   */
  PIKO_RT_STATUS_OUT_OF_RANGE = -8,
} PikoRtStatus;

/*
 通知の種類（[`PikoRtNotice::kind`]）。
 */
typedef enum PikoRtNoticeKind {
  /*
   マーカーを通った（`a` = マーカーの番号）。
   */
  PIKO_RT_NOTICE_KIND_MARKER = 0,
  /*
   小節の頭を通った（`a` = 小節の番号、0 から）。
   */
  PIKO_RT_NOTICE_KIND_BAR = 1,
  /*
   拍の頭を通った（`a` = 小節の番号、`b` = 小節の中の拍の番号）。
   */
  PIKO_RT_NOTICE_KIND_BEAT = 2,
  /*
   ループで戻った（`a` = 戻った回数の合計）。
   */
  PIKO_RT_NOTICE_KIND_LOOPED = 3,
  /*
   マーカーへ移った（`a` = マーカーの番号）。
   */
  PIKO_RT_NOTICE_KIND_JUMPED = 4,
  /*
   曲が終わった。
   */
  PIKO_RT_NOTICE_KIND_FINISHED = 5,
  /*
   移調で音域の外に出た音を折り返した（`a` = トラック）。
   */
  PIKO_RT_NOTICE_KIND_TRANSPOSED = 6,
} PikoRtNoticeKind;

/*
 鳴らす音源（[`piko_rt_init`] の `synth` に値を渡す）。
 */
typedef enum PikoRtSynth {
  /*
   バイナリから選ぶ：音源の割り当て表の名前か、ヘッダーの番号（1 = AY、2 = YM2149）。
   */
  PIKO_RT_SYNTH_AUTO = 0,
  /*
   AY-3-8912（既定のクロック 1,773,400Hz）。
   */
  PIKO_RT_SYNTH_AY = 1,
  /*
   YM2149（既定のクロック 2,000,000Hz）。
   */
  PIKO_RT_SYNTH_YM2149 = 2,
  /*
   圧電ブザー。
   */
  PIKO_RT_SYNTH_BUZZER = 3,
  /*
   TI SN76489。
   */
  PIKO_RT_SYNTH_SN76489 = 4,
  /*
   ファミコンの 2A03。
   */
  PIKO_RT_SYNTH_APU2A03 = 5,
  /*
   コナミの SCC。
   */
  PIKO_RT_SYNTH_SCC = 6,
  /*
   ゲームボーイ。
   */
  PIKO_RT_SYNTH_DMG = 7,
  /*
   4 オペレーター FM 音源。
   */
  PIKO_RT_SYNTH_FM4 = 8,
  /*
   録音を鳴らす 8 ビットの PCM 音源（録音の表はバイナリの中のものを使う）。
   */
  PIKO_RT_SYNTH_PCM = 9,
  /*
   効果音音源 sfx（`sfx` 機能）。`AUTO` では選ばないので、`#synth sfx` の曲はこれを指定する。状態の大きさは
   1 トラックあたり約 4.6KB で、組み込むと状態は約 39KB（トラック 8 本分。PC の 64 ビットで測った値）。
   */
  PIKO_RT_SYNTH_SFX = 10,
} PikoRtSynth;

/*
 マーカーへ移る時（[`piko_rt_jump_to_marker`] の `at` に値を渡す）。
 */
typedef enum PikoRtJumpAt {
  /*
   すぐ。
   */
  PIKO_RT_JUMP_AT_NOW = 0,
  /*
   次の拍の頭。
   */
  PIKO_RT_JUMP_AT_BEAT = 1,
  /*
   次の小節の頭。
   */
  PIKO_RT_JUMP_AT_BAR = 2,
  /*
   曲の終わり（ループで戻るところ）。
   */
  PIKO_RT_JUMP_AT_END = 3,
} PikoRtJumpAt;

/*
 再生の状態（中身は C から見えない）。呼ぶ側が渡したメモリの中に置く。
 */
typedef struct PikoRt PikoRt;

/*
 通知の 1 つ（[`piko_rt_poll_notice`]）。
 */
typedef struct PikoRtNotice {
  /*
   種類。
   */
  enum PikoRtNoticeKind kind;
  /*
   値（意味は種類ごと。[`PikoRtNoticeKind`]）。
   */
  uint32_t a;
  /*
   2 つ目の値（拍の番号。ほかの種類では 0）。
   */
  uint32_t b;
} PikoRtNotice;

#ifdef __cplusplus
extern "C" {
#endif // __cplusplus

/*
 状態に要るメモリのバイト数。[`piko_rt_init`] にはこれ以上の大きさのメモリを渡す。組み込んだ音源で変わる
 （ライブラリを組み立てるたびに同じ値）。
 */
size_t piko_rt_state_size(void);

/*
 状態のメモリの揃え（番地はこの倍数にする）。
 */
size_t piko_rt_state_align(void);

/*
 曲のバイナリ `data`（`len` バイト）を鳴らす状態を、メモリ `mem`（`mem_len` バイト）の中に作り、`out` に書く。

 `data` は複製しない：状態を使う間は、呼ぶ側が持ち続ける（フラッシュに置いたままでよい）。`synth` は鳴らす音源
 （[`PikoRtSynth`] の値。`PIKO_RT_SYNTH_AUTO` ならバイナリから選ぶ。知らない値は [`PikoRtStatus::UnknownSynth`]）。作り直すときは、同じメモリにもう一度呼んでよい（前の状態は捨てる。
 片付けの関数はない）。誤りなら `out` は書かない。

 # Safety

 `mem` は `mem_len` バイトの書き込めるメモリ、`data` は `len` バイトの読めるメモリで、状態を使う間は有効なこと。
 `out` は書き込める `PikoRt *` の置き場所。どれも NULL なら [`PikoRtStatus::NullArgument`]。
 */
enum PikoRtStatus piko_rt_init(uint8_t *mem,
                               size_t mem_len,
                               const uint8_t *data,
                               size_t len,
                               uint32_t sample_rate,
                               uint32_t synth,
                               struct PikoRt **out);

/*
 `frames` フレームを、左右を交互に並べた `float`（−1〜1）で `out`（`frames * 2` 個）に書く。一時停止中・
 終わった後は無音。確保しない。

 # Safety

 `rt` は [`piko_rt_init`] が作った状態、`out` は `frames * 2` 個の `float` を書けるメモリ。
 */
enum PikoRtStatus piko_rt_render_f32(struct PikoRt *rt,
                                     float *out,
                                     size_t frames);

/*
 `frames` フレームを、左右を交互に並べた `int16_t` で `out`（`frames * 2` 個）に書く（−1〜1 を ±32767 にし、
 外は止める）。DAC・I2S にそのまま渡せる。確保しない。

 # Safety

 `rt` は [`piko_rt_init`] が作った状態、`out` は `frames * 2` 個の `int16_t` を書けるメモリ。
 */
enum PikoRtStatus piko_rt_render_i16(struct PikoRt *rt,
                                     int16_t *out,
                                     size_t frames);

/*
 鳴らす（一時停止から続ける。終わった曲は頭から）。初めの状態は鳴らす状態。

 # Safety

 `rt` は [`piko_rt_init`] が作った状態か NULL。
 */
enum PikoRtStatus piko_rt_play(struct PikoRt *rt);

/*
 一時停止する（[`piko_rt_play`] で続きから）。

 # Safety

 `rt` は [`piko_rt_init`] が作った状態か NULL。
 */
enum PikoRtStatus piko_rt_pause(struct PikoRt *rt);

/*
 止める（頭に戻して一時停止する。[`piko_rt_play`] で頭から鳴らす）。

 # Safety

 `rt` は [`piko_rt_init`] が作った状態か NULL。
 */
enum PikoRtStatus piko_rt_stop(struct PikoRt *rt);

/*
 曲の頭から鳴らし直す（一時停止の状態は変えない。音源は次の描き出しで初めの状態に戻る）。

 # Safety

 `rt` は [`piko_rt_init`] が作った状態か NULL。
 */
enum PikoRtStatus piko_rt_restart(struct PikoRt *rt);

/*
 全体の音量（1.0 がそのまま。0 以上）。

 # Safety

 `rt` は [`piko_rt_init`] が作った状態か NULL。
 */
enum PikoRtStatus piko_rt_set_volume(struct PikoRt *rt, float volume);

/*
 テンポの倍率（1/1000 単位。1000 で曲のまま、10〜100000）。

 # Safety

 `rt` は [`piko_rt_init`] が作った状態か NULL。
 */
enum PikoRtStatus piko_rt_set_tempo_scale(struct PikoRt *rt, uint32_t milli);

/*
 ループするか（0 でない）。`limit` はループの回数の上限（負なら無限）。

 # Safety

 `rt` は [`piko_rt_init`] が作った状態か NULL。
 */
enum PikoRtStatus piko_rt_set_looping(struct PikoRt *rt,
                                      int32_t looping,
                                      int32_t limit);

/*
 曲の中の位置 `tick`（4 分音符 = 10080）へ移る。

 # Safety

 `rt` は [`piko_rt_init`] が作った状態か NULL。
 */
enum PikoRtStatus piko_rt_seek(struct PikoRt *rt, uint64_t tick);

/*
 移調（半音、−24〜24）。

 # Safety

 `rt` は [`piko_rt_init`] が作った状態か NULL。
 */
enum PikoRtStatus piko_rt_set_transpose(struct PikoRt *rt, int32_t semitones);

/*
 鳴らすトラックのビット（ビット 0 がトラック `A`。0 のトラックは鳴らさない。ミュート・ソロ用）。

 # Safety

 `rt` は [`piko_rt_init`] が作った状態か NULL。
 */
enum PikoRtStatus piko_rt_set_audible(struct PikoRt *rt,
                                      uint32_t mask);

/*
 鳴らす範囲（`start` から `end` の tick まで。`end` が負なら曲の終わりまで）。

 # Safety

 `rt` は [`piko_rt_init`] が作った状態か NULL。
 */
enum PikoRtStatus piko_rt_set_range(struct PikoRt *rt,
                                    uint64_t start,
                                    int64_t end);

/*
 マーカー `marker`（書いた順、0 から）へ、時 `at`（[`PikoRtJumpAt`] の値）に移る。ないマーカーは [`PikoRtStatus::OutOfRange`]。

 # Safety

 `rt` は [`piko_rt_init`] が作った状態か NULL。
 */
enum PikoRtStatus piko_rt_jump_to_marker(struct PikoRt *rt,
                                         uint32_t marker,
                                         uint32_t at);

/*
 待っているマーカーへの移動を取り消す。

 # Safety

 `rt` は [`piko_rt_init`] が作った状態か NULL。
 */
enum PikoRtStatus piko_rt_cancel_jump(struct PikoRt *rt);

/*
 受け取る通知（`PIKO_RT_NOTIFY_…` のビットの組み合わせ）。

 # Safety

 `rt` は [`piko_rt_init`] が作った状態か NULL。
 */
enum PikoRtStatus piko_rt_set_notify(struct PikoRt *rt, uint8_t mask);

/*
 たまった通知を 1 つ取り出して `out` に書き、1 を返す。なければ 0（`out` は書かない）。NULL なら −1。

 # Safety

 `rt` は [`piko_rt_init`] が作った状態か NULL、`out` は書き込める [`PikoRtNotice`] の置き場所か NULL。
 */
int32_t piko_rt_poll_notice(struct PikoRt *rt,
                            struct PikoRtNotice *out);

/*
 今の位置（tick。4 分音符 = 10080）。NULL なら 0。

 # Safety

 `rt` は [`piko_rt_init`] が作った状態か NULL。
 */
uint64_t piko_rt_position(const struct PikoRt *rt);

/*
 曲が終わったら 1、鳴っている間は 0（NULL も 0）。

 # Safety

 `rt` は [`piko_rt_init`] が作った状態か NULL。
 */
int32_t piko_rt_is_finished(const struct PikoRt *rt);

#ifdef __cplusplus
}  // extern "C"
#endif  // __cplusplus

#endif  /* PIKOPIKO_RUNTIME_H */
