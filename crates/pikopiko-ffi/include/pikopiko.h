/*
 * pikopiko.h - C interface to pikopiko (crate `pikopiko-ffi`).
 *
 * Plays an event-sequence binary (made by `pikopiko build`) from C. MML is not translated here:
 * translate it with the CLI or from Rust, and hand the binary to this library.
 *
 * Rules for the caller:
 *  - A PikoSeq is created by piko_seq_new and released by piko_seq_free. Do not use it after that.
 *  - Use one PikoSeq from one thread at a time (e.g. only from the audio callback). Different
 *    PikoSeq objects are independent.
 *  - Strings are NUL-terminated UTF-8.
 *  - piko_seq_render does not allocate memory, so it may be called from an audio callback.
 *  - Errors are returned as NULL / 0; the English message is in piko_last_error (per thread).
 */
#ifndef PIKOPIKO_H
#define PIKOPIKO_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct PikoSeq PikoSeq;

/* Library version, e.g. "0.1.0". Owned by the library; do not free. */
const char *piko_version(void);

/* Writes the last error message of this thread to buf (NUL-terminated, at most cap bytes; when it
 * does not fit it is cut at a UTF-8 character boundary) and returns its full length (without the NUL). With buf == NULL or cap == 0 it only returns the length.
 * Returns 0 when there is no error. */
size_t piko_last_error(char *buf, size_t cap);

/* Creates a player from the binary data (len bytes; copied, so you may free it afterwards).
 * synth: "basic", "ay-3-8912", "ym2149", "buzzer", ... NULL or "" selects by the binary's header.
 * Returns NULL on error (broken binary, unknown synth, NULL data). Release with piko_seq_free. */
PikoSeq *piko_seq_new(const uint8_t *data, size_t len, uint32_t sample_rate, const char *synth);

/* Releases a player. NULL is accepted. */
void piko_seq_free(PikoSeq *seq);

/* Writes `frames` stereo frames to out as interleaved floats [l, r, l, r, ...] in -1..1
 * (out holds frames * 2 floats). Silence while paused or finished. Returns 1, or 0 on error. */
int piko_seq_render(PikoSeq *seq, float *out, size_t frames);

/* Sends a command. name is one of: "play" "pause" "stop" "volume"(a) "tempo"(a: 0.01..100)
 * "loop"(a: 0/1) "loop_limit"(a: count, negative = endless) "seek"(a: tick) "mute"(a: track, b: 0/1)
 * "solo"(a: track, negative = off) "range"(a: start tick, b: end tick, negative = to the end)
 * "transpose"(a: semitones) "jump"(a: marker, b: 0 now / 1 beat / 2 bar / 3 end) "cancel_jump".
 * Returns 1 when accepted, 0 for an unknown name or a value out of range. */
int piko_seq_command(PikoSeq *seq, const char *name, double a, double b);

/* Chooses the notices to receive: names from "marker,bar,beat,loop,jump,finished,transpose"
 * separated by ','. Returns 1, or 0 for an unknown name. */
int piko_seq_notify(PikoSeq *seq, const char *names);

/* Takes one pending notice as JSON (e.g. {"type":"bar","bar":3}) into buf (NUL-terminated, cap
 * bytes, cut at a UTF-8 character boundary when it does not fit) and returns its full length. Returns 0 when there is none. 128 bytes are enough. */
size_t piko_seq_poll_notice(PikoSeq *seq, char *buf, size_t cap);

/* Current position in ticks (a quarter note is 10080 ticks). */
uint64_t piko_seq_position(const PikoSeq *seq);

/* 1 when the song has finished, 0 while it plays. */
int piko_seq_is_finished(const PikoSeq *seq);

#ifdef __cplusplus
}
#endif

#endif /* PIKOPIKO_H */
