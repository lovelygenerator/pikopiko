//! `va` が本体の音程エフェクト（ポルタメント `{ }`・`@vib`・`@detune`・`@arp`）の音程の変化を
//! どうつなぐかの検査。
//!
//! 本体は 1 フレーム（1/60 秒）ごとに `Synth::set_pitch` を呼ぶ。`va` はそのうち小さな変化を
//! 次の値が来るまでの間に直線でつなぎ、ポルタメントが階段（ジッパーノイズ）にならないようにする。
//! アルペジオなどの大きな跳びは、わざと段で切り替える表現なので、すぐに変える。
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

/// 上向きに 0 をまたいだ位置（サンプル、線形補間で小数まで）。
fn crossings(x: &[f32], from: f32, to: f32) -> Vec<f64> {
    let a = (from * SR as f32) as usize;
    let b = ((to * SR as f32) as usize).min(x.len());
    (a.max(1)..b)
        .filter(|&i| x[i - 1] < 0.0 && x[i] >= 0.0)
        .map(|i| {
            let (p, q) = (x[i - 1] as f64, x[i] as f64);
            (i - 1) as f64 + p / (p - q)
        })
        .collect()
}

/// 1 周期ごとの周波数（Hz）。
fn cycle_freqs(x: &[f32], from: f32, to: f32) -> Vec<f64> {
    crossings(x, from, to)
        .windows(2)
        .map(|w| SR as f64 / (w[1] - w[0]))
        .collect()
}

/// ポルタメントは段にならず、周期ごとに少しずつ上がる。
///
/// 174 BPM の付点 4 分（約 0.52 秒）で a+5 から c6 へ 2 半音滑らせる。フレームごとに周波数を
/// 一気に変えていたときは、1/60 秒ごとに約 3.5Hz 跳び、その間は止まっていた。
#[test]
fn portamento_glides_without_steps() {
    let x = render("#synth va\nA t174 @3 %release=1 o5 l8 r2 {a+ > c}4. r8 r2\n");
    let eighth = 60.0 / 174.0 / 2.0;
    let start = 4.0 * eighth;
    let f = cycle_freqs(&x, start + 0.03, start + 3.0 * eighth - 0.03);
    assert!(f.len() > 200, "{}", f.len());
    let max_jump = f
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0, f64::max);
    assert!(max_jump < 1.0, "周期ごとの周波数の跳び {max_jump:.2} Hz");
    // 止まっている所がない（どの 1/60 秒の間にも上がっている）
    let per_frame = (SR as f64 / 60.0 / (SR as f64 / f[0])) as usize;
    for w in f.chunks(per_frame.max(2)) {
        assert!(w[w.len() - 1] > w[0], "{w:?}");
    }
    // 着いた高さは c6。つなぐ分だけ 1 フレーム遅れるので、終わりの直前は 1〜2 段（1 段 約 6 セント）手前
    let end = cycle_freqs(
        &x,
        start + 3.0 * eighth - 0.02,
        start + 3.0 * eighth - 0.005,
    );
    let c6 = 440.0 * 2f64.powf(15.0 / 12.0); // 1046.5Hz
    let got = end.iter().sum::<f64>() / end.len() as f64;
    let cents = 1200.0 * (got / c6).log2();
    assert!(
        (-15.0..=0.5).contains(&cents),
        "{got:.1} Hz（{cents:.1} セント）"
    );
}

/// アルペジオの跳びは段のまま、すぐに次の高さになる（つながない）。
#[test]
fn arpeggio_steps_stay_immediate() {
    let x = render("#synth va\n@arp maj = * 0:2 4:2 7:2\nA t120 @3 %release=1 @arp maj o5 c2\n");
    let frame = 1.0 / 60.0;
    // 2 段目（e5）の始まりから 1ms 後には、もう e5 の高さ
    let f = cycle_freqs(&x, 2.0 * frame + 0.001, 4.0 * frame - 0.002);
    let e5 = 440.0 * 2f64.powf(7.0 / 12.0);
    for v in &f {
        assert!(
            (v / e5 - 1.0).abs() < 0.01,
            "{v:.1} Hz（{e5:.1} Hz のはず）"
        );
    }
}

/// 音程エフェクトを使わない曲の音は変わらない（`set_pitch` が呼ばれない）。
/// 新しい音は前の音のずれから滑らせず、渡された高さから始める。
#[test]
fn new_note_starts_at_its_own_pitch() {
    // 1 音目はデチューンで +50 セント、2 音目はデチューンなし。2 音目の頭から c5 の高さ
    // （単音の形で測る。ポリフォニックでは 1 音目の余韻が重なる）
    let x = render(
        "#synth va\n@detune up = 50\nA t120 @3 %poly=0 %release=1 o5 @detune up c4 @detune off c4\n",
    );
    let quarter = 0.5;
    let f = cycle_freqs(&x, quarter + 0.002, quarter + 0.012);
    let c5 = 440.0 * 2f64.powf(3.0 / 12.0);
    for v in &f {
        assert!(
            (v / c5 - 1.0).abs() < 0.005,
            "{v:.1} Hz（{c5:.1} Hz のはず）"
        );
    }
}

/// `from`〜`to` 秒の `hz` の成分の大きさ（Goertzel）。
fn tone_at(x: &[f32], from: f32, to: f32, hz: f64) -> f64 {
    let a = (from * SR as f32) as usize;
    let b = (to * SR as f32) as usize;
    let k = 2.0 * (2.0 * std::f64::consts::PI * hz / f64::from(SR)).cos();
    let (mut s1, mut s2) = (0.0f64, 0.0f64);
    for &v in &x[a..b] {
        let s0 = f64::from(v) + k * s1 - s2;
        s2 = s1;
        s1 = s0;
    }
    (s1 * s1 + s2 * s2 - k * s1 * s2).sqrt() / (b - a) as f64
}

/// ポリフォニックでは、音程のずれは押している音にだけ掛かる。離した音の余韻は、次の音の効果で
/// 高さが変わらない（1 音目の +50 セントのまま消え、+0 セントにはならない）。
#[test]
fn released_note_keeps_its_own_pitch_in_poly() {
    let src = |poly: u32| {
        format!("#synth va\n@detune up = 50\nA t120 @3 %poly={poly} %release=60 o5 @detune up c4 @detune off g4\n")
    };
    let x = render(&src(1));
    let up = 440.0 * 2f64.powf(3.0 / 12.0 + 50.0 / 1200.0);
    let plain = 440.0 * 2f64.powf(3.0 / 12.0);
    // 2 音目（0.5 秒から）の間、1 音目の余韻は +50 セントで鳴り、c5 ちょうどの成分はほとんどない
    let (u, p) = (tone_at(&x, 0.55, 0.75, up), tone_at(&x, 0.55, 0.75, plain));
    assert!(u > p * 3.0, "+50 セント {u} / c5 {p}");
}
