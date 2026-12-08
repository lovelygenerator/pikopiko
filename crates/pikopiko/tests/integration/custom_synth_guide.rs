//! 取扱説明書 docs/guide/05-synths.md の「独自の音源（Synth）を足す」の例が、外のクレートから
//! そのままコンパイルでき、鳴ることを確かめる。例は下の `// 取扱説明書：ここから` 〜 `ここまで` の
//! 部分で、取扱説明書のコードブロックと一字一句同じであることも確かめる（どちらかを直したら両方を直す）。

use std::sync::Arc;

// 取扱説明書：ここから
use pikopiko::synth::{self, ParamInfo, Synth, SynthConfig, SynthSpec, ToneInfo};
use pikopiko::text::{Catalog, Seg};

/// 矩形波だけの音源。チャンネル（= トラック）ごとに 1 音。
struct MySynth {
    sample_rate: f32,
    ch: Vec<Channel>,
}

#[derive(Clone, Copy, Default)]
struct Channel {
    phase: f32,
    step: f32,
    amp: f32,
    duty: f32,
    key: u8,
    cents_q8: i32,
}

impl Channel {
    fn retune(&mut self, sample_rate: f32) {
        let cents = self.cents_q8 as f32 / 256.0;
        let hz = pikopiko::player::voice::key_to_hz(self.key) as f32 * (cents / 1200.0).exp2();
        self.step = hz / sample_rate;
    }
}

impl Synth for MySynth {
    fn channels(&self) -> usize {
        self.ch.len()
    }
    fn reset(&mut self) {
        // 全チャンネル消音、音色とパラメータは既定値（確保しない）
        for c in &mut self.ch {
            *c = Channel {
                duty: 0.5,
                ..Channel::default()
            };
        }
    }
    fn set_tone(&mut self, _ch: usize, _tone: u8) {} // @n（音色は 1 つだけ）
    fn set_param(&mut self, ch: usize, param: u8, value: u32) {
        // %名前=値。param は SynthSpec::params の添字
        if param == 0 {
            self.ch[ch].duty = [0.125, 0.25, 0.5, 0.75][value as usize];
        }
    }
    fn note_on(&mut self, ch: usize, key: u8, vel: u8) {
        let sr = self.sample_rate;
        let c = &mut self.ch[ch];
        c.key = key;
        c.amp = vel as f32 / 15.0 * 0.2;
        c.retune(sr);
    }
    fn note_off(&mut self, ch: usize) {
        self.ch[ch].amp = 0.0;
    }
    fn set_volume(&mut self, ch: usize, vel: u8) {
        // 鳴っている音の音量だけ変える（@env のエンベロープ）
        self.ch[ch].amp = vel as f32 / 15.0 * 0.2;
    }
    fn set_pitch(&mut self, ch: usize, cents_q8: i32) {
        // 音程エフェクト（@vib・@detune・@arp・ポルタメント）のずれ（セント × 256）
        let sr = self.sample_rate;
        let c = &mut self.ch[ch];
        c.cents_q8 = cents_q8;
        c.retune(sr);
    }
    fn next(&mut self, audible: u32) -> [f32; 2] {
        // audible のビットが 0 のチャンネル（ミュート）は混ぜない
        let mut s = 0.0;
        for (i, c) in self.ch.iter_mut().enumerate() {
            c.phase = (c.phase + c.step).fract();
            if audible & (1 << i) != 0 {
                s += if c.phase < c.duty { c.amp } else { -c.amp };
            }
        }
        [s, s]
    }
    // ほかに省略できるもの：set_tempo（拍に合わせる処理）、chord_on（和音）、param（今の値。
    // 効果音の割り込みで戻すとき）、tail_frames（余韻）、set_sfx_mask（効果音のチャンネル）
}

/// 説明の文（`pikopiko synths`・MCP の `list_synths` に出る）。キーは `synth::text_key` の形。
/// 文を出さないなら `with_texts` を書かなくてよい。キーの順に並べる（順でないとコンパイルで止まる）。
static TEXTS: [Catalog; 2] = [
    Catalog::new(
        "en",
        &[
            ("synth-mysynth", &[Seg::Lit("My pulse synth")]),
            ("synth-mysynth-param-duty", &[Seg::Lit("Duty cycle")]),
        ],
    ),
    Catalog::new(
        "ja",
        &[
            ("synth-mysynth", &[Seg::Lit("自作の矩形波の音源")]),
            ("synth-mysynth-param-duty", &[Seg::Lit("デューティ比")]),
        ],
    ),
];

static MY_SYNTH: SynthSpec = SynthSpec::new(
    "mysynth",
    4, // トラック数の上限（= チャンネル数）
    |_cfg: &SynthConfig, sample_rate, channels| {
        let mut s = MySynth {
            sample_rate: sample_rate as f32,
            ch: vec![Channel::default(); channels],
        };
        s.reset();
        Box::new(s)
    },
)
.with_texts(&TEXTS)
.with_tones(&[ToneInfo::new(0)], 0) // 音色の一覧と既定の音色
.with_params(&[ParamInfo::new("duty", 0, 3, 2)]) // 名前・最小・最大・既定。音源全体に効くなら .with_scope(Scope::Synth)
.with_key_range(|_| (24, 108));
// ほかに with_polyphony（2 以上で和音 'c e g'。chord_on を実装する）・with_knobs（大まかなつまみ）・
// with_tone_files（組み込みの音色集）・with_check_sample（`#sample` の録音を調べる）などがある。
// 書かない項目は SynthSpec::new の既定の値になる

fn play() -> pikopiko::Player {
    // 内蔵の音源と機能で入れた音源（synth::ALL）に足す
    let mut synths: Vec<&SynthSpec> = synth::ALL.to_vec();
    synths.push(&MY_SYNTH);
    let opts = pikopiko::CompileOptions::default().with_synths(&synths);
    let (song, diags) =
        pikopiko::compile_with("#synth mysynth\nA t150 %duty=1 o5 l8 c e g >c", &opts);
    assert!(diags.is_empty(), "{diags:?}");

    // 独自の音源は Player::new() では作れないので、spec を渡す
    pikopiko::Player::with_spec(Arc::new(song.unwrap()), 48_000, &MY_SYNTH)
}
// 取扱説明書：ここまで

#[test]
fn example_plays() {
    let mut player = play();
    let mut buf = vec![[0.0f32; 2]; 4800];
    player.render(&mut buf);
    assert!(buf.iter().any(|f| f[0].abs() > 0.1));
}

#[test]
fn texts_are_found() {
    assert_eq!(MY_SYNTH.description("ja"), "自作の矩形波の音源");
    assert_eq!(MY_SYNTH.description("en"), "My pulse synth");
    assert_eq!(MY_SYNTH.param_description("duty", "ja"), "デューティ比");
    // 表の無い言語は英語
    assert_eq!(MY_SYNTH.description("fr"), "My pulse synth");
}

#[test]
fn pitch_effects_reach_the_synth() {
    let mut synths: Vec<&SynthSpec> = synth::ALL.to_vec();
    synths.push(&MY_SYNTH);
    let opts = pikopiko::CompileOptions::default().with_synths(&synths);
    let (song, diags) =
        pikopiko::compile_with("#synth mysynth\n@vib w = 0 50 20\nA @vib w o4 c1", &opts);
    assert!(diags.is_empty(), "{diags:?}");
    let pcm = pikopiko::render_to_vec_with(
        &song.unwrap(),
        48_000,
        (MY_SYNTH.create)(&SynthConfig::default(), 48_000, 1),
    );
    assert!(pcm.iter().any(|f| f[0].abs() > 0.1));
}

#[test]
fn guide_has_the_same_code() {
    let me = include_str!("custom_synth_guide.rs");
    let start = me.find("// 取扱説明書：ここから\n").unwrap() + "// 取扱説明書：ここから\n".len();
    let end = me.find("// 取扱説明書：ここまで").unwrap();
    let code = me[start..end].trim();
    let guide = include_str!("../../../../docs/guide/05-synths.md");
    assert!(
        guide.contains(&format!("```rust\n{code}\n```")),
        "docs/guide/05-synths.md の「独自の音源（Synth）を足す」のコードを、このテストの例と同じにする"
    );
}
