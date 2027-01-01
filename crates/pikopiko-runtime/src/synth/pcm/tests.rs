//! `pcm` の単体テスト。

use super::*;
extern crate std;
use std::vec::Vec;

/// スロット 0 に `data` を入れた表（速さ `rate`、元の高さ 60）。
fn bank(rate: u16, data: &[i8]) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend_from_slice(&rate.to_le_bytes());
    b.push(1);
    b.push(0);
    b.push(60);
    b.extend_from_slice(&(data.len() as u16).to_le_bytes());
    b.extend_from_slice(&[0, 0, 0, 0]);
    b.extend(data.iter().map(|&v| v as u8));
    b
}

/// [`bank`] にループ（始まり `start`、長さ `len`）を付けたもの。
fn looped(rate: u16, data: &[i8], start: u16, len: u16) -> Vec<u8> {
    let mut b = bank(rate, data);
    b[7..9].copy_from_slice(&start.to_le_bytes());
    b[9..11].copy_from_slice(&len.to_le_bytes());
    b
}

#[test]
fn parse_checks_the_shape() {
    let b = bank(16_000, &[1, 2, 3]);
    let p = Bank::parse(&b).unwrap();
    assert_eq!(p.rate, 16_000);
    assert_eq!(
        p.slots[0],
        Some(SampleInfo {
            offset: 11,
            len: 3,
            root: 60,
            loop_start: 0,
            loop_len: 0,
            adpcm: false,
            start_state: adpcm::State::default(),
            loop_state: adpcm::State::default(),
        })
    );
    assert!(Bank::parse(&b[..b.len() - 1]).is_none());
    assert!(Bank::parse(&bank(7_999, &[1])).is_none());
    assert!(Bank::parse(&bank(16_000, &[])).is_none());
    // 録音がない表
    assert_eq!(Bank::parse(&[0x80, 0x3e, 0]), Some(Bank::EMPTY));
    // ループが録音をはみ出す表は読まない
    assert!(Bank::parse(&looped(16_000, &[1, 2, 3], 2, 2)).is_none());
    assert!(Bank::parse(&looped(16_000, &[1, 2, 3], 1, 2)).is_some());
}

#[test]
fn loop_repeats_while_held_and_releases() {
    // 0〜3 を鳴らした後、2〜3 を繰り返す
    let data = [10i8, 20, 30, 40];
    let mut s = PcmSynth::new(looped(16_000, &data, 2, 2), 16_000, 1).unwrap();
    s.note_on(0, 60, 15);
    let got: Vec<i32> = (0..10)
        .map(|_| (s.next(1)[0] / CHANNEL_GAIN * 128.0).round() as i32)
        .collect();
    assert_eq!(got, [10, 20, 30, 40, 30, 40, 30, 40, 30, 40]);
    assert!(s.tail_frames() > 0);
    // 離すと、ループしたまま %release（10ms = 160 サンプル）で下げて止まる
    s.set_param(0, param::RELEASE, 10);
    s.note_off(0);
    let rel: Vec<f32> = (0..170).map(|_| s.next(1)[0].abs()).collect();
    assert!(rel[0] > 0.0 && rel[80] > 0.0 && rel[80] < rel[0]);
    assert_eq!(rel[165], 0.0);
    assert_eq!(s.tail_frames(), 0);
}

#[test]
fn plays_at_the_root_key_sample_for_sample() {
    // 出力と同じ速さ・元の高さなら、録音の値がそのまま並ぶ
    let data: Vec<i8> = (0..100).map(|i| (i as i8).wrapping_mul(3)).collect();
    let mut s = PcmSynth::new(bank(16_000, &data), 16_000, 1).unwrap();
    s.note_on(0, 60, 15);
    for &d in &data {
        let x = s.next(1)[0];
        let want = f32::from(d) / 128.0 * CHANNEL_GAIN;
        assert!((x - want).abs() < 1e-6, "{x} {want}");
    }
    // 最後まで鳴ったら止まる（ワンショットは離さなくても止まる）
    assert_eq!(s.next(1), [0.0, 0.0]);
    assert_eq!(s.tail_frames(), 0);
}

#[test]
fn octave_up_plays_twice_as_fast() {
    let data = [100i8; 1000];
    let mut s = PcmSynth::new(bank(16_000, &data), 16_000, 1).unwrap();
    s.note_on(0, 72, 15);
    let n = (0..2000).take_while(|_| s.next(1)[0] != 0.0).count();
    assert_eq!(n, 500);
}

#[test]
fn oneshot_off_stops_with_a_short_fade() {
    let data = [100i8; 16_000];
    let mut s = PcmSynth::new(bank(16_000, &data), 48_000, 1).unwrap();
    s.set_param(0, param::ONESHOT, 0);
    s.note_on(0, 60, 15);
    for _ in 0..100 {
        s.next(1);
    }
    s.note_off(0);
    let tail: Vec<f32> = (0..60).map(|_| s.next(1)[0]).collect();
    // 1ms（48 サンプル）で 0 まで下がる。途中で飛ばない
    assert!(tail.windows(2).all(|w| w[1] <= w[0]));
    assert!(tail[0] > 0.0);
    assert_eq!(tail[48], 0.0);
    // ワンショットなら離しても鳴り続ける
    let mut s = PcmSynth::new(bank(16_000, &data), 48_000, 1).unwrap();
    s.note_on(0, 60, 15);
    s.note_off(0);
    for _ in 0..100 {
        assert!(s.next(1)[0] > 0.0);
    }
}

#[test]
fn empty_slot_and_v0_are_silent() {
    let mut s = PcmSynth::new(bank(16_000, &[100; 100]), 16_000, 1).unwrap();
    s.set_tone(0, 3);
    s.note_on(0, 60, 15);
    assert_eq!(s.next(1), [0.0, 0.0]);
    s.set_tone(0, 0);
    s.note_on(0, 60, 0);
    for _ in 0..60 {
        assert_eq!(s.next(1), [0.0, 0.0]);
    }
}

#[test]
fn interp_smooths_between_samples() {
    let data = [0i8, 100, 0, 100];
    let mut a = PcmSynth::new(bank(16_000, &data), 32_000, 1).unwrap();
    a.note_on(0, 60, 15);
    let raw: Vec<f32> = (0..4).map(|_| a.next(1)[0]).collect();
    let mut b = PcmSynth::new(bank(16_000, &data), 32_000, 1).unwrap();
    b.set_param(0, param::INTERP, 1);
    b.note_on(0, 60, 15);
    let smooth: Vec<f32> = (0..4).map(|_| b.next(1)[0]).collect();
    // 補わないと同じ値が 2 回ずつ、補うと間に中間の値
    assert_eq!(raw[0], raw[1]);
    assert!(smooth[1] > 0.0 && smooth[1] < smooth[2]);
}

/// スロット 0 に `values` を ADPCM で入れた表（速さ `rate`、元の高さ 60、ループ `start`・`len`）。
/// 戻した値の並びも返す。
fn adpcm_bank(rate: u16, values: &[i16], start: u16, len: u16) -> (Vec<u8>, Vec<i16>) {
    let first = adpcm::pick_start(values);
    let mut st = first;
    let mut loop_state = st;
    let mut nibbles = Vec::new();
    let mut decoded = Vec::new();
    for (k, &x) in values.iter().enumerate() {
        if k == usize::from(start) {
            loop_state = st;
        }
        nibbles.push(adpcm::encode(&mut st, x));
        decoded.push(st.pred);
    }
    let mut b = Vec::new();
    b.extend_from_slice(&rate.to_le_bytes());
    b.push(1);
    b.push(0x80);
    b.push(60);
    b.extend_from_slice(&(values.len() as u16).to_le_bytes());
    b.extend_from_slice(&start.to_le_bytes());
    b.extend_from_slice(&len.to_le_bytes());
    b.extend_from_slice(&first.pred.to_le_bytes());
    b.push(first.index);
    b.extend_from_slice(&loop_state.pred.to_le_bytes());
    b.push(loop_state.index);
    for pair in nibbles.chunks(2) {
        b.push(pair[0] | pair.get(1).map_or(0, |&n| n << 4));
    }
    (b, decoded)
}

/// ADPCM の符号化と復号は同じ状態を通り、なめらかな波はほぼ元の値に戻る。
#[test]
fn adpcm_round_trips_a_smooth_wave() {
    let values: Vec<i16> = (0..2000)
        .map(|i| ((i % 100) as i16 - 50) * 400 * if (i / 100) % 2 == 0 { 1 } else { -1 })
        .collect();
    let (_, decoded) = adpcm_bank(16_000, &values, 0, 0);
    // 立ち上がり（段が上がるまで）の後は、刻みの範囲で元に近い
    let err = values[200..]
        .iter()
        .zip(&decoded[200..])
        .map(|(&a, &b)| (i32::from(a) - i32::from(b)).abs())
        .max()
        .unwrap();
    assert!(err < 2_500, "{err}");
}

#[test]
fn adpcm_plays_the_decoded_values() {
    let values: Vec<i16> = (0..101).map(|i| (i * 300 - 15_000) as i16).collect();
    let (b, decoded) = adpcm_bank(16_000, &values, 0, 0);
    assert_eq!(b.len(), 3 + 8 + 6 + 51);
    let bank = Bank::parse(&b).unwrap();
    assert!(bank.slots[0].unwrap().adpcm);
    let mut s = PcmSynth::new(b, 16_000, 1).unwrap();
    s.note_on(0, 60, 15);
    for &d in &decoded {
        let x = s.next(1)[0];
        let want = f32::from(d) / (128.0 * 256.0) * CHANNEL_GAIN;
        assert!((x - want).abs() < 1e-6, "{x} {want}");
    }
    assert_eq!(s.next(1), [0.0, 0.0]);
    // 1 オクターブ上は 1 つおきの値（飛ばしたサンプルも順に戻すので、同じ値の並び）
    let (b, decoded) = adpcm_bank(16_000, &values, 0, 0);
    let mut s = PcmSynth::new(b, 16_000, 1).unwrap();
    s.note_on(0, 72, 15);
    for d in decoded.iter().step_by(2) {
        let x = s.next(1)[0];
        let want = f32::from(*d) / (128.0 * 256.0) * CHANNEL_GAIN;
        assert!((x - want).abs() < 1e-6, "{x} {want}");
    }
}

#[test]
fn adpcm_loop_restarts_from_the_loop_state() {
    let values: Vec<i16> = (0..8).map(|i| (i * 2000) as i16).collect();
    let (b, decoded) = adpcm_bank(16_000, &values, 4, 4);
    let mut s = PcmSynth::new(b, 16_000, 1).unwrap();
    s.note_on(0, 60, 15);
    let got: Vec<f32> = (0..16).map(|_| s.next(1)[0]).collect();
    let want: Vec<f32> = (0..16)
        .map(|k| {
            let i = if k < 8 { k } else { 4 + (k - 8) % 4 };
            f32::from(decoded[i]) / (128.0 * 256.0) * CHANNEL_GAIN
        })
        .collect();
    assert_eq!(got, want);
    // 補うときも、ループの終わりの次はループの始まりの値
    let (b, _) = adpcm_bank(16_000, &values, 4, 4);
    let mut s = PcmSynth::new(b, 32_000, 1).unwrap();
    s.set_param(0, param::INTERP, 1);
    s.note_on(0, 60, 15);
    let got: Vec<f32> = (0..32).map(|_| s.next(1)[0]).collect();
    let mid =
        (f32::from(decoded[7]) + f32::from(decoded[4])) / 2.0 / (128.0 * 256.0) * CHANNEL_GAIN;
    assert!((got[15] - mid).abs() < 1e-4, "{} {mid}", got[15]);
    // 形の検査：段が範囲の外の表は読まない
    let (mut b, _) = adpcm_bank(16_000, &values, 4, 4);
    b[16] = 89;
    assert!(Bank::parse(&b).is_none());
}
