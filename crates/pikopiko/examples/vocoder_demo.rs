//! ボコーダーの聴感確認。声（モジュレーター）を `va` の SuperSaw（キャリア）で歌わせた WAV を書く。
//!
//! ```text
//! cargo run -p pikopiko --example vocoder_demo --features va,vocoder,voice -- 出力.wav [声.wav] [voice=sweet song=kaeru 声の値… bands=16 q=6 attack=3 release=40 sibilance=0 flatten=1 formant=0 emphasis=0 dry=0 gain=1 gate=-120 clip=0 low=120 high=7000 oct=4 cdet=40]
//! ```
//!
//! 声の WAV（16bit PCM）を渡さないときは、本体の合成の声（`pikopiko::voice`）が歌う
//! （特定の人の録音を使わないので、素材の権利と実在の声に似る心配がない）。
//!
//! - `voice=`：組み込みの声（`sweet`＝甘く柔らかな女の子の声。既定、`plain`＝成人男性の普通の声）。
//!   男声で鳴らすときは `voice=plain oct=3` のように、キャリアも下げる。
//! - 声の値：`pitch`・`tract`・`oq`・`breath`・`bright`・`jitter`・`shimmer`・`vib`・`vrate`・`vdelay`・`cons`
//!   （意味と範囲は `pikopiko::voice::PARAMS`）。`voice=` の後に書くと、その声から変える。
//!   前の名前 `f0`（＝`pitch`）・`fshift`（＝`tract`）も使える。
//! - `song=`：歌（`kaeru`＝かえるのうたが。既定、`rara`・`aa`・`vowels`）。`song=ka:60:0.5,e:62:0.5` のように
//!   音素の列を `,` で区切って書くこともできる。
//!
//! `pikopiko::vocoder` は `&[f32]` だけを受け取るので、ここでキャリアと声を用意してから渡している。

use pikopiko::vocoder::{Vocoder, VocoderConfig};
use pikopiko::voice::{self, VoiceParams};

const SR: u32 = 44_100;

/// 倍音の多い持続音（SuperSaw の和音）を `va` で鳴らす。`det` は SuperSaw の声のずれ（セント。引数 `cdet`）。
fn carrier(seconds: f32, oct: i32, cutoff: i32, det: i32) -> Vec<f32> {
    let src = format!(
        "#synth va\n\
        $saw = @1 %voices=9 %detune={det} %width=0 %cutoff={cutoff} %release=10 %rev=0 %gain=100\n\
        A t150 $saw o{oct} l1 'f a > c' 'g b > d' 'e g b' 'a > c e'\n\
        B $saw o{} l1 f g e a\n",
        oct - 1
    );
    let (song, diags) = pikopiko::synth::compile(&src);
    let song = song.unwrap_or_else(|| panic!("MML のエラー: {diags:?}"));
    let stereo = pikopiko::synth::render(&song, SR, 0);
    let n = (seconds * SR as f32) as usize;
    stereo.iter().take(n).map(|s| (s[0] + s[1]) * 0.5).collect()
}

/// 16bit PCM の WAV を読んでモノラルにし、`SR` に直す（線形補間）。
fn read_voice(path: &str) -> Vec<f32> {
    let b = std::fs::read(path).expect("声の WAV が読めない");
    assert!(&b[0..4] == b"RIFF" && &b[8..12] == b"WAVE", "WAV ではない");
    let (mut pos, mut ch, mut rate, mut data) = (12, 1_usize, SR, &b[0..0]);
    while pos + 8 <= b.len() {
        let len = u32::from_le_bytes(b[pos + 4..pos + 8].try_into().unwrap()) as usize;
        let body = &b[pos + 8..(pos + 8 + len).min(b.len())];
        match &b[pos..pos + 4] {
            b"fmt " => {
                assert_eq!(
                    u16::from_le_bytes([body[0], body[1]]),
                    1,
                    "16bit PCM だけ対応"
                );
                ch = u16::from_le_bytes([body[2], body[3]]) as usize;
                rate = u32::from_le_bytes(body[4..8].try_into().unwrap());
                assert_eq!(
                    u16::from_le_bytes([body[14], body[15]]),
                    16,
                    "16bit だけ対応"
                );
            }
            b"data" => data = body,
            _ => {}
        }
        pos += 8 + len + (len & 1);
    }
    let mono: Vec<f32> = data
        .chunks_exact(2 * ch)
        .map(|f| {
            f.chunks_exact(2)
                .map(|s| i16::from_le_bytes([s[0], s[1]]) as f32 / 32768.0)
                .sum::<f32>()
                / ch as f32
        })
        .collect();
    let n = (mono.len() as f64 * SR as f64 / rate as f64) as usize;
    (0..n)
        .map(|i| {
            let t = i as f64 * rate as f64 / SR as f64;
            let (a, f) = (t as usize, (t - t.floor()) as f32);
            let x0 = mono[a.min(mono.len() - 1)];
            let x1 = mono[(a + 1).min(mono.len() - 1)];
            x0 + (x1 - x0) * f
        })
        .collect()
}

fn main() {
    let mut args = std::env::args().skip(1);
    let out_path = args.next().expect("使い方: vocoder_demo 出力.wav [声.wav]");
    // 残りの引数：声の WAV のパス、または `項目=値`（bands・q・attack・release・sibilance・flatten・dry・gain など）
    let mut cfg = VocoderConfig::new(SR as f32);
    // `preset=cute`（`項目=値` より前に書く）：かわいい声のプリセット
    if std::env::args().any(|a| a == "preset=cute") {
        cfg = VocoderConfig::cute_voice(SR as f32);
    }
    let (mut voice_path, mut oct, mut ccut) = (None, 4, 127);
    let mut params = VoiceParams::preset("sweet").expect("組み込みの声");
    // 原因の切り分け用：`out=voice`（声だけ）・`out=carrier`（キャリアだけ）
    let mut out_kind = "vocoder".to_string();
    let mut song_name = "kaeru".to_string();
    let mut cdet = 40;
    for a in args {
        match a.split_once('=') {
            Some(("out", v)) => out_kind = v.to_string(),
            Some(("song", v)) => song_name = v.to_string(),
            Some(("voice", v)) => {
                params = VoiceParams::preset(v).unwrap_or_else(|| panic!("知らない声: {v}"))
            }
            Some(("preset", _)) => {}
            Some((k, v)) => {
                let f: f32 = v.parse().expect("値は数");
                match k {
                    "bands" => cfg.bands = f as usize,
                    "q" => cfg.q = f,
                    "attack" => cfg.attack_ms = f,
                    "release" => cfg.release_ms = f,
                    "sibilance" => cfg.sibilance = f,
                    "dry" => cfg.dry = f,
                    "gate" => cfg.gate_db = f,
                    "clip" => cfg.soft_clip = f != 0.0,
                    "flatten" => cfg.flatten = f,
                    "formant" => cfg.formant = f,
                    "emphasis" => cfg.emphasis = f,
                    "cdet" => cdet = f as i32,
                    "gain" => cfg.gain = f,
                    "low" => cfg.freq_low = f,
                    "smooth" => cfg.smooth_hz = f,
                    "taper" => cfg.taper_hz = f,
                    "high" => cfg.freq_high = f,
                    "oct" => oct = f as i32,
                    "ccut" => ccut = f as i32,
                    // 前の名前
                    "f0" => params.pitch = f,
                    "fshift" => params.tract = f,
                    // 声の値（`pikopiko::voice::PARAMS`）
                    _ => params.set(k, f).unwrap_or_else(|e| panic!("{e}")),
                }
            }
            None => voice_path = Some(a),
        }
    }
    let voice = match voice_path {
        Some(p) => read_voice(&p),
        None => {
            let song = voice::phrase(&song_name)
                .map(Ok)
                .unwrap_or_else(|| voice::parse_syllables(&song_name))
                .unwrap_or_else(|e| panic!("{e}"));
            voice::render(&song, &params, SR).unwrap_or_else(|e| panic!("{e}"))
        }
    };
    let car = carrier(voice.len() as f32 / SR as f32, oct, ccut, cdet);
    let mut voc = Vocoder::new(cfg).unwrap();
    let mut mono = match out_kind.as_str() {
        "voice" => voice.clone(),
        "carrier" => car[..voice.len().min(car.len())].to_vec(),
        _ => voc.render(&voice, &car),
    };
    let peak = mono.iter().fold(0.0_f32, |m, s| m.max(s.abs())).max(1e-6);
    mono.iter_mut().for_each(|s| *s *= 0.8 / peak);
    let stereo: Vec<[f32; 2]> = mono.iter().map(|&s| [s, s]).collect();
    std::fs::write(&out_path, pikopiko::export::wav::encode_pcm16(&stereo, SR)).unwrap();
    println!(
        "書き出した: {out_path}（{:.1} 秒、声：{}）",
        mono.len() as f32 / SR as f32,
        params.to_text()
    );
}
