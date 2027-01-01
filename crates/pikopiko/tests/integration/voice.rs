#![cfg(feature = "voice")]
//! 合成の声（`pikopiko::voice`）の振る舞いの検査：テキストの読み書き、感覚のつまみの換算、音素の読み方、歌った音。

use pikopiko::voice::{
    self, Character, Consonant, Nasal, VoiceError, VoiceParams, Vowel, PARAMS, PHRASES, PRESETS,
};

const SR: u32 = 44_100;

fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt()
}

/// ある周波数の成分の強さ（Goertzel）。
fn power_at(x: &[f32], hz: f32) -> f32 {
    let w = 2.0 * std::f32::consts::PI * hz / SR as f32;
    let (mut re, mut im) = (0.0_f32, 0.0_f32);
    for (i, v) in x.iter().enumerate() {
        re += v * (w * i as f32).cos();
        im += v * (w * i as f32).sin();
    }
    (re * re + im * im).sqrt() / x.len() as f32
}

/// 自己相関で基本周波数を推定する（60〜1000Hz）。
fn estimate_f0(x: &[f32]) -> f32 {
    let (lo, hi) = (SR as usize / 1000, SR as usize / 60);
    let corr = |lag: usize| -> f32 { x.iter().zip(&x[lag..]).map(|(a, b)| a * b).sum() };
    let best = (lo..hi)
        .max_by(|&a, &b| corr(a).partial_cmp(&corr(b)).unwrap())
        .unwrap();
    SR as f32 / best as f32
}

fn steady(params: &VoiceParams) -> VoiceParams {
    (*params)
        .with_vib_cents(0.0)
        .with_jitter(0.0)
        .with_shimmer(0.0)
}

#[test]
fn defaults_match_the_table_and_empty_text() {
    let d = VoiceParams::default();
    for i in PARAMS {
        assert_eq!(d.get(i.key), Some(i.default), "{}", i.key);
        assert!(i.min <= i.default && i.default <= i.max, "{}", i.key);
    }
    assert_eq!(VoiceParams::parse("").unwrap(), d);
    assert_eq!(VoiceParams::preset("plain").unwrap(), d);
}

#[test]
fn text_round_trips() {
    for (name, _) in PRESETS {
        let p = VoiceParams::preset(name).unwrap();
        let back = VoiceParams::parse(&p.to_text()).unwrap();
        for i in PARAMS {
            let (a, b) = (p.get(i.key).unwrap(), back.get(i.key).unwrap());
            assert!((a - b).abs() <= a.abs() * 1e-4 + 1e-6, "{name} {}", i.key);
        }
    }
    // 区切りは空白でも `,` でもよく、後に書いたほうが勝つ
    let p = VoiceParams::parse("pitch=200, pitch=300\ttract=1.2").unwrap();
    assert_eq!((p.pitch, p.tract), (300.0, 1.2));
}

#[test]
fn bad_text_is_rejected() {
    assert_eq!(
        VoiceParams::parse("color=3"),
        Err(VoiceError::UnknownKey("color".into()))
    );
    assert_eq!(
        VoiceParams::parse("pitch"),
        Err(VoiceError::BadValue("pitch".into()))
    );
    assert_eq!(
        VoiceParams::parse("pitch=high"),
        Err(VoiceError::BadValue("pitch=high".into()))
    );
    assert_eq!(
        VoiceParams::parse("oq=0.95"),
        Err(VoiceError::OutOfRange("oq"))
    );
    let mut p = VoiceParams::default();
    assert!(p.set("pitch", f32::NAN).is_err());
    assert_eq!(p, VoiceParams::default(), "誤りのときは値を変えない");
    p.bright = 2.0;
    assert_eq!(p.validate(), Err(VoiceError::OutOfRange("bright")));
}

#[test]
fn character_maps_into_valid_params() {
    let d = Character::default().to_params();
    let base = VoiceParams::default();
    for i in PARAMS {
        let (a, b) = (d.get(i.key).unwrap(), base.get(i.key).unwrap());
        assert!(
            (a - b).abs() <= b.abs() * 1e-3 + 1e-6,
            "{}: {a} / {b}",
            i.key
        );
    }
    for v in [0.0, 100.0, -50.0, 500.0, f32::NAN] {
        let c = Character::default()
            .with_height(v)
            .with_youth(v)
            .with_sweet(v)
            .with_breathy(v)
            .with_lively(v);
        c.to_params().validate().unwrap();
    }
    // 甘くすると、声帯が柔らかく・高域が控えめに・揺れが小さくなる
    let sweet = Character::default().with_sweet(100.0).to_params();
    assert!(sweet.open_q > d.open_q && sweet.bright < d.bright && sweet.jitter < d.jitter);
}

#[test]
fn variants_are_repeatable_and_stay_in_range() {
    let c = Character::default()
        .with_height(90.0)
        .with_youth(10.0)
        .with_sweet(50.0)
        .with_breathy(0.0)
        .with_lively(100.0);
    assert_eq!(c.variant(7, 30.0), c.variant(7, 30.0));
    assert_ne!(c.variant(7, 30.0), c.variant(8, 30.0));
    assert_eq!(c.variant(7, 0.0), c);
    for seed in 0..200 {
        let v = c.variant(seed, 40.0);
        for x in [v.height, v.youth, v.sweet, v.breathy, v.lively] {
            assert!((0.0..=100.0).contains(&x));
        }
        assert!((v.sweet - c.sweet).abs() <= 40.0);
    }
}

#[test]
fn syllables_are_parsed() {
    let s = voice::parse_syllables("ka:60:0.5, e:62.5:0.25\nsu:48:1").unwrap();
    assert_eq!(s.len(), 3);
    assert_eq!((s[0].consonant, s[0].vowel), (Consonant::K, Vowel::A));
    assert_eq!((s[1].consonant, s[1].note), (Consonant::None, 62.5));
    assert_eq!(
        (s[2].consonant, s[2].vowel, s[2].seconds),
        (Consonant::S, Vowel::U, 1.0)
    );
    for bad in [
        "xa:60:1",
        "kq:60:1",
        "ka:60",
        "ka:60:0",
        "ka:200:1",
        "ka:60:1:2",
        "ka:x:1",
    ] {
        assert_eq!(
            voice::parse_syllables(bad),
            Err(VoiceError::BadSyllable(bad.into())),
            "{bad}"
        );
    }
    assert_eq!(voice::parse_syllables(" , "), Err(VoiceError::Empty));
}

#[test]
fn phrases_are_short_and_readable() {
    for (name, _) in PHRASES {
        let s = voice::phrase(name).unwrap();
        let secs: f32 = s.iter().map(|x| x.seconds).sum();
        assert!(secs <= 5.0, "{name}: {secs}");
    }
    assert!(voice::phrase("nothing").is_none());
}

#[test]
fn render_is_repeatable_finite_and_has_the_expected_length() {
    let song = voice::phrase("kaeru").unwrap();
    let p = VoiceParams::preset("sweet").unwrap();
    let a = voice::render(&song, &p, SR).unwrap();
    assert_eq!(a, voice::render(&song, &p, SR).unwrap());
    let secs: f32 = song.iter().map(|x| x.seconds).sum::<f32>() + 0.3;
    assert_eq!(a.len(), (secs * SR as f32) as usize);
    assert!(a.iter().all(|v| v.is_finite()));
    let peak = a.iter().fold(0.0_f32, |m, v| m.max(v.abs()));
    assert!((0.2..0.7).contains(&peak), "peak = {peak}");
    // 終わりの余白は静か
    let tail = &a[a.len() - 4000..];
    assert!(rms(tail) < rms(&a) * 0.05);
    // 低いサンプルレートでも壊れない
    let low = voice::render(&song, &p, 16_000).unwrap();
    assert!(low.iter().all(|v| v.is_finite()));
}

#[test]
fn render_rejects_bad_input() {
    let song = voice::phrase("aa").unwrap();
    let p = VoiceParams::default();
    assert_eq!(voice::render(&[], &p, SR), Err(VoiceError::Empty));
    assert_eq!(
        voice::render(&song, &p, 4000),
        Err(VoiceError::SampleRate(4000))
    );
    let bad = VoiceParams::default().with_open_q(1.0);
    assert_eq!(
        voice::render(&song, &bad, SR),
        Err(VoiceError::OutOfRange("oq"))
    );
}

#[test]
fn pitch_follows_the_note_and_the_pitch_parameter() {
    // ノート 60 を pitch Hz で、67 なら 1.5 倍ほど
    for (pitch, note, want) in [
        (200.0, 60.0, 200.0),
        (200.0, 67.0, 299.7),
        (350.0, 60.0, 350.0),
    ] {
        let p = steady(&VoiceParams::default().with_pitch(pitch));
        let song = voice::parse_syllables(&format!("a:{note}:1.0")).unwrap();
        let w = voice::render(&song, &p, SR).unwrap();
        let f0 = estimate_f0(&w[SR as usize / 2..SR as usize / 2 + 4096]);
        assert!(
            (f0 / want - 1.0).abs() < 0.02,
            "pitch {pitch} note {note}: {f0}"
        );
    }
}

#[test]
fn vowels_shape_the_spectrum() {
    // 「い」は第 2 フォルマントが高く（2200Hz 付近が強い）、「お」は低い（850Hz 付近が強い）
    let p = steady(&VoiceParams::default());
    let sing = |v: &str| {
        let w = voice::render(
            &voice::parse_syllables(&format!("{v}:60:1.0")).unwrap(),
            &p,
            SR,
        )
        .unwrap();
        w[SR as usize / 2..SR as usize / 2 + 8192].to_vec()
    };
    let (i, o) = (sing("i"), sing("o"));
    // 130Hz の倍音で、山に近いものを比べる
    let ratio = |w: &[f32]| power_at(w, 130.0 * 17.0) / power_at(w, 130.0 * 7.0);
    assert!(
        ratio(&i) > ratio(&o) * 10.0,
        "i = {}, o = {}",
        ratio(&i),
        ratio(&o)
    );
}

#[test]
fn stops_begin_with_a_closure() {
    // 「か」の頭（閉鎖の 40ms）は、母音の部分よりずっと静か
    let p = steady(&VoiceParams::default());
    let w = voice::render(&voice::parse_syllables("ka:60:0.6").unwrap(), &p, SR).unwrap();
    let ms = |m: usize| m * SR as usize / 1000;
    let closure = rms(&w[ms(5)..ms(40)]);
    let vowel = rms(&w[ms(200)..ms(400)]);
    assert!(
        closure < vowel * 0.05,
        "closure = {closure}, vowel = {vowel}"
    );
}

#[test]
fn more_tract_raises_the_formants() {
    // 声道を短くすると（`tract` を上げると）、同じ母音の明るさの重心が上がる
    let sing = |tract: f32| {
        let p = steady(&VoiceParams::default().with_tract(tract).with_bright(0.0));
        let w = voice::render(&voice::parse_syllables("a:60:1.0").unwrap(), &p, SR).unwrap();
        let seg = &w[SR as usize / 2..SR as usize / 2 + 8192];
        // 倍音ごとの強さで重心を測る
        let (mut num, mut den) = (0.0, 0.0);
        for h in 1..40 {
            let hz = 130.0 * h as f32;
            let pw = power_at(seg, hz);
            num += hz * pw;
            den += pw;
        }
        num / den
    };
    assert!(sing(1.4) > sing(1.0) * 1.15);
}

/// 基本周波数 `f0` の倍音のうち、`lo`〜`hi` Hz にあるものの強さの和。
fn band(x: &[f32], f0: f32, lo: f32, hi: f32) -> f32 {
    (1..)
        .map(|k| k as f32 * f0)
        .take_while(|&f| f < hi)
        .filter(|&f| f >= lo)
        .map(|f| power_at(x, f))
        .sum()
}

/// 揺れのない声で 1 つの母音を伸ばす（高さ 200Hz）。
fn steady_vowel(text: &str) -> Vec<f32> {
    let p = steady(&VoiceParams::parse(text).unwrap());
    let s = voice::parse_syllables("a:60:1.0").unwrap();
    voice::render(&s, &p, SR).unwrap()
}

/// つまみを足す前の音の特徴：（声, 歌, サンプル数, 最大値, 長さを 8 等分した区間ごとの RMS）。
///
/// 値はつまみ（smooth・drift・presence・swell・ring・air）を足す前の main で求め、数学関数を `libm`
/// （`pikopiko_runtime::kit::m`）にそろえたときに求め直した（そろえる前は OS の数学関数の最後のビットで音が
/// 変わったので、サンプルのビット列のハッシュではなく特徴で比べる形にしていた）。長さ・最大値・区間ごとの RMS を
/// [`PREVIOUS_TOL`] の相対誤差で比べる。
type Fingerprint = (&'static str, &'static str, usize, f32, [f32; 8]);

/// 特徴の相対誤差の許し。数学関数の最後のビットの違いはこれよりずっと小さく、つまみが効いて音が
/// 変わったとき（声の形・高さ・時間の形が変わる）はこれよりずっと大きい。
const PREVIOUS_TOL: f32 = 1e-3;

#[rustfmt::skip]
const PREVIOUS: &[Fingerprint] = &[
    ("plain", "kaeru", 189630, 4.9982172e-1, [1.2302689e-1, 1.0419642e-1, 1.5965582e-1, 1.6149707e-1, 1.5726344e-1, 1.4498113e-1, 1.4779751e-1, 1.0437911e-1]),
    ("plain", "rara", 189630, 5.252144e-1, [1.2481665e-1, 1.463647e-1, 1.328317e-1, 1.4271042e-1, 1.5145056e-1, 1.3412403e-1, 1.3268733e-1, 1.0436284e-1]),
    ("plain", "aa", 189630, 4.6161518e-1, [1.4832406e-1, 1.5054151e-1, 1.4960323e-1, 1.4761771e-1, 1.7613426e-1, 1.745848e-1, 1.7348278e-1, 1.2392086e-1]),
    ("plain", "vowels", 198449, 5.132074e-1, [1.4586358e-1, 1.1195061e-1, 9.457526e-2, 1.4595987e-1, 9.35871e-2, 1.076878e-1, 1.203784e-1, 7.5499505e-2]),
    ("sweet", "kaeru", 189630, 4.733528e-1, [1.4324808e-1, 1.1530564e-1, 2.501302e-1, 1.4918438e-1, 2.2637878e-1, 1.2701763e-1, 1.8005686e-1, 1.2715724e-1]),
    ("sweet", "rara", 189630, 5.114127e-1, [1.0384413e-1, 1.3688713e-1, 1.2067876e-1, 1.12831414e-1, 1.4188942e-1, 1.0243936e-1, 1.2639168e-1, 1.2708397e-1]),
    ("sweet", "aa", 189630, 3.8230157e-1, [1.0254964e-1, 1.0357924e-1, 1.03246935e-1, 1.04027934e-1, 1.0289331e-1, 1.0324353e-1, 1.034474e-1, 7.3203504e-2]),
    ("sweet", "vowels", 198449, 5.019677e-1, [2.2029316e-1, 1.7605056e-1, 9.431522e-2, 1.2065959e-1, 9.018977e-2, 9.263997e-2, 1.0284022e-1, 1.0407814e-1]),
];

#[test]
fn new_knobs_at_zero_keep_the_previous_sound() {
    // 表現のつまみがすべて 0 なら、足す前と同じ音（組み込みの声 plain・sweet × 組み込みの歌のすべて）
    let close = |a: f32, b: f32| (a - b).abs() <= PREVIOUS_TOL * b.abs();
    let mut checked = 0;
    for (name, text) in PRESETS.iter().filter(|(n, _)| *n != "genki") {
        for (phrase, ph) in PHRASES {
            let &(_, _, len, peak, blocks) = PREVIOUS
                .iter()
                .find(|(n, p, ..)| n == name && p == phrase)
                .unwrap_or_else(|| panic!("{name}/{phrase} の値がない"));
            let x = voice::render(
                &voice::parse_syllables(ph).unwrap(),
                &VoiceParams::parse(text).unwrap(),
                SR,
            )
            .unwrap();
            assert_eq!(x.len(), len, "{name}/{phrase} の長さ");
            let got_peak = x.iter().fold(0.0_f32, |m, v| m.max(v.abs()));
            assert!(
                close(got_peak, peak),
                "{name}/{phrase} の最大値 {got_peak} ≠ {peak}"
            );
            for (i, (c, want)) in x.chunks(len.div_ceil(8)).zip(blocks).enumerate() {
                let got = rms(c);
                assert!(
                    close(got, want),
                    "{name}/{phrase} の区間 {i} の RMS {got} ≠ {want}"
                );
            }
            checked += 1;
        }
    }
    assert_eq!(checked, PREVIOUS.len());
}

#[test]
fn pitch_lines_and_glides_are_parsed() {
    let s = voice::parse_syllables("ku:59>62:0.24 ya:60:0.3 wa:60:0.3").unwrap();
    assert_eq!((s[0].note, s[0].end_note), (59.0, Some(62.0)));
    assert_eq!(s[1].end_note, None);
    assert_eq!(
        (s[1].consonant, s[2].consonant),
        (Consonant::Y, Consonant::W)
    );
    assert_eq!(
        voice::Syllable::new(Consonant::K, Vowel::U, 59.0, 0.24).gliding_to(62.0),
        s[0]
    );
    for bad in ["ka:60>:1", "ka:60>x:1", "ka:60>200:1", "ka:>62:1"] {
        assert_eq!(
            voice::parse_syllables(bad),
            Err(VoiceError::BadSyllable(bad.into())),
            "{bad}"
        );
    }
}

#[test]
fn a_pitch_line_moves_the_pitch_inside_a_syllable() {
    let p = steady(&VoiceParams::parse("pitch=200").unwrap());
    let s = voice::parse_syllables("a:55>67:1.0").unwrap();
    let x = voice::render(&s, &p, SR).unwrap();
    let at = |t: f32| estimate_f0(&x[(t * SR as f32) as usize..((t + 0.08) * SR as f32) as usize]);
    // 55 → 約 133Hz、67 → 約 300Hz
    assert!(at(0.08) < 170.0, "{}", at(0.08));
    assert!(at(0.9) > 260.0, "{}", at(0.9));
}

#[test]
fn smooth_keeps_the_level_between_connected_syllables() {
    let s = voice::parse_syllables("a:60:0.3 a:62:0.3 o:60:0.3").unwrap();
    let dip = |smooth: f32| {
        let mut p = steady(&VoiceParams::default());
        p.smooth = smooth;
        let x = voice::render(&s, &p, SR).unwrap();
        let win = |t: f32| rms(&x[(t * SR as f32) as usize..((t + 0.01) * SR as f32) as usize]);
        let around = (0..8)
            .map(|i| win(0.27 + 0.005 * i as f32))
            .fold(f32::MAX, f32::min);
        around / win(0.15)
    };
    assert!(dip(1.0) > dip(0.0) + 0.1, "{} {}", dip(1.0), dip(0.0));
    assert!(dip(1.0) > 0.85, "{}", dip(1.0));
}

#[test]
fn y_starts_from_the_shape_of_i() {
    let p = steady(&VoiceParams::default());
    let early = |text: &str| {
        let x = voice::render(&voice::parse_syllables(text).unwrap(), &p, SR).unwrap();
        let w = &x[(0.01 * SR as f32) as usize..(0.04 * SR as f32) as usize];
        band(w, 130.0, 1800.0, 2600.0) / band(w, 130.0, 0.0, 1000.0)
    };
    assert!(early("ya:60:0.5") > early("a:60:0.5") * 2.0);
    // w は第 2 フォルマントが低い所から始まる
    assert!(early("wa:60:0.5") < early("a:60:0.5"));
}

#[test]
fn drift_is_repeatable_and_moves_the_pitch_slowly() {
    let s = voice::parse_syllables("a:60:2.0").unwrap();
    let mut p = steady(&VoiceParams::parse("pitch=200").unwrap());
    let still = voice::render(&s, &p, SR).unwrap();
    p.drift = 20.0;
    let a = voice::render(&s, &p, SR).unwrap();
    assert_eq!(a, voice::render(&s, &p, SR).unwrap());
    let spread = |x: &[f32]| {
        let f: Vec<f32> = (0..15)
            .map(|i| {
                let t = 0.4 + 0.1 * i as f32;
                estimate_f0(&x[(t * SR as f32) as usize..((t + 0.06) * SR as f32) as usize])
            })
            .collect();
        f.iter().cloned().fold(0.0_f32, f32::max) / f.iter().cloned().fold(f32::MAX, f32::min)
    };
    assert!(
        spread(&a) > spread(&still) + 0.005,
        "{} {}",
        spread(&a),
        spread(&still)
    );
}

#[test]
fn presence_ring_and_air_raise_their_bands() {
    let x0 = steady_vowel("pitch=200");
    let gain = |x: &[f32], lo: f32, hi: f32| {
        20.0 * (band(x, 200.0, lo, hi) / band(&x0, 200.0, lo, hi)).log10()
            - 20.0 * (band(x, 200.0, 100.0, 1000.0) / band(&x0, 200.0, 100.0, 1000.0)).log10()
    };
    // presence：2500Hz（tract 1.0）のあたり
    let p = steady_vowel("pitch=200 presence=9");
    assert!(
        gain(&p, 2200.0, 2900.0) > 4.0,
        "{}",
        gain(&p, 2200.0, 2900.0)
    );
    // ring：3000Hz の狭い山
    let r = steady_vowel("pitch=200 ring=18");
    assert!(
        gain(&r, 2800.0, 3200.0) > 8.0,
        "{}",
        gain(&r, 2800.0, 3200.0)
    );
    // air：5kHz より上
    let a = steady_vowel("pitch=200 air=20");
    assert!(
        gain(&a, 5000.0, 8000.0) > 10.0,
        "{}",
        gain(&a, 5000.0, 8000.0)
    );
}

#[test]
fn swell_shapes_the_level_inside_a_syllable() {
    let s = voice::parse_syllables("a:60:1.0").unwrap();
    let mut p = steady(&VoiceParams::default());
    p.swell = 1.0;
    let x = voice::render(&s, &p, SR).unwrap();
    let win = |t: f32| rms(&x[(t * SR as f32) as usize..((t + 0.02) * SR as f32) as usize]);
    // 入りは柔らかく（10ms では山の半分に届かない）、後半は少し下がる
    assert!(win(0.0) < win(0.3) * 0.5);
    assert!(win(0.9) < win(0.4) * 0.9);
}

#[test]
fn genki_is_a_valid_preset() {
    let p = VoiceParams::preset("genki").unwrap();
    assert!(p.validate().is_ok());
    assert!(p.smooth > 0.0 && p.presence > 0.0);
    let x = voice::render(
        &voice::parse_syllables("i:56:0.10 ku:59>60:0.24 yo:60.5>64:0.30").unwrap(),
        &p,
        SR,
    )
    .unwrap();
    let peak = x.iter().fold(0.0_f32, |m, v| m.max(v.abs()));
    assert!(
        x.iter().all(|v| v.is_finite()) && peak < 1.0,
        "peak = {peak}"
    );
}

#[test]
fn new_sounds_are_parsed() {
    let s = voice::parse_syllables(
        "kya:60:0.3 sha:60:0.3 o:60:0.3 n:60:0.3 gaq:60:0.3 ko:60:0.3 shi:60:0.3 si:60:0.3 \
         tsu:60:0.3 fu:60:0.3 ji:60:0.3 da:60:0.3 za:60:0.3 ba:60:0.3 pa:60:0.3 cha:60:0.3",
    )
    .unwrap();
    assert_eq!(
        (s[0].consonant, s[0].vowel, s[0].palatal),
        (Consonant::K, Vowel::A, true)
    );
    assert_eq!((s[1].consonant, s[1].palatal), (Consonant::Sh, false));
    // 「ん」は次の子音（g）で ŋ、口の形は前の母音（お）
    assert_eq!(
        (s[3].consonant, s[3].vowel),
        (Consonant::MoraicNasal(Nasal::Ng), Vowel::O)
    );
    assert!(s[4].sokuon && !s[5].sokuon);
    // 音素はそのまま：si は [si]、shi は「し」
    assert_eq!(
        (s[6].consonant, s[7].consonant),
        (Consonant::Sh, Consonant::S)
    );
    let cons: Vec<Consonant> = s[8..].iter().map(|x| x.consonant).collect();
    assert_eq!(
        cons,
        [
            Consonant::Ts,
            Consonant::F,
            Consonant::J,
            Consonant::D,
            Consonant::Z,
            Consonant::B,
            Consonant::P,
            Consonant::Ch
        ]
    );
    // 最後の「ん」は鼻にかかった母音
    let end = voice::parse_syllables("a:60:0.3 n:60:0.3").unwrap();
    assert_eq!(end[1].consonant, Consonant::MoraicNasal(Nasal::Nasalized));
    for bad in ["shya:60:1", "kyq:60:1", "nq:60:1", "q:60:1", "xya:60:1"] {
        assert_eq!(
            voice::parse_syllables(bad),
            Err(VoiceError::BadSyllable(bad.into())),
            "{bad}"
        );
    }
    assert_eq!(
        voice::Syllable::new(Consonant::K, Vowel::A, 60.0, 0.3).with_palatal(true),
        s[0]
    );
}

#[test]
fn nasal_shape_follows_the_next_consonant() {
    use Consonant as C;
    for (c, want) in [
        (C::M, Nasal::M),
        (C::B, Nasal::M),
        (C::P, Nasal::M),
        (C::T, Nasal::N),
        (C::D, Nasal::N),
        (C::N, Nasal::N),
        (C::R, Nasal::N),
        (C::Z, Nasal::N),
        (C::K, Nasal::Ng),
        (C::G, Nasal::Ng),
        (C::None, Nasal::Nasalized),
        (C::Y, Nasal::Nasalized),
        (C::W, Nasal::Nasalized),
        (C::S, Nasal::Nasalized),
        (C::H, Nasal::Nasalized),
    ] {
        assert_eq!(Nasal::before(Some(c)), want, "{c:?}");
    }
    assert_eq!(Nasal::before(None), Nasal::Nasalized);
    // m は唇を閉じて第 2 フォルマントが低く、ŋ は高い
    let p = steady(&VoiceParams::default());
    let f2 = |text: &str| {
        let x = voice::render(&voice::parse_syllables(text).unwrap(), &p, SR).unwrap();
        let w = &x[(0.45 * SR as f32) as usize..(0.58 * SR as f32) as usize];
        band(w, 130.0, 1600.0, 2100.0) / band(w, 130.0, 800.0, 1200.0)
    };
    let (m, ng) = (
        f2("sa:60:0.3 n:60:0.3 ma:60:0.3"),
        f2("sa:60:0.3 n:60:0.3 ka:60:0.3"),
    );
    assert!(ng > m * 2.0, "ŋ {ng} m {m}");
}

#[test]
fn sh_is_lower_than_s_and_f_is_low() {
    // 摩擦の 2〜4.5kHz と 5〜9kHz の比：sh は s より低い所に寄り、f（ɸ）は h より低い
    let p = steady(&VoiceParams::default());
    let ratio = |text: &str, lo: (f32, f32), hi: (f32, f32)| {
        let x = voice::render(&voice::parse_syllables(text).unwrap(), &p, SR).unwrap();
        let w = &x[(0.01 * SR as f32) as usize..(0.08 * SR as f32) as usize];
        band(w, 50.0, lo.0, lo.1) / band(w, 50.0, hi.0, hi.1)
    };
    let (mid, high) = ((2000.0, 4500.0), (5000.0, 9000.0));
    assert!(ratio("sha:60:0.5", mid, high) > ratio("sa:60:0.5", mid, high) * 2.0);
    assert!(ratio("chi:60:0.5", mid, high) > ratio("tsu:60:0.5", mid, high) * 2.0);
    let (low, upper) = ((400.0, 1500.0), (1500.0, 4000.0));
    let (fu, hu) = (
        ratio("fu:60:0.5", low, upper),
        ratio("hu:60:0.5", low, upper),
    );
    assert!(fu > hu * 1.2, "{fu} {hu}");
}

#[test]
fn labial_and_voiced_stops_begin_with_a_closure() {
    let p = steady(&VoiceParams::default());
    let ms = |m: usize| m * SR as usize / 1000;
    let sing = |t: &str| voice::render(&voice::parse_syllables(t).unwrap(), &p, SR).unwrap();
    // p・ch・ts は閉鎖で無音、b・d は閉鎖の間も声帯が弱く鳴る（母音よりずっと小さい）
    for t in ["pa:60:0.6", "cha:60:0.6", "tsu:60:0.6"] {
        let w = sing(t);
        assert!(
            rms(&w[ms(5)..ms(35)]) < rms(&w[ms(250)..ms(400)]) * 0.02,
            "{t}"
        );
    }
    for t in ["ba:60:0.6", "da:60:0.6"] {
        let w = sing(t);
        let (closure, vowel) = (rms(&w[ms(5)..ms(25)]), rms(&w[ms(250)..ms(400)]));
        assert!(
            closure > vowel * 0.02 && closure < vowel * 0.3,
            "{t}: {closure} {vowel}"
        );
    }
}

#[test]
fn palatal_syllables_pass_through_the_shape_of_i() {
    // きゃ は k の後に「い」の口の形を通る（第 2 フォルマントが「あ」の 1200Hz 付近より高い 2000Hz 付近にある）
    let p = steady(&VoiceParams::default());
    let early = |text: &str| {
        let x = voice::render(&voice::parse_syllables(text).unwrap(), &p, SR).unwrap();
        let w = &x[(0.11 * SR as f32) as usize..(0.135 * SR as f32) as usize];
        band(w, 130.0, 1900.0, 2600.0) / band(w, 130.0, 1000.0, 1600.0)
    };
    let (kya, ka) = (early("kya:60:0.5"), early("ka:60:0.5"));
    assert!(kya > ka * 2.0, "{kya} {ka}");
}

#[test]
fn sokuon_closes_the_end_of_the_syllable() {
    let p = steady(&VoiceParams::default());
    let x = voice::render(
        &voice::parse_syllables("gaq:60:0.4 ko:60:0.4").unwrap(),
        &p,
        SR,
    )
    .unwrap();
    let win = |a: f32, b: f32| rms(&x[(a * SR as f32) as usize..(b * SR as f32) as usize]);
    // が の終わりの 80ms（0.32 秒から）は閉鎖、こ は拍の頭（0.4 秒）で破裂する
    assert!(win(0.2, 0.3) > 0.05, "{}", win(0.2, 0.3));
    assert!(win(0.34, 0.395) < 0.003, "{}", win(0.34, 0.395));
    assert!(win(0.40, 0.41) > 0.03, "{}", win(0.40, 0.41));
    // っ がなければ、こ の頭は 45ms の閉鎖（拍の頭の後に無音がある）
    let plain = voice::render(
        &voice::parse_syllables("ga:60:0.4 ko:60:0.4").unwrap(),
        &p,
        SR,
    )
    .unwrap();
    let after = |x: &[f32]| rms(&x[(0.41 * SR as f32) as usize..(0.43 * SR as f32) as usize]);
    assert!(
        after(&plain) < 0.005 && after(&x) > 0.01,
        "{} {}",
        after(&plain),
        after(&x)
    );
}

#[test]
fn high_evens_out_the_vowels_of_a_high_voice() {
    // sweet で 700Hz（o5 の f 付近）を歌うと、補正なしでは母音で大きさが 15dB 以上ばらつく
    let spread = |high: f32| {
        let p = steady(&VoiceParams::preset("sweet").unwrap()).with_high(high);
        let lv: Vec<f32> = ["a", "i", "u", "e", "o"]
            .iter()
            .map(|v| {
                let s = voice::parse_syllables(&format!("{v}:72:0.8")).unwrap();
                let x = voice::render(&s, &p, SR).unwrap();
                20.0 * rms(&x[(0.3 * SR as f32) as usize..(0.7 * SR as f32) as usize]).log10()
            })
            .collect();
        lv.iter().cloned().fold(f32::MIN, f32::max) - lv.iter().cloned().fold(f32::MAX, f32::min)
    };
    let (off, on) = (spread(0.0), spread(1.0));
    assert!(off > 15.0 && on < 6.0, "{off} {on}");
}
