//! `pcm` の組み込みのドラムキット：WAV を用意しなくても `#sample 0 "@pcm/kick"` で使える録音。
//!
//! 何のためにあるか：録音を鳴らす音源は、録音がないと何も鳴らない。試すたびに WAV を探さなくて済むよう、
//! よく使うドラム 8 つをここで合成して、`#sample` に渡す WAV のバイト列にする。録音を同梱しないので
//! 著作権の心配がなく、中身はこの合成の式が決める。
//!
//! なぜこの形か：
//! - 合成は [`RATE`]（32kHz）のモノラルで行い、16 ビットの WAV にする。そこから先は利用者の WAV と同じ道
//!   （`bank_bytes` の変換、バイナリへの埋め込み）を通るので、`Player` とマイコンで同じ音になる。
//! - 三角関数・指数関数は `libm` の `m`、雑音はシード固定の `Rng` で作る（機種によらず同じバイト列）。
//! - 音色は 16 ビット機のドラムを思わせる素直な形：キックとタムは音程を下げる正弦波、スネアは胴の音と
//!   雑音、ハイハットとクラッシュは高い帯域の雑音、クラップは 3 回の短い雑音、リムは短い高い音。
//!
//! 約束：名前と順番（[`NAMES`]）は利用者の曲が使うので変えない。中身を変えると、それを使う曲の音が変わる
//! （`tests/pcm.rs` のハッシュが見張る）。

use std::sync::{Arc, OnceLock};

use pikopiko_runtime::kit::{m, Rng};

/// 合成する速さ（Hz）。`#synth pcm rate=` の上限と同じ。
pub const RATE: u32 = 32_000;

/// 組み込みの録音の名前（`#sample 0 "@pcm/kick"` の `kick`）。並びは、取扱説明書の例のスロットの順。
pub const NAMES: [&str; 8] = [
    "kick", "snare", "hat", "open_hat", "clap", "tom", "crash", "rim",
];

/// 組み込みの録音 `name` の WAV のバイト列（1 回だけ作って覚えておく）。名前がなければ `None`。
pub fn wav(name: &str) -> Option<Arc<[u8]>> {
    static CACHE: OnceLock<Vec<Arc<[u8]>>> = OnceLock::new();
    let i = NAMES.iter().position(|n| *n == name)?;
    let all = CACHE.get_or_init(|| {
        NAMES
            .iter()
            .map(|n| {
                let mono = render(n);
                let st: Vec<[f32; 2]> = mono.iter().map(|&v| [v, v]).collect();
                crate::export::wav::encode_pcm16(&st, RATE).into()
            })
            .collect()
    });
    Some(all[i].clone())
}

/// 秒をサンプル数に。
fn samples(secs: f32) -> usize {
    (secs * RATE as f32) as usize
}

/// -1〜1 の白色雑音。
fn noise(rng: &mut Rng) -> f32 {
    (rng.next_u64() >> 40) as f32 / (1u64 << 23) as f32 - 1.0
}

/// 指数で下がる大きさ（`t` 秒で、`decay` 秒ごとに約 1/e）。
fn env(t: f32, decay: f32) -> f32 {
    m::exp(-t / decay)
}

/// 音程を下げながら鳴る正弦波（`from` Hz から `to` Hz へ、`sweep` 秒の速さで）。
fn drop_sine(len: f32, from: f32, to: f32, sweep: f32, decay: f32) -> Vec<f32> {
    let mut phase = 0.0f32;
    (0..samples(len))
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let hz = to + (from - to) * env(t, sweep);
            phase += hz / RATE as f32;
            phase -= phase.floor();
            m::sin(phase * core::f32::consts::TAU) * env(t, decay)
        })
        .collect()
}

/// 高い帯域の雑音（差分で低い帯域を落とす）。
fn hiss(len: f32, decay: f32, seed: u64) -> Vec<f32> {
    let mut rng = Rng::new(seed);
    let mut prev = 0.0f32;
    (0..samples(len))
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let n = noise(&mut rng);
            let v = (n - prev) * 0.5;
            prev = n;
            v * env(t, decay)
        })
        .collect()
}

/// 音ごとの最大の大きさ（1 = 0.9）。キットの中の釣り合い：試聴フレーズで測った音量が、種類ごとの目安
/// （`report::tone` の `kick` -12dB・`snare` -18dB・`hat` -24dB・`crash` -24dB・`tom` -16dB）から同じだけ
/// 離れるようにした（どれも同じ `v` で鳴らしたとき、目安どおりの釣り合いになる）。長く鳴る音（オープンの
/// ハイハット・クラッシュ）と低いタムは、最大をそろえると大きく聞こえすぎるので下げる。
fn level(name: &str) -> f32 {
    match name {
        "hat" => 0.42,
        "open_hat" => 0.21,
        "crash" => 0.27,
        "tom" => 0.31,
        _ => 1.0,
    }
}

/// 名前の録音を合成する（-1〜1 のモノラル）。
fn render(name: &str) -> Vec<f32> {
    let mut out = match name {
        "kick" => {
            let mut k = drop_sine(0.4, 170.0, 48.0, 0.03, 0.12);
            // 頭の短い叩く音
            for (i, v) in k.iter_mut().take(samples(0.004)).enumerate() {
                *v += 0.3 * (1.0 - i as f32 / samples(0.004) as f32);
            }
            k
        }
        "snare" => {
            let body = drop_sine(0.25, 230.0, 180.0, 0.02, 0.05);
            let n = hiss(0.25, 0.07, 2);
            body.iter()
                .zip(&n)
                .map(|(b, n)| 0.6 * b + 0.9 * n)
                .collect()
        }
        "hat" => hiss(0.08, 0.018, 3),
        "open_hat" => hiss(0.45, 0.13, 4),
        "clap" => {
            let mut rng = Rng::new(5);
            (0..samples(0.3))
                .map(|i| {
                    let t = i as f32 / RATE as f32;
                    // 10ms ずつずれた 3 回の短い雑音と、その後の余韻
                    let burst = [0.0f32, 0.011, 0.022]
                        .iter()
                        .filter(|&&s| t >= s)
                        .map(|&s| env(t - s, 0.006))
                        .sum::<f32>();
                    let tail = if t >= 0.022 {
                        0.5 * env(t - 0.022, 0.06)
                    } else {
                        0.0
                    };
                    noise(&mut rng) * (burst + tail) * 0.7
                })
                .collect()
        }
        "tom" => drop_sine(0.4, 160.0, 110.0, 0.06, 0.12),
        "crash" => {
            let a = hiss(1.3, 0.45, 6);
            let b = hiss(1.3, 0.25, 7);
            a.iter().zip(&b).map(|(a, b)| 0.8 * a + 0.5 * b).collect()
        }
        "rim" => {
            let mut phase = 0.0f32;
            (0..samples(0.05))
                .map(|i| {
                    let t = i as f32 / RATE as f32;
                    phase += 1_700.0 / RATE as f32;
                    phase -= phase.floor();
                    m::sin(phase * core::f32::consts::TAU) * env(t, 0.008)
                })
                .collect()
        }
        _ => Vec::new(),
    };
    // 最大を音ごとの大きさ（[`level`]）にそろえる
    let peak = out.iter().fold(0.0f32, |a, v| a.max(v.abs()));
    if peak > 0.0 {
        let to = 0.9 * level(name);
        for v in &mut out {
            *v *= to / peak;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_name_has_a_readable_recording() {
        for n in NAMES {
            let w = wav(n).unwrap();
            let (mono, rate) = crate::synth::wavfile::decode(&w, None).unwrap();
            assert_eq!(rate, RATE);
            assert!(mono.len() > 1000 && mono.len() < samples(1.5), "{n}");
            assert!(mono.iter().any(|v| v.abs() > 0.15), "{n}");
        }
        assert!(wav("cowbell").is_none());
    }
}
