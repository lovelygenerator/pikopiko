//! トラック 1 本のイベントを、命令に変換する前の中間表現（[`Abs`]）にする。和音とショットはここで断る。

use super::*;

/// 命令に変換する前の中間表現。
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Abs {
    Note {
        key: u8,
        legato: bool,
    },
    Off,
    Wait(u32),
    Volume(u8),
    Tone(u8),
    Param(u16, u32),
    /// テンポ（1/1000 BPM）。
    Tempo(u32),
    Envelope(u8),
    Vibrato(Option<u8>),
    Detune(Option<u8>),
    Arp(Option<u8>),
    Wave(u8),
    FmPatch(u8),
    /// 音色エンベロープの選択（`None` は解除）。
    Duty(Option<u8>),
    Portamento {
        cents: i16,
        frames: u16,
    },
    Loop,
}

/// トラック1本のイベントを中間表現にする。
pub(super) fn track_ops(
    song: &Song,
    track: u8,
    unit: u64,
    loop_tick: Option<u64>,
) -> Result<Vec<Abs>, EncodeError> {
    let evs: Vec<_> = song.events.iter().filter(|e| e.track == track).collect();
    let mut out = Vec::new();
    let mut cur = 0u64;
    // 最後に書いた音色（初めは曲の既定の音色）。`@duty off` で戻す
    let mut tone_set = song.default_tone;
    let mut loop_done = loop_tick.is_none();
    let wait_to = |out: &mut Vec<Abs>, cur: &mut u64, t: u64| -> Result<(), EncodeError> {
        if t > *cur {
            let units = u32::try_from((t - *cur) / unit).map_err(|_| EncodeError::TooLong)?;
            out.push(Abs::Wait(units));
            *cur = t;
        }
        Ok(())
    };
    let mut i = 0;
    while i < evs.len() {
        let e = evs[i];
        if !loop_done {
            if let Some(l) = loop_tick {
                if e.tick >= l {
                    wait_to(&mut out, &mut cur, l)?;
                    out.push(Abs::Loop);
                    loop_done = true;
                }
            }
        }
        // 曲の終わりちょうどの NoteOff は要らない（終わりでは全チャンネルを止めるか、ループでリセットする）
        if e.kind == EventKind::NoteOff && e.tick >= song.length_ticks {
            i += 1;
            continue;
        }
        wait_to(&mut out, &mut cur, e.tick)?;
        match e.kind {
            EventKind::NoteOff => {
                // 同じ tick の次のイベントが NoteOn なら、鳴らし直し（NOTE）にまとめる
                let next_on =
                    evs.get(i + 1)
                        .filter(|n| n.tick == e.tick)
                        .and_then(|n| match n.kind {
                            EventKind::NoteOn { key, vel } => Some((key, vel)),
                            _ => None,
                        });
                if let Some((key, vel)) = next_on {
                    out.push(Abs::Volume(vel));
                    out.push(Abs::Note { key, legato: false });
                    i += 2;
                    continue;
                }
                out.push(Abs::Off);
            }
            EventKind::NoteOn { key, vel } => {
                out.push(Abs::Volume(vel));
                // NoteOff を挟まない NoteOn は、音源には note_on だけを送る（鳴っていればレガート）。
                // 直前が NoteOff か曲の頭なら鳴っていないので、短く書ける NOTE（off + on）でよい。
                // ループ点は鳴っている音を止めないので、またいで調べる。
                let legato = out
                    .iter()
                    .rev()
                    .find(|a| matches!(a, Abs::Note { .. } | Abs::Off))
                    .is_some_and(|a| matches!(a, Abs::Note { .. }));
                out.push(Abs::Note { key, legato });
            }
            EventKind::Tempo(v) => out.push(Abs::Tempo(v)),
            EventKind::Tone(v) => {
                tone_set = v;
                out.push(Abs::Tone(v));
            }
            EventKind::Param { id, value } => out.push(Abs::Param(id, value)),
            EventKind::Envelope(v) => out.push(Abs::Envelope(v)),
            EventKind::Vibrato(v) => out.push(Abs::Vibrato(v)),
            EventKind::Detune(v) => out.push(Abs::Detune(v)),
            EventKind::Arp(v) => out.push(Abs::Arp(v)),
            EventKind::Wave(v) => out.push(Abs::Wave(v)),
            EventKind::FmPatch(v) => out.push(Abs::FmPatch(v)),
            EventKind::Portamento { cents, frames } => out.push(Abs::Portamento { cents, frames }),
            EventKind::Chord { .. } => return Err(EncodeError::Chord),
            EventKind::Shot { .. } => return Err(EncodeError::Shot),
            EventKind::Duty(v) => {
                out.push(Abs::Duty(v));
                if v.is_none() {
                    // 解除では、最後に書いた音色へ戻す（`Sequencer` は覚えないので、音色の命令を続ける）
                    out.push(Abs::Tone(tone_set));
                }
            }
        }
        i += 1;
    }
    if !loop_done {
        if let Some(l) = loop_tick {
            wait_to(&mut out, &mut cur, l)?;
            out.push(Abs::Loop);
        }
    }
    Ok(out)
}
