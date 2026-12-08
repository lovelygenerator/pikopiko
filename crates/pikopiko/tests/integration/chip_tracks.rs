//! チップの音源のトラックごとの音（`Synth::next_tracks`）。トラックごとの音を足すと、音源の中で混ぜた音
//! （`next`）と同じになること（パン・ミュートも含めて）を確かめる。トラックのミキサーに通すときの入口。

use pikopiko::synth::{SynthConfig, SynthSpec};

fn specs() -> Vec<&'static SynthSpec> {
    // 機能によっては音源を足さない（そのときは mut が要らない）
    #[allow(unused_mut)]
    let mut v = vec![
        &pikopiko::synth::BASIC,
        &pikopiko::synth::AY_3_8912,
        &pikopiko::synth::YM2149,
    ];
    #[cfg(feature = "apu2a03")]
    v.push(&pikopiko::synth::apu2a03::APU_2A03);
    #[cfg(feature = "dmg")]
    v.push(&pikopiko::synth::dmg::DMG);
    #[cfg(feature = "fm4")]
    v.push(&pikopiko::synth::fm4::FM4);
    #[cfg(feature = "pcm")]
    v.push(&pikopiko::synth::pcm::PCM);
    #[cfg(feature = "scc")]
    v.push(&pikopiko::synth::scc::SCC);
    #[cfg(feature = "sn76489")]
    v.push(&pikopiko::synth::sn76489::SN76489);
    v
}

#[test]
fn tracks_add_up_to_the_mixed_sound() {
    for spec in specs() {
        let n = spec.max_tracks.min(4);
        let pan = spec
            .param_index("pan")
            .expect("チップの音源には pan がある") as u8;
        // 録音を鳴らす `pcm` は、スロット 0 に録音のない設定では鳴らないので、矩形波を 1 つ入れる
        let mut cfg = SynthConfig::default();
        if spec.name == "pcm" {
            let wave: Vec<[f32; 2]> = (0..48_000)
                .map(|i| if i % 100 < 50 { [0.5; 2] } else { [-0.5; 2] })
                .collect();
            cfg.samples.push(pikopiko::synth::SampleAsset::new(
                0,
                "square.wav",
                pikopiko::export::wav::encode_pcm16(&wave, 48_000),
            ));
        }
        let make = || {
            let mut s = (spec.create)(&cfg, 48_000, n);
            for ch in 0..n {
                s.set_param(ch, pan, [2, 8, 13, 16][ch % 4]);
                s.note_on(ch, 60 + 4 * ch as u8, 12);
            }
            s
        };
        let (mut mixed, mut split) = (make(), make());
        // トラック 1 はミュート
        let audible = !(1u32 << 1);
        let mut out = vec![[0.0f32; 2]; n];
        let mut heard = 0.0f32;
        for _ in 0..4800 {
            let m = mixed.next(audible);
            assert!(split.next_tracks(audible, &mut out), "{}", spec.name);
            assert_eq!(out[1], [0.0, 0.0], "{}: muted track", spec.name);
            let sum = out
                .iter()
                .fold([0.0f32; 2], |a, f| [a[0] + f[0], a[1] + f[1]]);
            for c in 0..2 {
                assert!(
                    (sum[c] - m[c]).abs() < 1e-5,
                    "{}: {sum:?} vs {m:?}",
                    spec.name
                );
            }
            heard += m[0].abs() + m[1].abs();
        }
        assert!(heard > 1.0, "{} is silent", spec.name);
    }
}
