//! `@wavetable 名前 [lofi] = 波形の名前 …`：`@wave` の波形を並べたウェーブテーブルを、`va` の
//! `@13` で鳴らす（`@wavetable 名前` が `%wt=9 %wt_slot=…` になる）。
#![cfg(feature = "va")]

use pikopiko::compiler::include::Files;
use pikopiko::synth::WavetableSource;
use pikopiko::CompileOptions;

const SR: u32 = 48_000;

/// `@wave 名前 = …` の行（32 点）。
fn wave(name: &str, f: impl Fn(usize) -> i32) -> String {
    let v: Vec<String> = (0..32).map(|i| f(i).clamp(-128, 127).to_string()).collect();
    format!("@wave {name} = {}\n", v.join(" "))
}

/// サイン波・矩形波・のこぎり波の `@wave`（名前は s・q・w）。
fn waves() -> String {
    wave("s", |i| {
        (120.0 * (std::f32::consts::TAU * i as f32 / 32.0).sin()) as i32
    }) + &wave("q", |i| if i < 16 { 100 } else { -100 })
        + &wave("w", |i| i as i32 * 8 - 124)
}

fn compile(src: &str, files: Option<&Files>) -> (Option<pikopiko::Song>, Vec<String>) {
    let opts = CompileOptions {
        synths: pikopiko::synth::ALL,
        include: files.map(|f| f as &dyn pikopiko::compiler::include::Include),
        ..Default::default()
    };
    let (song, diags) = pikopiko::compile_with(src, &opts);
    (song, diags.iter().map(|d| d.code.to_string()).collect())
}

fn render(src: &str) -> Vec<[f32; 2]> {
    let (song, codes) = compile(src, None);
    assert!(codes.iter().all(|c| c.starts_with('W')), "{codes:?}\n{src}");
    pikopiko::synth::render(&song.unwrap(), SR, 0)
}

fn rms(pcm: &[[f32; 2]]) -> f32 {
    let s = &pcm[SR as usize / 10..SR as usize * 8 / 10];
    (s.iter().map(|f| f[0] * f[0]).sum::<f32>() / s.len() as f32).sqrt()
}

/// 2 回差をとった音（高い倍音ほど大きく残る）の大きさと元の大きさの比（2 乗）。
fn high_share(pcm: &[[f32; 2]]) -> f32 {
    let s = &pcm[SR as usize / 10..SR as usize * 8 / 10];
    let d2: f32 = s
        .windows(3)
        .map(|w| (w[2][0] - 2.0 * w[1][0] + w[0][0]).powi(2))
        .sum();
    d2 / (s.iter().map(|f| f[0] * f[0]).sum::<f32>() + 1e-12)
}

/// 隣り合うサンプルの差の平均を音量で割った値（高い倍音の割合の目安）。
fn brightness(pcm: &[[f32; 2]]) -> f32 {
    let s = &pcm[SR as usize / 10..SR as usize * 8 / 10];
    let diff: f32 = s.windows(2).map(|w| (w[1][0] - w[0][0]).abs()).sum();
    diff / (s.iter().map(|f| f[0].abs()).sum::<f32>() + 1e-9)
}

const VOICE: &str = "%voices=1 %cutoff=127";

#[test]
fn frames_follow_the_waves_and_wt_pos_moves_between_them() {
    let head = format!("#synth va\n{}@wavetable t = s q\n", waves());
    let at = |pos: u32| {
        render(&format!(
            "{head}A t120 @13 {VOICE} @wavetable t %wt_pos={pos} o4 a2"
        ))
    };
    let first = at(0);
    let last = at(100);
    // 最初の列は `@wave s` を `%wt=8` で鳴らしたのと同じ大きさ・明るさ（同じ倍音で組み直す）
    let memory = render(&format!(
        "{head}A t120 @13 {VOICE} %wt=8 @wave s o4 a2\nB @wavetable t r1"
    ));
    let (a, b) = (rms(&first), rms(&memory));
    assert!(a > 0.02 && (a / b - 1.0).abs() < 0.1, "{a} / {b}");
    assert!((brightness(&first) / brightness(&memory) - 1.0).abs() < 0.1);
    // 最後の列（矩形）は明るい
    assert!(
        brightness(&last) > brightness(&first) * 1.5,
        "{} / {}",
        brightness(&last),
        brightness(&first)
    );
}

#[test]
fn lofi_keeps_the_staircase_harmonics() {
    let head = format!(
        "#synth va\n{}@wavetable smooth = w s\n@wavetable rough lofi = w s\n",
        waves()
    );
    let smooth = render(&format!(
        "{head}A t120 @13 {VOICE} @wavetable smooth o2 a2\nB @wavetable rough r1"
    ));
    let rough = render(&format!(
        "{head}A t120 @13 {VOICE} @wavetable rough o2 a2\nB @wavetable smooth r1"
    ));
    // 階段の角が作る高い倍音（16 次より上）がある
    assert!(
        high_share(&rough) > high_share(&smooth) * 3.0,
        "{} / {}",
        high_share(&rough),
        high_share(&smooth)
    );
}

#[test]
fn tables_take_free_slots_when_first_used() {
    let d = std::env::temp_dir().join(format!("pikopiko-wtdef-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let pcm: Vec<[f32; 2]> = (0..2048 * 2)
        .map(|i| {
            let v = (std::f32::consts::TAU * i as f32 / 2048.0).sin() * 0.5;
            [v, v]
        })
        .collect();
    std::fs::write(
        d.join("t.wav"),
        pikopiko::export::wav::encode_pcm16(&pcm, 44_100),
    )
    .unwrap();
    let files = Files::new(&d);
    let src = format!(
        "#synth va\n#wavetable 0 \"t.wav\"\n{}@wavetable a = s q\n@wavetable unused = q s\n@wavetable b lofi = w q s\n\
         A @13 @wavetable b c @wavetable a c @wavetable b c",
        waves()
    );
    let (song, codes) = compile(&src, Some(&files));
    std::fs::remove_dir_all(&d).ok();
    // 使っていない定義は警告だけで、スロットを使わない
    assert_eq!(codes, ["W0105"], "{codes:?}");
    let tables: Vec<(u8, String, bool)> = song
        .unwrap()
        .synth
        .wavetables
        .iter()
        .map(|a| match &a.source {
            WavetableSource::Wav { path, .. } => (a.slot, path.clone(), false),
            WavetableSource::Waves { name, lofi, waves } => {
                assert!(waves.len() >= 2);
                (a.slot, name.clone(), *lofi)
            }
        })
        .collect();
    // `#wavetable` の 0 を避け、初めて使った順に 1・2
    assert_eq!(
        tables,
        [
            (0, "t.wav".into(), false),
            (1, "b".into(), true),
            (2, "a".into(), false)
        ]
    );
}

#[test]
fn diagnostics() {
    let head = format!("#synth va\n{}", waves());
    let codes = |body: &str| compile(&format!("{head}{body}"), None).1;
    // 誤りだけ（使っていない波形の警告は除く）
    let errors = |body: &str| -> Vec<String> {
        codes(body)
            .into_iter()
            .filter(|c| c.starts_with('E'))
            .collect()
    };
    // 定義していない表・表に並べた定義していない波形
    assert_eq!(errors("A @13 @wavetable nope c"), ["E0409"]);
    assert_eq!(
        errors("@wavetable t = s nope\nA @13 @wavetable t c"),
        ["E0409"]
    );
    // 波形が 1 枚だけ・名前として読めない語
    assert_eq!(errors("@wavetable t = s\nA @13 @wavetable t c"), ["E0223"]);
    assert_eq!(
        errors("@wavetable t = s q+\nA @13 @wavetable t c"),
        ["E0223"]
    );
    // 使わない定義は W0105。表に並べただけの波形は「使った」と数える
    assert_eq!(codes("@wavetable t = s q\nA @13 @wavetable t c"), ["W0105"]); // w だけが使われていない
    assert_eq!(codes("@wavetable t = s q w\nA @13 c"), ["W0105"; 4]);
    // スロットは 8 つまで
    let mut many = String::new();
    let mut use_all = String::from("A @13");
    for n in 0..9 {
        many.push_str(&format!("@wavetable t{n} = s q\n"));
        use_all.push_str(&format!(" @wavetable t{n} c"));
    }
    assert_eq!(errors(&format!("{many}{use_all}")), ["E0605"]);
    // ウェーブテーブルを持たない音源では何もしない（警告は 1 回だけ）
    let (song, c) = compile(
        &format!(
            "#synth ay\n{}@wavetable t = s q w\nA @wavetable t c @wavetable t c",
            waves()
        ),
        None,
    );
    assert!(song.is_some());
    assert_eq!(c, ["W0116"]);
}
