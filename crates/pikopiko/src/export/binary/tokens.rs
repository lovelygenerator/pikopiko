//! 中間表現を命令のバイト列（トークン）にする：デコーダの状態をなぞって短い形を選ぶ（[`tokenize`]）。ループ点で
//! 戻すときに復元する命令の並び（[`restore_block`]）もここで作る。

use super::*;

/// デコーダの状態（後方参照は、入るときの状態が同じ場所どうしでしか使えない）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct DecState {
    last_key: u8,
    last_wait: u32,
    vel: u8,
}

#[derive(Debug, Clone)]
pub(super) struct Token {
    pub(super) bytes: Vec<u8>,
    pub(super) entry: DecState,
    /// ループ点（後方参照の対象にしない）。
    pub(super) barrier: bool,
}

/// ループ点で戻るときに復元する音色・パラメータ・テンポ・エンベロープ
/// （最後に書かれた値だけを、書かれた順に）。
pub(super) fn restore_block(song: &Song, loop_tick: u64) -> Vec<u8> {
    #[derive(PartialEq)]
    enum Key {
        Tone(u8),
        Param(u8, u16),
        Tempo,
        Envelope(u8),
        Vibrato(u8),
        Detune(u8),
        Arp(u8),
        Wave(u8),
        FmPatch(u8),
        Duty(u8),
    }
    let mut last: Vec<(Key, usize)> = Vec::new();
    for (i, e) in song.events.iter().enumerate() {
        if e.tick >= loop_tick {
            break;
        }
        let k = match e.kind {
            EventKind::Tone(_) => Key::Tone(e.track),
            EventKind::Param { id, .. } => Key::Param(e.track, id),
            EventKind::Tempo(_) => Key::Tempo,
            EventKind::Envelope(_) => Key::Envelope(e.track),
            EventKind::Vibrato(_) => Key::Vibrato(e.track),
            EventKind::Detune(_) => Key::Detune(e.track),
            EventKind::Arp(_) => Key::Arp(e.track),
            EventKind::Wave(_) => Key::Wave(e.track),
            EventKind::FmPatch(_) => Key::FmPatch(e.track),
            EventKind::Duty(_) => Key::Duty(e.track),
            _ => continue,
        };
        last.retain(|(x, _)| *x != k);
        last.push((k, i));
    }
    let mut out = Vec::new();
    let mut target = 0u8;
    for (_, i) in last {
        let e = &song.events[i];
        if !matches!(e.kind, EventKind::Tempo(_)) && e.track != target {
            out.push(ext_byte(ext::CHANNEL));
            out.push(e.track);
            target = e.track;
        }
        match e.kind {
            EventKind::Tone(v) => push_tone(&mut out, v),
            EventKind::Param { id, value } => {
                out.push(ext_byte(ext::PARAM));
                varint(&mut out, id as u32);
                varint(&mut out, value);
            }
            EventKind::Tempo(v) => push_tempo(&mut out, v),
            EventKind::Envelope(v) => {
                out.push(ext_byte(ext::ENVELOPE));
                out.push(v);
            }
            EventKind::Vibrato(v) => {
                out.push(ext_byte(ext::VIBRATO));
                out.push(v.map_or(0, |i| i + 1));
            }
            EventKind::Detune(v) => {
                out.push(ext_byte(ext::DETUNE));
                out.push(v.map_or(0, |i| i + 1));
            }
            EventKind::Arp(v) => {
                out.push(ext_byte(ext::ARP));
                out.push(v.map_or(0, |i| i + 1));
            }
            EventKind::Wave(v) => {
                out.push(ext_byte(ext::WAVE));
                out.push(v);
            }
            EventKind::FmPatch(v) => {
                out.push(ext_byte(ext::PATCH));
                out.push(v);
            }
            EventKind::Duty(v) => {
                out.push(ext_byte(ext::DUTY));
                out.push(v.map_or(0, |i| i + 1));
            }
            _ => {}
        }
    }
    out
}

/// テンポ（1/1000 BPM）の命令を書く。整数の BPM なら短い `TEMPO`、小数なら `TEMPO_FINE`。
pub(super) fn push_tempo(out: &mut Vec<u8>, milli: u32) {
    if milli % 1000 == 0 {
        out.push(ext_byte(ext::TEMPO));
        varint(out, milli / 1000);
    } else {
        out.push(ext_byte(ext::TEMPO_FINE));
        varint(out, milli);
    }
}

pub(super) fn push_tone(out: &mut Vec<u8>, v: u8) {
    if v < 31 {
        out.push((op::TONE << 5) | v);
    } else {
        out.push((op::TONE << 5) | 31);
        out.push(v);
    }
}

/// 中間表現を命令のバイト列（トークン）にする。デコーダの状態をなぞりながら短い形を選ぶ。
pub(super) fn tokenize(abs: &[Abs], restore: &[u8]) -> Vec<Token> {
    let mut st = DecState {
        last_key: INITIAL_KEY,
        last_wait: 0,
        vel: DEFAULT_VOLUME,
    };
    let mut out = Vec::new();
    let mut i = 0;
    while i < abs.len() {
        let entry = st;
        let mut bytes = Vec::new();
        let mut barrier = false;
        match abs[i] {
            Abs::Volume(v) => {
                if v != st.vel {
                    bytes.push((op::VOLUME << 5) | (v & 15));
                    st.vel = v;
                }
            }
            Abs::Note { key, legato } => {
                let d = key as i32 - st.last_key as i32;
                let rel = (-16..=15).contains(&d);
                let next_wait = match abs.get(i + 1) {
                    Some(Abs::Wait(w)) => Some(*w),
                    _ => None,
                };
                if rel && !legato && next_wait.is_some_and(|w| w == st.last_wait && w > 0) {
                    bytes.push((op::NOTE_WAIT << 5) | (d + 16) as u8);
                    i += 1; // 待ちも含めた
                } else if rel {
                    let o = if legato { op::LEGATO_REL } else { op::NOTE_REL };
                    bytes.push((o << 5) | (d + 16) as u8);
                } else {
                    bytes.push(ext_byte(if legato {
                        ext::LEGATO_ABS
                    } else {
                        ext::NOTE_ABS
                    }));
                    bytes.push(key);
                }
                st.last_key = key;
            }
            Abs::Off => match abs.get(i + 1) {
                Some(Abs::Wait(w)) if (1..=31).contains(w) => {
                    bytes.push((op::OFF_WAIT << 5) | *w as u8);
                    st.last_wait = *w;
                    i += 1;
                }
                _ => bytes.push(op::OFF_WAIT << 5),
            },
            Abs::Wait(w) => {
                if (1..=32).contains(&w) {
                    bytes.push((op::WAIT << 5) | (w - 1) as u8);
                } else {
                    bytes.push(ext_byte(ext::WAIT_LONG));
                    varint(&mut bytes, w);
                }
                st.last_wait = w;
            }
            Abs::Tone(v) => push_tone(&mut bytes, v),
            Abs::Param(id, v) => {
                bytes.push(ext_byte(ext::PARAM));
                varint(&mut bytes, id as u32);
                varint(&mut bytes, v);
            }
            Abs::Tempo(v) => push_tempo(&mut bytes, v),
            Abs::Envelope(v) => {
                bytes.push(ext_byte(ext::ENVELOPE));
                bytes.push(v);
            }
            Abs::Vibrato(v) => {
                bytes.push(ext_byte(ext::VIBRATO));
                bytes.push(v.map_or(0, |i| i + 1));
            }
            Abs::Detune(v) => {
                bytes.push(ext_byte(ext::DETUNE));
                bytes.push(v.map_or(0, |i| i + 1));
            }
            Abs::Arp(v) => {
                bytes.push(ext_byte(ext::ARP));
                bytes.push(v.map_or(0, |i| i + 1));
            }
            Abs::Wave(v) => {
                bytes.push(ext_byte(ext::WAVE));
                bytes.push(v);
            }
            Abs::FmPatch(v) => {
                bytes.push(ext_byte(ext::PATCH));
                bytes.push(v);
            }
            Abs::Duty(v) => {
                bytes.push(ext_byte(ext::DUTY));
                bytes.push(v.map_or(0, |i| i + 1));
            }
            Abs::Portamento { cents, frames } => {
                bytes.push(ext_byte(ext::PORTAMENTO));
                bytes.extend_from_slice(&cents.to_le_bytes());
                varint(&mut bytes, frames as u32);
            }
            Abs::Loop => {
                bytes.push(ext_byte(ext::LOOP));
                varint(&mut bytes, restore.len() as u32);
                bytes.extend_from_slice(restore);
                barrier = true;
            }
        }
        if !bytes.is_empty() {
            out.push(Token {
                bytes,
                entry,
                barrier,
            });
        }
        i += 1;
    }
    // 最後の待ちは要らない（曲の長さはヘッダーにある）
    while out
        .last()
        .is_some_and(|t| t.bytes.len() <= 6 && is_pure_wait(&t.bytes))
    {
        out.pop();
    }
    out
}

pub(super) fn is_pure_wait(b: &[u8]) -> bool {
    match b.first() {
        Some(&x) if x >> 5 == op::WAIT => b.len() == 1,
        Some(&x) if x == ext_byte(ext::WAIT_LONG) => true,
        _ => false,
    }
}
