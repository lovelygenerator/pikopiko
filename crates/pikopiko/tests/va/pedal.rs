//! `va` のダンパーペダル（`%pedal`）と、重ねた音のそろえ方（`%poly_norm`、2 ページ目の番号 256）。
//! ペダルを踏んでいる間は離した音が鳴り続け、上げると消えること、`%poly_norm` が
//! 2 ページ目の番号でも MML から効くことを確かめる。
#![cfg(feature = "va")]

const SR: u32 = 48_000;

fn render(src: &str) -> Vec<f32> {
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    pikopiko::synth::render(&song.unwrap(), SR, 0)
        .iter()
        .map(|f| 0.5 * (f[0] + f[1]))
        .collect()
}

fn rms(p: &[f32], from: f32, to: f32) -> f32 {
    let a = (from * SR as f32) as usize;
    let b = ((to * SR as f32) as usize).min(p.len());
    (p[a..b].iter().map(|x| x * x).sum::<f32>() / (b - a) as f32).sqrt()
}

/// 音が鳴り続ける素直な設定（ポリフォニック、sustain 100、離すと速く消える）。
const BASE: &str = "#synth va\nA t120 @0 %poly=1 %cutoff=127 %attack=1 %decay=255 %sustain=100 %release=20 %rev=0 o4 v15";

#[test]
fn pedal_keeps_released_notes_sounding_until_it_is_lifted() {
    // c を 1/4 だけ弾いて離し、2 小節（4 秒）ぶん待つ。ペダルは 2.5 秒の所で上げる
    let on = render(&format!("{BASE} %pedal=1 c4 r1 %pedal=0 r1 r1"));
    let off = render(&format!("{BASE} c4 r1 r1 r1 r1"));
    let held = rms(&on, 1.0, 2.4);
    assert!(held > 0.02, "ペダルの間は鳴り続ける: {held}");
    assert!(rms(&off, 1.0, 2.4) < held * 0.05, "ペダルなしは消える");
    assert!(
        rms(&on, 3.5, 4.5) < held * 0.05,
        "ペダルを上げると消える: {}",
        rms(&on, 3.5, 4.5)
    );
}

#[test]
fn pedal_works_in_mono_and_paraphonic_too() {
    // 一般的なシンセと同じく、単音（とパラフォニックの和音）でもペダルが効く：離した音はペダルを上げるまで鳴り続ける
    for (mode, notes) in [("%poly=0", "c4"), ("%poly=0", "'c e g'4")] {
        let base = BASE.replace("%poly=1", mode);
        let on = render(&format!("{base} %pedal=1 {notes} r1 %pedal=0 r1 r1"));
        let off = render(&format!("{base} {notes} r1 r1 r1 r1"));
        let held = rms(&on, 1.0, 2.4);
        assert!(held > 0.02, "{notes}: ペダルの間は鳴り続ける: {held}");
        assert!(
            rms(&off, 1.0, 2.4) < held * 0.05,
            "{notes}: ペダルなしは消える"
        );
        assert!(
            rms(&on, 3.5, 4.5) < held * 0.05,
            "{notes}: ペダルを上げると消える"
        );
    }
    // 単音で保っている間に次の音を弾くと、その音を新しく鳴らす（保っていた印は消え、次の音の離し方は普通どおり）
    let base = BASE.replace("%poly=1", "%poly=0");
    let p = render(&format!("{base} %pedal=1 c4 r4 %pedal=0 e4 r1 r1"));
    assert!(
        rms(&p, 2.5, 3.5) < rms(&p, 1.05, 1.4) * 0.05,
        "e は離すと消える"
    );
}

#[test]
fn pedal_down_notes_stack_without_new_gate() {
    // ペダルを踏んだまま c → e と弾くと、c も鳴り続けるので 2 音ぶん大きい
    let one = render(&format!("{BASE} %poly_norm=0 %pedal=1 e4 r1"));
    let two = render(&format!("{BASE} %poly_norm=0 %pedal=1 c4 e4 r1"));
    assert!(rms(&two, 1.5, 1.9) > rms(&one, 1.5, 1.9) * 1.2);
}

#[test]
fn poly_norm_is_read_from_the_second_page() {
    // 3 音の和音：100 は √3 分の 1、0 は割らない（音は相関するので比は √3 より小さい）。
    // 番号 256（2 ページ目）が効いている
    let norm = render(&format!("{BASE} %poly_norm=100 'c e g'1"));
    let raw = render(&format!("{BASE} %poly_norm=0 'c e g'1"));
    let ratio = rms(&raw, 0.5, 1.5) / rms(&norm, 0.5, 1.5);
    assert!((1.2..1.8).contains(&ratio), "比 {ratio}");
}

/// `reso` を足した分（足さない音との差）の大きさ。
fn reso_added(extra: &str, from: f32, to: f32) -> f32 {
    let plain = render(&format!("{BASE} {extra} o2 e4 r1 r1"));
    let reso = render(&format!("{BASE} %reso=100 {extra} o2 e4 r1 r1"));
    let n = plain.len().min(reso.len());
    let diff: Vec<f32> = reso[..n]
        .iter()
        .zip(&plain[..n])
        .map(|(a, b)| a - b)
        .collect();
    rms(&diff, from, to)
}

#[test]
fn resonance_rings_on_related_strings_while_the_pedal_is_down() {
    // 低い e を弾いてペダルを踏んでいる間は、共鳴が足される（差は共鳴だけ）
    let with_pedal = reso_added("%pedal=1", 0.6, 3.0);
    assert!(with_pedal > 0.001, "共鳴が足される: {with_pedal}");
}

#[test]
fn resonance_without_the_pedal_is_small_after_the_key_is_released() {
    // ペダルなしでは、鍵を離した後はダンパーが下りて、共鳴はごくわずか。ペダルありに比べて十分小さい
    let with_pedal = reso_added("%pedal=1", 1.0, 3.0);
    let without = reso_added("", 1.0, 3.0);
    assert!(
        without < with_pedal * 0.1,
        "ペダルなし {without} / ペダルあり {with_pedal}"
    );
}

#[test]
fn a_held_key_keeps_its_string_free() {
    // 鍵を押さえている間は、ペダルがなくてもその弦は共鳴する（離した後より大きい）
    let held = render(&format!("{BASE} %reso=100 o2 e1 r1"));
    let plain = render(&format!("{BASE} o2 e1 r1"));
    let n = held.len().min(plain.len());
    let diff: Vec<f32> = held[..n]
        .iter()
        .zip(&plain[..n])
        .map(|(a, b)| a - b)
        .collect();
    let during = rms(&diff, 0.5, 1.5);
    let after = rms(&diff, 3.0, 4.0);
    assert!(
        during > after * 3.0,
        "押さえている間 {during} / 離した後 {after}"
    );
}
