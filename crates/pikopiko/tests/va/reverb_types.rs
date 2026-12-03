//! `va` のリバーブの種類：`rev_type`（0 = ルーム、1 = プレート、2 = ゲート、3 = リバース、4 = ホール、
//! 5・6 = 前のルーム・プレート）と `rev_len`。
//! 既定値では音が変わらないこと、それぞれの種類の特徴が出ることを確かめる。
#![cfg(feature = "va")]

const SR: u32 = 48_000;

fn render(src: &str) -> Vec<[f32; 2]> {
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    pikopiko::synth::render(&song.unwrap(), SR, 0)
}

fn max_diff(a: &[[f32; 2]], b: &[[f32; 2]]) -> f32 {
    a.iter()
        .zip(b)
        .map(|(x, y)| (x[0] - y[0]).abs().max((x[1] - y[1]).abs()))
        .fold(0.0, f32::max)
}

fn energy(pcm: &[[f32; 2]], from: f32, to: f32) -> f32 {
    let a = (from * SR as f32) as usize;
    let b = ((to * SR as f32) as usize).min(pcm.len());
    pcm[a..b.max(a)]
        .iter()
        .map(|f| f[0] * f[0] + f[1] * f[1])
        .sum()
}

/// 短い音 1 つを、リバーブへ送って鳴らす。
fn song(extra: &str) -> String {
    format!("#synth va\nA t120 @1 %rev=100 %rev_size=100 %release=10 {extra} o4 c16 r1 r1")
}

#[test]
fn defaults_do_not_change_the_sound() {
    let plain = render(&song(""));
    let zeros = render(&song("%rev_type=0 %rev_len=30"));
    assert_eq!(max_diff(&plain, &zeros), 0.0);
}

#[test]
fn out_of_range_values_are_rejected() {
    for bad in ["%rev_type=7", "%rev_len=0", "%rev_len=101"] {
        let (_, diags) = pikopiko::synth::compile(&song(bad));
        assert!(!diags.is_empty(), "{bad}");
    }
}

/// プレートはルームと違う響きで、有限の値に収まる。
#[test]
fn plate_differs_from_room() {
    let room = render(&song(""));
    let plate = render(&song("%rev_type=1"));
    assert!(max_diff(&room, &plate) > 0.001);
    assert!(plate
        .iter()
        .all(|f| f[0].is_finite() && f[1].is_finite() && f[0].abs() < 4.0));
    assert!(energy(&plate, 0.2, 1.0) > 0.0);
}

/// ゲート：送った音が途切れて `rev_len` が過ぎたあとは、長い残響でも切れて静かになる。
#[test]
fn gated_reverb_cuts_the_tail() {
    let room = render(&song(""));
    let gated = render(&song("%rev_type=2 %rev_len=10"));
    // 音は 0.125 秒、ゲートは 0.1 秒：0.6 秒以降は切れている
    assert!(energy(&room, 0.6, 1.2) > 0.0);
    assert!(energy(&gated, 0.6, 1.2) < energy(&room, 0.6, 1.2) * 0.01);
    // 響いている間はルームと同じくらい鳴る
    assert!(energy(&gated, 0.0, 0.3) > energy(&room, 0.0, 0.3) * 0.3);
}

/// リバース：区間（0.3 秒）が終わるまで響きが出ず、そのあとに出る。
#[test]
fn reverse_reverb_is_delayed_and_swells() {
    let room = render(&song(""));
    let rev = render(&song("%rev_type=3 %rev_len=30"));
    assert!(energy(&rev, 0.2, 0.29) < energy(&room, 0.2, 0.29) * 0.1);
    assert!(energy(&rev, 0.45, 0.8) > 0.0);
    // 逆向きなので、区間の中では終わりに向かって大きくなる
    assert!(energy(&rev, 0.5, 0.6) > energy(&rev, 0.3, 0.4));
    assert!(rev
        .iter()
        .all(|f| f[0].is_finite() && f[1].is_finite() && f[0].abs() < 4.0));
}

/// ホール：ルームと同じくらいの大きさで鳴り、同じ `rev_size` ならルームより長く響き、最後は消える。
#[test]
fn hall_is_long_smooth_and_decays() {
    // rev_size 70：ルームは約 2.3 秒、ホールは約 4.6 秒で -60dB
    let room = render(&song("%rev_size=70"));
    let hall = render(&song("%rev_size=70 %rev_type=4"));
    assert!(max_diff(&room, &hall) > 0.001);
    assert!(hall
        .iter()
        .all(|f| f[0].is_finite() && f[1].is_finite() && f[0].abs() < 4.0));
    // 鳴り始めの大きさはルームの 1/3〜3 倍
    let (h, r) = (energy(&hall, 0.0, 0.5), energy(&room, 0.0, 0.5));
    assert!(h > r / 3.0 && h < r * 3.0, "hall {h} room {r}");
    // 2〜3 秒の響きがルームより大きい
    let (h2, r2) = (energy(&hall, 2.0, 3.0), energy(&room, 2.0, 3.0));
    assert!(h2 > r2 * 2.0, "hall {h2} room {r2}");
    // 余韻の見積もりの終わりでは、ほぼ消えている
    let n = hall.len();
    let tail: f32 = hall[n - 4_800..]
        .iter()
        .map(|f| f[0].abs().max(f[1].abs()))
        .fold(0.0, f32::max);
    assert!(tail < 0.01, "tail {tail}");
    // 左右で違う響き（広がりがある）
    let side: f32 = hall.iter().map(|f| (f[0] - f[1]).powi(2)).sum();
    assert!(side > 0.0);
}

/// ホールにシマーを最大まで掛けても、鳴りやむ（自己発振しない）。
#[test]
fn hall_with_shimmer_stays_bounded() {
    let src = "#synth va\nA t120 @1 %rev=100 %rev_size=100 %rev_type=4 %shimmer=100 %release=10 o4 c16 r1 r1 r1 r1";
    let pcm = render(src);
    assert!(pcm
        .iter()
        .all(|f| f[0].is_finite() && f[0].abs() < 4.0 && f[1].abs() < 4.0));
    let late = energy(&pcm, 6.0, 8.0);
    let early = energy(&pcm, 0.5, 2.5);
    assert!(late < early, "late {late} early {early}");
}

/// ルーム・プレートは前の形（5・6）と違う響きで、音量は前とおよそ同じ（`rev_size` 100 で ±4dB。
/// 既定の大きさ 70 では ±0.5dB に合わせてある）。
#[test]
fn fdn_room_and_plate_replace_the_old_forms() {
    for (new, old) in [
        ("%rev_type=0", "%rev_type=5"),
        ("%rev_type=1", "%rev_type=6"),
    ] {
        let (a, b) = (render(&song(new)), render(&song(old)));
        assert!(max_diff(&a, &b) > 0.001, "{new}");
        let db = 10.0 * (energy(&a, 0.1, 2.0) / energy(&b, 0.1, 2.0)).log10();
        assert!(db.abs() < 4.0, "{new}: {db:.2} dB");
    }
}
