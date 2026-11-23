//! 出力の EQ（`output`）：実際に正弦波を通して、増減が設定の形（`gain_db_at`）と合うこと、
//! 何もしない設定で音を変えないこと、範囲の外の値で壊れないことを確かめる。

use pikopiko_runtime::kit::m;
use pikopiko_runtime::output::{profile, Band, EqSettings, OutputEq, MAX_BANDS};

const RATE: u32 = 48_000;

/// 正弦波を `eq` に通し、立ち上がりを捨てた後の出力と入力の大きさの比（dB）を返す。左右とも測る。
fn measured_db(settings: EqSettings, hz: f32) -> [f32; 2] {
    let mut eq = OutputEq::new(settings);
    let n = RATE as usize; // 1 秒
    let skip = n / 2; // 低い周波数のフィルターが落ち着くまで捨てる
    let (mut inp, mut out) = (0.0f64, [0.0f64; 2]);
    for i in 0..n {
        let x = 0.5 * m::sin(2.0 * core::f32::consts::PI * hz * i as f32 / RATE as f32);
        let y = eq.process([x, -x]);
        if i >= skip {
            inp += (x as f64) * (x as f64);
            out[0] += (y[0] as f64) * (y[0] as f64);
            out[1] += (y[1] as f64) * (y[1] as f64);
        }
    }
    out.map(|o| (10.0 * (o / inp).log10()) as f32)
}

fn settings(bands: &[Band]) -> EqSettings {
    EqSettings::new(bands, RATE).expect("バンドの数は上限以内")
}

#[test]
fn flat_does_not_change_the_sound() {
    let mut eq = OutputEq::flat(RATE);
    let mut frames = [[0.25f32, -0.75]; 32];
    let before = frames;
    eq.process_block(&mut frames);
    assert_eq!(frames, before);
    // バンドが 0dB だけのときも音はほぼ変わらない
    let s = settings(&[Band::Peak {
        hz: 1000.0,
        gain_db: 0.0,
        q: 1.0,
    }]);
    for d in measured_db(s, 1000.0) {
        assert!(d.abs() < 0.05, "{d}");
    }
}

#[test]
fn measured_response_matches_the_settings() {
    let cases: [(&[Band], &[f32]); 6] = [
        (&[Band::LowCut1 { hz: 200.0 }], &[50.0, 200.0, 2000.0]),
        (
            &[Band::LowCut {
                hz: 150.0,
                q: 0.707,
            }],
            &[50.0, 150.0, 1000.0],
        ),
        (&[Band::HighCut1 { hz: 3000.0 }], &[300.0, 3000.0, 12000.0]),
        (
            &[Band::HighCut {
                hz: 3000.0,
                q: 0.707,
            }],
            &[300.0, 3000.0, 12000.0],
        ),
        (
            &[
                Band::LowShelf {
                    hz: 200.0,
                    gain_db: 6.0,
                },
                Band::HighShelf {
                    hz: 6000.0,
                    gain_db: -6.0,
                },
            ],
            &[40.0, 1000.0, 16000.0],
        ),
        (
            &[Band::Peak {
                hz: 1000.0,
                gain_db: -9.0,
                q: 2.0,
            }],
            &[250.0, 1000.0, 4000.0],
        ),
    ];
    for (bands, freqs) in cases {
        let s = settings(bands);
        for &hz in freqs {
            let want = s.gain_db_at(hz);
            for got in measured_db(s, hz) {
                assert!((got - want).abs() < 0.3, "{bands:?} {hz}Hz: {got} / {want}");
            }
        }
    }
}

#[test]
fn bands_have_the_documented_shape() {
    // 1 次・2 次のカットは指定の周波数で約 -3dB
    for b in [
        Band::LowCut1 { hz: 200.0 },
        Band::HighCut1 { hz: 3000.0 },
        Band::LowCut {
            hz: 200.0,
            q: 0.707,
        },
        Band::HighCut {
            hz: 3000.0,
            q: 0.707,
        },
    ] {
        let hz = match b {
            Band::LowCut1 { hz } | Band::HighCut1 { hz } => hz,
            Band::LowCut { hz, .. } | Band::HighCut { hz, .. } => hz,
            _ => unreachable!(),
        };
        let d = settings(&[b]).gain_db_at(hz);
        assert!((d + 3.01).abs() < 0.1, "{b:?}: {d}");
    }
    // ピーキングは中心で指定の増減、棚形は端で指定の増減・境で半分
    let peak = settings(&[Band::Peak {
        hz: 1000.0,
        gain_db: 6.0,
        q: 1.0,
    }]);
    assert!((peak.gain_db_at(1000.0) - 6.0).abs() < 0.05);
    let low = settings(&[Band::LowShelf {
        hz: 200.0,
        gain_db: 6.0,
    }]);
    assert!((low.gain_db_at(20.0) - 6.0).abs() < 0.2);
    assert!((low.gain_db_at(200.0) - 3.0).abs() < 0.1);
    assert!(low.gain_db_at(5000.0).abs() < 0.1);
    let high = settings(&[Band::HighShelf {
        hz: 5000.0,
        gain_db: -6.0,
    }]);
    assert!((high.gain_db_at(20_000.0) + 6.0).abs() < 0.3);
    assert!(high.gain_db_at(100.0).abs() < 0.1);
}

#[test]
fn profiles_have_the_expected_shape() {
    let fc = settings(profile::FAMICOM);
    // 低音は大きく削られ、中域はほぼそのまま、高域は少し丸い
    assert!(fc.gain_db_at(50.0) < -15.0, "{}", fc.gain_db_at(50.0));
    assert!(
        fc.gain_db_at(2000.0).abs() < 1.0,
        "{}",
        fc.gain_db_at(2000.0)
    );
    assert!(fc.gain_db_at(14_000.0) < -2.5);
    let sp = settings(profile::SMALL_SPEAKER);
    assert!(sp.gain_db_at(50.0) < -15.0);
    assert!(sp.gain_db_at(1000.0).abs() < 0.2);
    let sub = settings(profile::SUBSONIC);
    assert!(sub.gain_db_at(10.0) < -15.0);
    assert!(sub.gain_db_at(100.0).abs() < 0.5);
}

#[test]
fn out_of_range_values_do_not_break_the_output() {
    let s = settings(&[
        Band::LowCut1 { hz: f32::NAN },
        Band::Peak {
            hz: 1.0e9,
            gain_db: 1000.0,
            q: 0.0,
        },
        Band::HighCut {
            hz: -5.0,
            q: f32::INFINITY,
        },
    ]);
    let mut eq = OutputEq::new(s);
    for i in 0..RATE {
        let x = if i % 97 < 48 { 0.8 } else { -0.8 };
        let y = eq.process([x, x]);
        assert!(y[0].is_finite() && y[1].is_finite(), "{i}: {y:?}");
    }
    // サンプルレートがとても低くてもパニックしない
    let tiny = EqSettings::new(&[Band::LowCut1 { hz: 100.0 }], 8).expect("1 バンド");
    let mut eq = OutputEq::new(tiny);
    assert!(eq.process([1.0, 1.0])[0].is_finite());
}

#[test]
fn too_many_bands_are_rejected() {
    let band = Band::LowCut1 { hz: 30.0 };
    assert!(EqSettings::new(&[band; MAX_BANDS], RATE).is_some());
    assert!(EqSettings::new(&[band; MAX_BANDS + 1], RATE).is_none());
}

#[test]
fn set_keeps_remaining_bands_and_clears_removed_ones() {
    let two = settings(&[Band::LowCut1 { hz: 100.0 }, Band::HighCut1 { hz: 5000.0 }]);
    let one = settings(&[Band::LowCut1 { hz: 100.0 }]);
    let mut a = OutputEq::new(two);
    let mut b = OutputEq::new(one);
    for _ in 0..100 {
        a.process([0.5, 0.5]);
        b.process([0.5, 0.5]);
    }
    // 2 バンドから 1 バンドへ差し替えると、残ったバンドは同じ状態から続く
    a.set(one);
    assert_eq!(a.process([0.1, 0.1]), b.process([0.1, 0.1]));
    // 状態を消すと最初から鳴らした音と同じになる
    a.clear();
    let mut fresh = OutputEq::new(one);
    assert_eq!(a.process([0.3, 0.2]), fresh.process([0.3, 0.2]));
}
