//! 長い無音のあとの尾。エキサイター・周波数シフター・シマーつきのリバーブは、
//! 非正規化数の底で止まらず、無音が続いたら厳密な 0 に戻る（CPU によっては非正規化数の演算が
//! 桁違いに遅く、無音のあいだ重いままになるため）。音の出ている区間は変えない。
#![cfg(feature = "va")]

use pikopiko::synth::va::VaSynth;

const SR: u32 = 44_100;

/// 1 音（2 秒）のあと `silence` 秒の休符を鳴らし、(音の区間の波形, 最後の 3 秒のピーク) を返す。
fn render(params: &str, silence: u32) -> (Vec<[f32; 2]>, f32) {
    let src = format!(
        "#synth va\nA t120 @1 {params} o4 l4 c r1 [r1]{}\n",
        silence / 2
    );
    let (song, d) = pikopiko::synth::compile(&src);
    assert!(d.is_empty(), "{d:?}");
    let song = song.unwrap();
    let synth = VaSynth::new(song.primary_synth(), SR, song.tracks.len());
    let pcm = pikopiko::render_to_vec_with(&song, SR, Box::new(synth));
    let tail = &pcm[pcm.len() - 3 * SR as usize..];
    let peak = tail
        .iter()
        .map(|f| f[0].abs().max(f[1].abs()))
        .fold(0.0, f32::max);
    (pcm, peak)
}

#[test]
fn tails_return_to_exact_zero_after_long_silence() {
    for params in [
        "%exc=60",
        "%fshift=150 %fshift_mix=80",
        "%shimmer=60 %rev=50",
        "%shimmer=60 %rev=50 %rev_size=100",
    ] {
        let (_, peak) = render(params, 24);
        assert_eq!(peak, 0.0, "{params}: 24 秒の無音のあとも尾が残っている");
    }
}

/// 音の出ている区間（最初の 2 秒）は、無音の長さによらず同じ（尾の処理は音を変えない）。
#[test]
fn sounding_part_does_not_depend_on_the_silence_length() {
    for params in [
        "%exc=60",
        "%fshift=150 %fshift_mix=80",
        "%shimmer=60 %rev=50",
    ] {
        let (a, _) = render(params, 10);
        let (b, _) = render(params, 24);
        let n = 8 * SR as usize;
        assert_eq!(a[..n], b[..n], "{params}");
    }
}

/// 無音のあとに音が戻っても、状態を 0 にしたことで鳴り方が変わらない（1 音目と 2 音目が同じ形）。
#[test]
fn a_note_after_silence_sounds_like_the_first_one() {
    for params in ["%exc=60", "%fshift=150 %fshift_mix=80"] {
        let src = format!("#synth va\nA t120 @1 {params} %release=1 o4 l4 c r1 [r1]4 c\n");
        let (song, d) = pikopiko::synth::compile(&src);
        assert!(d.is_empty(), "{d:?}");
        let song = song.unwrap();
        let synth = VaSynth::new(song.primary_synth(), SR, song.tracks.len());
        let pcm = pikopiko::render_to_vec_with(&song, SR, Box::new(synth));
        let peak = |from: f32, to: f32| {
            pcm[(from * SR as f32) as usize..((to * SR as f32) as usize).min(pcm.len())]
                .iter()
                .map(|f| f[0].abs())
                .fold(0.0f32, f32::max)
        };
        let first = peak(0.0, 1.0);
        let second = peak(10.0, 11.0);
        assert!(first > 0.05, "{params}: {first}");
        assert!(
            (first - second).abs() < first * 0.05,
            "{params}: {first} {second}"
        );
    }
}
