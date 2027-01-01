//! # pikopiko-ffi：C から pikopiko を使う口
//!
//! イベント列バイナリ（`pikopiko build`、`encodeBinary`）を C のゲームエンジン・アプリから鳴らす。
//! 翻訳（MML の解析）は含めない：翻訳は PC の CLI・Rust で済ませ、C 側はバイナリを鳴らすだけにする。
//! 呼び方は `include/pikopiko.h`。
//!
//! ## 作り方
//!
//! 中身の判断は `pikopiko-wasm` の [`CoreSequencer`]（WebAssembly の口と同じ再生役。命令・通知の
//! 名前と音源の選び方も同じ）で、ここは C の型との受け渡しだけ。
//!
//! ## `unsafe` の扱い
//!
//! このクレートだけ `unsafe` を許す（C のポインターを受け取る境界のため。ワークスペースの約束
//! `unsafe_code = "deny"` の例外）。約束：
//! - `unsafe` は「C から来たポインターを読む・書く」関数の中だけで、各所に `SAFETY` を書く。
//! - 関数は、呼ぶ側が守る条件（`PikoSeq` は `piko_seq_new` が返し、`piko_seq_free` まで有効、同時に
//!   1 つのスレッドからだけ使う、など）をヘッダーに書く。ヌルは受け付けて、誤りを返す。
//! - パニックを C へ出さない（`catch_unwind` で受けて、誤りとして返す）。
//! - 誤りの文は英語で、[`piko_last_error`] で取る（スレッドごと）。
//! - 描き出し（[`piko_seq_render`]）は確保しない。

#![allow(unsafe_code)]

use std::cell::RefCell;
use std::ffi::{c_char, c_double, c_int, CStr};
use std::panic::{catch_unwind, AssertUnwindSafe};

use pikopiko_wasm::core::CoreSequencer;

/// 鳴らしている曲 1 つ（C からは不透明なハンドル）。
pub struct PikoSeq(CoreSequencer);

thread_local! {
    static LAST_ERROR: RefCell<String> = const { RefCell::new(String::new()) };
}

fn set_error(msg: impl Into<String>) {
    LAST_ERROR.with(|e| *e.borrow_mut() = msg.into());
}

/// 関数の本体をパニックから守って走らせる。パニックしたら誤りの文を残して `fail` を返す。
fn guard<T>(fail: T, f: impl FnOnce() -> T) -> T {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(v) => v,
        Err(_) => {
            set_error("internal error (panic)");
            fail
        }
    }
}

/// C の文字列（UTF-8、ヌル終端）を読む。ヌル・UTF-8 でない文字列は `None`。
///
/// # Safety
/// `p` はヌルか、ヌル終端された有効な文字列を指していること。
unsafe fn read_str<'a>(p: *const c_char) -> Option<&'a str> {
    if p.is_null() {
        return None;
    }
    // SAFETY: 呼ぶ側の約束（ヌル終端の有効な文字列）。
    unsafe { CStr::from_ptr(p) }.to_str().ok()
}

/// このライブラリの版（`"0.1.0"` など、ヌル終端、ライブラリが持つ文字列で解放しない）。
#[no_mangle]
pub extern "C" fn piko_version() -> *const c_char {
    concat!(env!("CARGO_PKG_VERSION"), "\0").as_ptr().cast()
}

/// `s` を `buf`（`cap` バイト）へヌル終端で写す。収まらなければ `cap - 1` バイト以下の UTF-8 の
/// 文字の境目で切る（文字の途中で切ると、C の側で UTF-8 として読めない文字列になるため）。
/// 戻り値は `s` の長さ（ヌルを除く。呼ぶ側は `cap` と比べて切れたかが分かる）。
///
/// # Safety
/// `buf` は `cap` バイト書ける領域を指し、`cap` は 1 以上であること。
unsafe fn copy_c_str(s: &str, buf: *mut c_char, cap: usize) -> usize {
    let mut n = s.len().min(cap - 1);
    while !s.is_char_boundary(n) {
        n -= 1;
    }
    // SAFETY: `buf` は `cap` バイト書ける（呼ぶ側の約束）。`n + 1 <= cap`。
    unsafe {
        std::ptr::copy_nonoverlapping(s.as_ptr().cast::<c_char>(), buf, n);
        *buf.add(n) = 0;
    }
    s.len()
}

/// 直前の誤りの文（このスレッドで最後に起きたもの）を `buf` に書く（UTF-8、ヌル終端、`cap` バイトまで。
/// 収まらなければ文字の途中で切らずに切り詰める）。戻り値は文の長さ（ヌルを除く）。`buf` がヌルか `cap` が 0 なら、書かずに長さだけを返す。
/// 誤りがなければ 0。
///
/// # Safety
/// `buf` はヌルか、`cap` バイト書ける領域を指していること。
#[no_mangle]
pub unsafe extern "C" fn piko_last_error(buf: *mut c_char, cap: usize) -> usize {
    guard(0, || {
        LAST_ERROR.with(|e| {
            let e = e.borrow();
            if !buf.is_null() && cap > 0 {
                // SAFETY: `buf` は `cap` バイト書ける（呼ぶ側の約束）。`cap > 0`。
                unsafe { copy_c_str(&e, buf, cap) };
            }
            e.len()
        })
    })
}

/// イベント列バイナリ `data`（`len` バイト）から再生役を作る。バイナリは複製して持つので、戻ったあと
/// `data` は捨ててよい。`synth` は音源の名前（`"basic"`・`"ay-3-8912"`・`"ym2149"`・`"buzzer"` など。
/// ヌルか空文字列ならバイナリのヘッダーの番号で選ぶ）。誤り（壊れたバイナリ・知らない音源・ヌル）は
/// ヌルを返し、文は [`piko_last_error`] で取る。作ったものは [`piko_seq_free`] で解放する。
///
/// # Safety
/// `data` は `len` バイト読める領域を指し、`synth` はヌルかヌル終端の有効な文字列であること。
#[no_mangle]
pub unsafe extern "C" fn piko_seq_new(
    data: *const u8,
    len: usize,
    sample_rate: u32,
    synth: *const c_char,
) -> *mut PikoSeq {
    guard(std::ptr::null_mut(), || {
        if data.is_null() {
            set_error("data is null");
            return std::ptr::null_mut();
        }
        // SAFETY: `synth` の条件は呼ぶ側の約束。
        let synth = if synth.is_null() {
            ""
        } else {
            match unsafe { read_str(synth) } {
                Some(s) => s,
                None => {
                    set_error("synth is not valid UTF-8");
                    return std::ptr::null_mut();
                }
            }
        };
        // SAFETY: `data` は `len` バイト読める（呼ぶ側の約束）。複製して持つ。
        let bytes = unsafe { std::slice::from_raw_parts(data, len) }.to_vec();
        match CoreSequencer::new(bytes, sample_rate, synth, "en") {
            Ok(s) => Box::into_raw(Box::new(PikoSeq(s))),
            Err(e) => {
                set_error(e);
                std::ptr::null_mut()
            }
        }
    })
}

/// 再生役を解放する。ヌルなら何もしない。解放したポインターは二度と使わない。
///
/// # Safety
/// `seq` はヌルか、[`piko_seq_new`] が返して、まだ解放していないものであること。
#[no_mangle]
pub unsafe extern "C" fn piko_seq_free(seq: *mut PikoSeq) {
    guard((), || {
        if !seq.is_null() {
            // SAFETY: `piko_seq_new` の `Box::into_raw` で作ったもので、まだ解放していない（呼ぶ側の約束）。
            drop(unsafe { Box::from_raw(seq) });
        }
    })
}

/// `out` に、左右を交互に並べた 32 ビット浮動小数点（`[l, r, l, r, …]`、-1〜1）を `frames` フレーム
/// 分書く（`out` は `frames * 2` 個の `float`）。曲が終わっている・一時停止の間は無音を書く。
/// 確保しない。誤り（ヌル）は 0、成功は 1。
///
/// # Safety
/// `seq` は有効な再生役で、ほかのスレッドから同時に使われていないこと。`out` は `frames * 2` 個の
/// `float` を書ける領域を指すこと。
#[no_mangle]
pub unsafe extern "C" fn piko_seq_render(seq: *mut PikoSeq, out: *mut f32, frames: usize) -> c_int {
    guard(0, || {
        if seq.is_null() || out.is_null() {
            set_error("seq or out is null");
            return 0;
        }
        // SAFETY: 有効で排他的な `seq` と、`frames * 2` 個書ける `out`（呼ぶ側の約束）。
        let (seq, out) = unsafe { (&mut *seq, std::slice::from_raw_parts_mut(out, frames * 2)) };
        seq.0.render_interleaved(out);
        1
    })
}

/// 命令を送る。`name` と 2 つの数で指定する（`"play"`・`"pause"`・`"stop"`・`"volume"`・`"tempo"`・
/// `"loop"`・`"loop_limit"`・`"seek"`・`"mute"`・`"solo"`・`"range"`・`"transpose"`・`"jump"`・
/// `"cancel_jump"`。意味は `pikopiko-wasm` の `Player.command` と同じ）。受け付けたら 1、分からない
/// 名前・範囲の外・ヌルなら 0（文は [`piko_last_error`]）。
///
/// # Safety
/// `seq` は有効な再生役（排他的）、`name` はヌル終端の有効な文字列であること。
#[no_mangle]
pub unsafe extern "C" fn piko_seq_command(
    seq: *mut PikoSeq,
    name: *const c_char,
    a: c_double,
    b: c_double,
) -> c_int {
    guard(0, || {
        if seq.is_null() {
            set_error("seq is null");
            return 0;
        }
        // SAFETY: `name` の条件は呼ぶ側の約束。
        let Some(name) = (unsafe { read_str(name) }) else {
            set_error("name is null or not valid UTF-8");
            return 0;
        };
        // SAFETY: 有効で排他的な `seq`（呼ぶ側の約束）。
        let ok = unsafe { &mut *seq }.0.command(name, a, b);
        if !ok {
            set_error(format!("unknown command or value out of range: {name}"));
        }
        c_int::from(ok)
    })
}

/// 受け取る通知を選ぶ（`"marker,bar,beat,loop,jump,finished,transpose"` から `,` で並べる）。
/// 受け付けたら 1、分からない名前・ヌルなら 0。
///
/// # Safety
/// `seq` は有効な再生役（排他的）、`names` はヌル終端の有効な文字列であること。
#[no_mangle]
pub unsafe extern "C" fn piko_seq_notify(seq: *mut PikoSeq, names: *const c_char) -> c_int {
    guard(0, || {
        if seq.is_null() {
            set_error("seq is null");
            return 0;
        }
        // SAFETY: `names` の条件は呼ぶ側の約束。
        let Some(names) = (unsafe { read_str(names) }) else {
            set_error("names is null or not valid UTF-8");
            return 0;
        };
        // SAFETY: 有効で排他的な `seq`（呼ぶ側の約束）。
        let ok = unsafe { &mut *seq }.0.notify(names);
        if !ok {
            set_error(format!("unknown notice name in: {names}"));
        }
        c_int::from(ok)
    })
}

/// 溜まった通知を 1 つ取り出して `buf` に JSON（`{"type":"bar","bar":3}` など、UTF-8、ヌル終端）で
/// 書く。通知がなければ 0 を返して何も書かない。あれば、JSON の長さ（ヌルを除く）を返す。長さ + 1 が
/// `cap` を超えたら JSON は `cap - 1` バイト以下の文字の境目で切れる（取り出した通知は戻らない）。通知の JSON は短い
/// （数十バイト）ので、128 バイトあれば足りる。
///
/// # Safety
/// `seq` は有効な再生役（排他的）、`buf` は `cap` バイト書ける領域を指すこと。
#[no_mangle]
pub unsafe extern "C" fn piko_seq_poll_notice(
    seq: *mut PikoSeq,
    buf: *mut c_char,
    cap: usize,
) -> usize {
    guard(0, || {
        if seq.is_null() || buf.is_null() || cap == 0 {
            set_error("seq or buf is null, or cap is 0");
            return 0;
        }
        // SAFETY: 有効で排他的な `seq`（呼ぶ側の約束）。
        let seq = unsafe { &mut *seq };
        let Some(json) = seq.0.poll_notice() else {
            return 0;
        };
        // SAFETY: `buf` は `cap` バイト書ける（呼ぶ側の約束）。`cap > 0` は上で確かめた。
        unsafe { copy_c_str(&json, buf, cap) }
    })
}

/// 今の再生位置（tick。4 分音符 10080）。ヌルなら 0。
///
/// # Safety
/// `seq` はヌルか有効な再生役であること。
#[no_mangle]
pub unsafe extern "C" fn piko_seq_position(seq: *const PikoSeq) -> u64 {
    guard(0, || {
        // SAFETY: ヌルか有効な再生役（呼ぶ側の約束）。
        unsafe { seq.as_ref() }.map_or(0, |s| s.0.position())
    })
}

/// 曲が終わっていれば 1、鳴っていれば 0（ヌルは 1）。
///
/// # Safety
/// `seq` はヌルか有効な再生役であること。
#[no_mangle]
pub unsafe extern "C" fn piko_seq_is_finished(seq: *const PikoSeq) -> c_int {
    guard(1, || {
        // SAFETY: ヌルか有効な再生役（呼ぶ側の約束）。
        unsafe { seq.as_ref() }.map_or(1, |s| c_int::from(s.0.is_finished()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 書いた文字列（ヌルまで）。
    fn written(buf: &[c_char]) -> Vec<u8> {
        buf.iter()
            .take_while(|&&c| c != 0)
            .map(|&c| c as u8)
            .collect()
    }

    #[test]
    fn copy_cuts_at_a_char_boundary() {
        // 「あ」「い」は 3 バイトずつ。5 バイトの領域には「あ」とヌルだけが入る
        let mut buf = [1 as c_char; 5];
        let len = unsafe { copy_c_str("あい", buf.as_mut_ptr(), buf.len()) };
        assert_eq!(len, 6);
        assert_eq!(written(&buf), "あ".as_bytes());
        assert_eq!(buf[3], 0);
        // 収まれば全部
        let mut buf = [1 as c_char; 7];
        unsafe { copy_c_str("あい", buf.as_mut_ptr(), buf.len()) };
        assert_eq!(written(&buf), "あい".as_bytes());
        // 1 文字も入らなければヌルだけ
        let mut buf = [1 as c_char; 2];
        unsafe { copy_c_str("あい", buf.as_mut_ptr(), buf.len()) };
        assert_eq!(buf[0], 0);
    }

    #[test]
    fn last_error_is_cut_at_a_char_boundary() {
        set_error("x é");
        let mut buf = [1 as c_char; 4];
        let len = unsafe { piko_last_error(buf.as_mut_ptr(), buf.len()) };
        assert_eq!(len, "x é".len());
        assert_eq!(written(&buf), b"x ");
    }
}
