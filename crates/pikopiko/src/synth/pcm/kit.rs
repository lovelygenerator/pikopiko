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
//!   どれも最後にやわらかく歪ませ（`drive`）、キック・スネア・タムは頭に短い叩く音（`click`）を足す。
//!   電話などの小さなスピーカーでも、輪郭がぼやけず音圧が出るようにするため。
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

/// 音ごとの最大の大きさ（1 = 0.9）。キットの中の釣り合い：試聴フレーズで測った音量の、種類ごとの目安
/// （`report::tone` の `kick` -12dB・`snare` -18dB・`hat` -24dB・`crash` -24dB・`tom` -16dB）からの離れ方が、
/// スネア・ハイハット・タム・クラッシュではキックと同じかそれより小さくなるようにした（同じ `v` で鳴らした
/// とき、キックに埋もれない）。実機で聴いて、目安からの離れ方をそろえただけではスネア・タム・ハイハットが
/// 弱く聞こえたため。長く鳴る音（オープンのハイハット・クラッシュ）と低いタムは、最大をそろえると大きく
/// 聞こえすぎるので下げる。
fn level(name: &str) -> f32 {
    match name {
        "hat" => 0.67,
        "open_hat" => 0.4,
        "crash" => 0.36,
        "tom" => 0.6,
        _ => 1.0,
    }
}

/// 名前の録音を合成する（-1〜1 のモノラル）。
fn render(name: &str) -> Vec<f32> {
    let mut out = match name {
        "kick" => {
            let mut k = drop_sine(0.38, 230.0, 50.0, 0.025, 0.13);
            click(&mut k, 0.004, 0.45, 1);
            drive(&mut k, 4.0);
            k
        }
        "snare" => {
            let body = drop_sine(0.25, 220.0, 170.0, 0.015, 0.07);
            let n = hiss(0.25, 0.08, 2);
            let mut s: Vec<f32> = body
                .iter()
                .zip(&n)
                .map(|(b, n)| 0.9 * b + 0.8 * n)
                .collect();
            click(&mut s, 0.003, 0.4, 8);
            drive(&mut s, 2.5);
            s
        }
        "hat" => {
            let mut h = hiss(0.08, 0.02, 3);
            drive(&mut h, 2.0);
            h
        }
        "open_hat" => {
            let mut h = hiss(0.45, 0.13, 4);
            drive(&mut h, 2.0);
            h
        }
        "clap" => {
            let mut rng = Rng::new(5);
            let mut c = (0..samples(0.3))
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
                .collect::<Vec<f32>>();
            drive(&mut c, 2.5);
            c
        }
        "tom" => {
            let mut t = drop_sine(0.5, 190.0, 110.0, 0.04, 0.15);
            click(&mut t, 0.003, 0.3, 9);
            drive(&mut t, 2.5);
            t
        }
        "crash" => {
            let a = hiss(1.3, 0.45, 6);
            let b = hiss(1.3, 0.25, 7);
            let mut c: Vec<f32> = a.iter().zip(&b).map(|(a, b)| 0.8 * a + 0.5 * b).collect();
            drive(&mut c, 2.0);
            c
        }
        "rim" => {
            let mut phase = 0.0f32;
            let mut r = (0..samples(0.05))
                .map(|i| {
                    let t = i as f32 / RATE as f32;
                    phase += 1_700.0 / RATE as f32;
                    phase -= phase.floor();
                    m::sin(phase * core::f32::consts::TAU) * env(t, 0.008)
                })
                .collect::<Vec<f32>>();
            drive(&mut r, 3.0);
            r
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

/// 頭に短い叩く音（`len` 秒で消える雑音、大きさ `amount`）を足す。音の立ち上がりをはっきりさせる。
fn click(v: &mut [f32], len: f32, amount: f32, seed: u64) {
    let mut rng = Rng::new(seed);
    let n = samples(len);
    for (i, s) in v.iter_mut().take(n).enumerate() {
        *s += amount * (1.0 - i as f32 / n as f32) * (0.5 + 0.5 * noise(&mut rng));
    }
}

/// やわらかく歪ませる（`tanh`）。大きいところを丸めて小さいところを持ち上げるので、最大をそろえたとき
/// 音の詰まり（音圧）が増え、倍音が増えて小さなスピーカーでも低い音の輪郭が聞こえる。`amount` が大きいほど強い。
fn drive(v: &mut [f32], amount: f32) {
    let norm = m::tanh(amount);
    for s in v {
        *s = m::tanh(*s * amount) / norm;
    }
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
