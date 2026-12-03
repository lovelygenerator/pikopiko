//! `va` のマルチバンドコンプ：トラックの `%mbc`・マスターの `%mst_mbc`。
//! 既定では音を変えないこと、大きい音と小さい音の差が縮まること、割れないことを確かめる。
#![cfg(feature = "va")]

const SR: u32 = 48_000;

fn render(src: &str) -> Vec<f32> {
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    pikopiko::synth::render(&song.unwrap(), SR, 0)
        .iter()
        .map(|f| f[0])
        .collect()
}

fn rms(pcm: &[f32], from: f32, to: f32) -> f32 {
    let a = (from * SR as f32) as usize;
    let b = ((to * SR as f32) as usize).min(pcm.len());
    (pcm[a..b].iter().map(|x| x * x).sum::<f32>() / (b - a) as f32).sqrt()
}

/// 大きい音（v15）のあとに小さい音（v6）を鳴らす曲。`extra` はパラメータの指定。
fn song(extra: &str) -> String {
    format!("#synth va\nA t120 @3 {extra} o4 l2 v15 a v6 a")
}

/// 小さい音と大きい音の実効値の比（1 に近いほど差が小さい）。
fn ratio(pcm: &[f32]) -> f32 {
    rms(pcm, 1.3, 1.9) / rms(pcm, 0.3, 0.9)
}

#[test]
fn off_by_default() {
    let a = render(&song(""));
    let b = render(&song("%mbc=0"));
    assert_eq!(a, b);
}

#[test]
fn track_mbc_narrows_the_loudness_gap() {
    let dry = ratio(&render(&song("")));
    let wet = ratio(&render(&song("%mbc=100")));
    assert!(wet > dry * 1.15, "dry {dry} wet {wet}");
}

#[test]
fn master_mbc_narrows_the_loudness_gap() {
    let dry = ratio(&render(&song("")));
    let wet = ratio(&render(&song("%mst_mbc=100")));
    assert!(wet > dry * 1.15, "dry {dry} wet {wet}");
}

#[test]
fn stays_finite_and_below_full_scale() {
    for p in [
        "%mbc=100 %mbc_speed=100",
        "%mst_mbc=100 %mbc_low=40 %mbc_high=8000",
    ] {
        let pcm = render(&song(p));
        assert!(pcm.iter().all(|x| x.is_finite() && x.abs() <= 1.0), "{p}");
    }
}
