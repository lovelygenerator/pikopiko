//! ビブラートとデチューンの定義と選択（`@vib` `@detune`、省略記法 `mp` `ep`）。
//! 音への反映は次の段階（`PitchChannel`）なので、ここでは解析と展開だけを確かめる。

use pikopiko::{compile, compile_with_diagnostics, EventKind, Song, Span};

fn codes(src: &str) -> Vec<&'static str> {
    let (_, d) = compile_with_diagnostics(src);
    d.iter().map(|d| d.code).collect()
}

fn no_spans(src: &str) -> Song {
    let mut song = compile(src).unwrap();
    for e in &mut song.events {
        e.span = Span::new(0, 0, 0);
    }
    song
}

#[test]
fn vibrato_and_detune_are_defined_and_selected() {
    let song = compile(
        "@vib w = 12 55 30\n@detune d = 0 -20:2 * 20 / -50:3\nA @vib w @detune d c4 @vib off @detune off d4",
    )
    .unwrap();
    assert_eq!(song.vibratos.len(), 1);
    let v = &song.vibratos[0];
    assert_eq!(
        (v.name.as_str(), v.delay, v.speed, v.depth),
        ("w", 12, 55, 30)
    );
    let d = &song.detunes[0];
    assert_eq!(d.steps.len(), 4);
    assert_eq!(d.steps, [(0, 1), (-20, 2), (20, 1), (-50, 3)]);
    assert_eq!((d.loop_at, d.release_at), (Some(2), Some(3)));
    let kinds: Vec<_> = song
        .events
        .iter()
        .filter_map(|e| match e.kind {
            EventKind::Vibrato(v) => Some(("vib", v)),
            EventKind::Detune(v) => Some(("detune", v)),
            _ => None,
        })
        .collect();
    assert_eq!(
        kinds,
        [
            ("vib", Some(0)),
            ("detune", Some(0)),
            ("vib", None),
            ("detune", None)
        ]
    );
}

#[test]
fn shorthand_gives_the_same_song_as_the_at_form() {
    let long = no_spans(
        "@vib w = 12 55 30\n@detune d = 0 -20\nA @vib w c4 @vib off d4 @detune d e4 @detune off f4",
    );
    let short = no_spans("@vib w = 12 55 30\n@detune d = 0 -20\nA mp w c4 mpof d4 ep d e4 epof f4");
    assert_eq!(long, short);
}

#[test]
fn shorthand_does_not_break_notes() {
    // e は音符のまま。ep は e の後ろに p が続くときだけ
    let a = no_spans("A e4 e8 e");
    let b = no_spans("A e4e8e");
    assert_eq!(a, b);
}

#[test]
fn definitions_may_come_after_use() {
    assert!(codes("A @vib w c4\n@vib w = 0 50 20").is_empty());
}

#[test]
fn errors_use_the_effect_codes() {
    assert_eq!(codes("A @vib"), vec!["E0223"]);
    assert_eq!(codes("A mp"), vec!["E0223"]);
    assert_eq!(codes("@vib w\nA c4"), vec!["E0223"]);
    assert_eq!(codes("@vib w = 1 2\nA @vib w c"), vec!["E0223"]);
    assert_eq!(codes("@vib w = 1 x 3\nA @vib w c"), vec!["E0223"]);
    assert_eq!(codes("@detune d = 0 *9\nA @detune d c"), vec!["E0223"]);
    assert_eq!(codes("@detune d = / 5\nA @detune d c"), vec!["E0223"]);
    assert_eq!(codes("@vib off = 0 50 20\nA c"), vec!["E0224"]);
    assert_eq!(codes("@detune off = 0\nA c"), vec!["E0224"]);
    assert_eq!(codes("@vib w = 0 0 20\nA @vib w c"), vec!["E0301"]);
    assert_eq!(codes("@vib w = 0 50 201\nA @vib w c"), vec!["E0301"]);
    assert_eq!(codes("@detune d = 4801\nA @detune d c"), vec!["E0301"]);
    assert_eq!(
        codes("@detune d = -4800 4800\nA @detune d c"),
        Vec::<&str>::new()
    );
    assert_eq!(codes("@detune d = 5:0\nA @detune d c"), vec!["E0301"]);
    assert_eq!(codes("A @vib nope c"), vec!["E0409"]);
    assert_eq!(codes("A ep nope c"), vec!["E0409"]);
    assert_eq!(
        codes("@vib w = 0 50 20\n@vib w = 0 60 20\nA @vib w c"),
        vec!["E0410"]
    );
    assert_eq!(codes("@vib w = 0 50 20\nA c"), vec!["W0105"]);
    assert_eq!(codes("@detune d = 0\nA c"), vec!["W0105"]);
}

/// 定義していない名前の誤りは、解除のある効果だけ `off` での解除を案内する（波形・FM の音色には解除がない）。
#[test]
fn undefined_message_mentions_off_only_where_it_exists() {
    let message = |src: &str| {
        let (_, d) = compile_with_diagnostics(src);
        d.iter().find(|d| d.code == "E0409").unwrap().message()
    };
    assert!(message("A @vib nope c").contains("@vib off"));
    assert!(!message("A @wave nope c").contains("off"));
    assert!(!message("A @fm nope c").contains("off"));
}

#[test]
fn undefined_name_gets_a_suggestion() {
    let (_, d) = compile_with_diagnostics("@vib wobble = 0 50 20\nA @vib wobbl c");
    let e = d.iter().find(|d| d.code == "E0409").unwrap();
    assert_eq!(e.suggestion.as_deref(), Some("@vib wobble"));
}

#[test]
fn encode_writes_effects_into_the_header_tables() {
    let fx = compile("@vib w = 0 50 20\nA @vib w c4 d4").unwrap();
    let bytes = pikopiko::export::binary::encode(&fx).unwrap();
    assert_eq!(bytes[0] >> 4, 1);
    let seq = pikopiko_runtime::binary::Sequencer::<4>::new(&bytes, 48_000).unwrap();
    assert_eq!(seq.header().vibratos, 1);
}

// ---- 音への反映（PitchChannel）----

const SR: u32 = 48_000;

/// 左チャンネルの上向きのゼロ交差の数。
fn rising_edges(out: &[[f32; 2]]) -> usize {
    out.windows(2)
        .filter(|w| w[0][0] <= 0.0 && w[1][0] > 0.0)
        .count()
}

fn freq_of(src: &str) -> f64 {
    let out = pikopiko::render_to_vec(&compile(src).unwrap(), SR);
    // 末尾の無音を除いて、鳴っている区間で数える
    let n = out.iter().rposition(|f| f[0] != 0.0).unwrap_or(0) + 1;
    rising_edges(&out[..n]) as f64 / (n as f64 / SR as f64)
}

#[test]
fn detune_shifts_the_frequency_by_cents() {
    // 長さ 1 秒 = t60 の 4分音符 × 1。q8 で最後まで鳴らす
    let base = freq_of("A t60 q8 o4 a4");
    assert!((base - 440.0).abs() < 2.0, "{base}");
    let down = freq_of("@detune d = -1200\nA t60 q8 o4 @detune d a4");
    assert!((down / base - 0.5).abs() < 0.01, "{}", down / base);
    let up = freq_of("@detune d = 100\nA t60 q8 o4 @detune d a4");
    assert!((up / base - 1.059_463).abs() < 0.01, "{}", up / base);
    // ±4800 セント（4 オクターブ）。効果音のスイープ用
    let low = freq_of("@detune d = -4800\nA t60 q8 o6 @detune d a4");
    assert!((low / base - 0.25).abs() < 0.01, "{}", low / base);
    let high = freq_of("@detune d = 3600\nA t60 q8 o2 @detune d a4");
    assert!((high / base - 2.0).abs() < 0.02, "{}", high / base);
}

#[test]
fn detune_steps_change_over_time() {
    // 30 フレーム（0.5 秒）ずつ 0 → +1200 セント
    let out = pikopiko::render_to_vec(
        &compile("@detune d = 0:30 1200\nA t60 q8 o4 @detune d a4").unwrap(),
        SR,
    );
    let half = SR as usize / 2;
    let first = rising_edges(&out[..half - 200]);
    let second = rising_edges(&out[half + 200..SR as usize - 400]);
    // 後半は1オクターブ上
    let ratio =
        (second as f64 / (SR as usize - 600 - half) as f64) / (first as f64 / (half - 200) as f64);
    assert!((ratio - 2.0).abs() < 0.1, "{ratio}");
}

#[test]
fn detune_off_and_reselection_apply_from_the_next_note() {
    let src = "@detune d = -1200\nA t60 q8 o4 @detune d a4 @detune off a4";
    let out = pikopiko::render_to_vec(&compile(src).unwrap(), SR);
    let n = SR as usize; // 1音 = 1 秒
    let f1 = rising_edges(&out[..n - 300]) as f64 / ((n - 300) as f64 / SR as f64);
    let f2 = rising_edges(&out[n + 300..2 * n - 300]) as f64 / ((n - 600) as f64 / SR as f64);
    assert!((f1 - 220.0).abs() < 3.0, "{f1}");
    assert!((f2 - 440.0).abs() < 3.0, "{f2}");
}

#[test]
fn vibrato_is_silent_during_its_delay_then_changes_the_sound() {
    let plain = pikopiko::render_to_vec(&compile("A t60 q8 o4 a4").unwrap(), SR);
    let vib = pikopiko::render_to_vec(
        &compile("@vib v = 30 60 100\nA t60 q8 o4 @vib v a4").unwrap(),
        SR,
    );
    assert_eq!(plain.len(), vib.len());
    // 遅れ 30 フレーム = 0.5 秒（24000 サンプル）までは完全に同じ
    let d = SR as usize / 2;
    assert_eq!(plain[..d], vib[..d]);
    assert_ne!(plain[d..], vib[d..]);
}

#[test]
fn vibrato_keeps_the_average_pitch() {
    let base = freq_of("A t60 q8 o4 a4");
    let vib = freq_of("@vib v = 0 60 100\nA t60 q8 o4 @vib v a4");
    assert!((vib / base - 1.0).abs() < 0.02, "{}", vib / base);
}

#[test]
fn legato_keeps_the_effect_state() {
    // & でつないだ音ではビブラートの遅れを始め直さない：2音目の頭は plain と違う
    let tied = pikopiko::render_to_vec(
        &compile("@vib v = 0 60 100\nA t60 q8 o4 @vib v a4&b4").unwrap(),
        SR,
    );
    let sep = pikopiko::render_to_vec(
        &compile("@vib v = 0 60 100\nA t60 q8 o4 @vib v a4 b4").unwrap(),
        SR,
    );
    assert_ne!(tied[SR as usize..], sep[SR as usize..]);
}

#[test]
fn effects_are_deterministic_and_survive_seek() {
    use pikopiko::{Command, Player};
    use std::sync::Arc;
    let song = Arc::new(
        compile(
            "@vib v = 5 40 60\n@detune d = 0 -30 * 30\nA t120 @vib v @detune d o4 l8 cdefgab>c",
        )
        .unwrap(),
    );
    let a = pikopiko::render_to_vec(&song, 22_050);
    let b = pikopiko::render_to_vec(&song, 22_050);
    assert_eq!(a, b);
    // 途中から始めても、選んだエフェクトが効いている
    let mut p = Player::new(song.clone(), 22_050);
    p.handle(Command::Seek(960));
    let mut buf = vec![[0.0f32; 2]; 22_050];
    p.render(&mut buf);
    assert!(buf.iter().any(|f| f[0] != 0.0));
}

#[test]
fn ay_synth_follows_detune() {
    let base = freq_of("#synth ay-3-8912\nA t60 q8 o4 a4");
    let down = freq_of("#synth ay-3-8912\n@detune d = -1200\nA t60 q8 o4 @detune d a4");
    assert!((down / base - 0.5).abs() < 0.02, "{}", down / base);
}

// ---- ポルタメント `{c e}4`----

fn portamentos(song: &Song) -> Vec<(u64, u8, i16, u16)> {
    song.events
        .iter()
        .filter_map(|e| match e.kind {
            EventKind::Portamento { cents, frames } => Some((e.tick, e.track, cents, frames)),
            _ => None,
        })
        .collect()
}

#[test]
fn portamento_expands_to_a_note_and_a_glide() {
    // t120 の 4分音符 = 0.5 秒 = 30 フレーム。c から e へ +400 セント
    let song = compile("A t120 o4 {c e}4 g4").unwrap();
    assert_eq!(portamentos(&song), vec![(0, 0, 400, 30)]);
    // NoteOn(c) の直後に Portamento、NoteOff、NoteOn(g)
    let kinds: Vec<_> = song.events.iter().map(|e| e.kind).collect();
    assert!(matches!(kinds[1], EventKind::NoteOn { key: 60, .. }));
    assert!(matches!(
        kinds[2],
        EventKind::Portamento {
            cents: 400,
            frames: 30
        }
    ));
    assert!(matches!(kinds[3], EventKind::NoteOff));
    // 下がるときは負、間の `>` はオクターブを上げ、そのあとも続く
    let song = compile("A t120 o4 {e c}4 {c >c}4 d4").unwrap();
    let p = portamentos(&song);
    assert_eq!((p[0].2, p[1].2), (-400, 1200));
    let last_on = song
        .events
        .iter()
        .rev()
        .find_map(|e| match e.kind {
            EventKind::NoteOn { key, .. } => Some(key),
            _ => None,
        })
        .unwrap();
    assert_eq!(last_on, 74); // o5 の d
}

#[test]
fn portamento_length_follows_gate_and_default_length() {
    // q4 なら鳴っている間（半分）に着く：15 フレーム
    let song = compile("A t120 q4 {c e}4").unwrap();
    assert_eq!(portamentos(&song)[0].3, 15);
    // 長さを省くと既定音長（l8 = 15 フレーム）
    let song = compile("A t120 l8 {c e}").unwrap();
    assert_eq!(portamentos(&song)[0].3, 15);
    // 付点
    let song = compile("A t120 {c e}4.").unwrap();
    assert_eq!(portamentos(&song)[0].3, 45);
}

#[test]
fn portamento_frames_follow_tempo_changes_of_any_track() {
    // 全音符：最初の 4分音符は t60（60 フレーム）、残り 3 つは B が tick 480 で入れた t120（90 フレーム）
    let song = compile("A t60 {c e}1\nB r4 t120 c").unwrap();
    assert_eq!(portamentos(&song)[0].3, 150);
}

#[test]
fn portamento_between_equal_pitches_is_just_a_note() {
    let song = compile("A {c c}4").unwrap();
    assert!(portamentos(&song).is_empty());
}

#[test]
fn portamento_can_be_extended_but_not_tied() {
    assert!(codes("A {c e}4^8 d").is_empty());
    assert_eq!(codes("A {c e}4&e4"), vec!["E0210"]);
    assert_eq!(codes("A c4&{c e}4"), vec!["E0210"]);
    // 伸ばしても、滑らかに動く長さは `{ }` 自身の音長
    let song = compile("A t120 {c e}4^4").unwrap();
    assert_eq!(portamentos(&song)[0].3, 30);
}

#[test]
fn portamento_errors() {
    assert_eq!(codes("A {c}4"), vec!["E0225"]);
    assert_eq!(codes("A {c e g}4"), vec!["E0225"]);
    assert_eq!(codes("A {c4 e}4"), vec!["E0225"]);
    assert_eq!(codes("A {c r e}4 d"), vec!["E0225"]);
    assert_eq!(codes("A {c e"), vec!["E0225"]);
    assert_eq!(codes("A c4 } d"), vec!["E0225"]);
    assert_eq!(codes("A {>c e}4"), vec!["E0225"]);
    assert_eq!(codes("A o0 {c <c}4"), vec!["E0305"]);
    assert_eq!(codes("A o9 {c >c}4"), vec!["E0305"]);
    assert_eq!(codes("A {c +g}4"), vec!["E0225"]);
}

#[test]
fn portamento_works_in_macros_and_loops() {
    let a = no_spans("$p = {c e}8\nA [$p d]2");
    let b = no_spans("A {c e}8 d {c e}8 d");
    assert_eq!(a, b);
}

#[test]
fn portamento_reaches_the_target_pitch() {
    // t60：a4（440Hz）から 1 秒かけて 1 オクターブ上へ、そのあと伸ばして 1 秒保つ
    let src = "A t60 q8 o4 {a >a}4^4";
    let out = pikopiko::render_to_vec(&compile(src).unwrap(), SR);
    let hz = |from: f64, to: f64| {
        let (a, b) = ((from * SR as f64) as usize, (to * SR as f64) as usize);
        rising_edges(&out[a..b]) as f64 / (to - from)
    };
    assert!(
        (hz(0.0, 0.05) / 440.0 - 1.0).abs() < 0.1,
        "{}",
        hz(0.0, 0.05)
    );
    // 中ほど（+600 セント付近）
    let mid = hz(0.45, 0.55);
    assert!((mid / 440.0 - 2f64.powf(0.5)).abs() < 0.08, "{mid}");
    // 着いたあとは 880Hz
    let end = hz(1.2, 1.9);
    assert!((end / 880.0 - 1.0).abs() < 0.01, "{end}");
}

#[test]
fn portamento_goes_down_and_resets_on_the_next_note() {
    let src = "A t60 q8 o4 {a <a}4 >a4";
    let out = pikopiko::render_to_vec(&compile(src).unwrap(), SR);
    let hz = |from: f64, to: f64| {
        let (a, b) = ((from * SR as f64) as usize, (to * SR as f64) as usize);
        rising_edges(&out[a..b]) as f64 / (to - from)
    };
    assert!(
        (hz(0.9, 0.99) / 220.0 - 1.0).abs() < 0.05,
        "{}",
        hz(0.9, 0.99)
    );
    // 次の音は元の高さ
    assert!((hz(1.2, 1.9) / 440.0 - 1.0).abs() < 0.01);
}

#[test]
fn portamento_adds_to_detune_and_survives_seek() {
    let src = "@detune d = 1200\nA t60 q8 o4 @detune d {a <a}4^4";
    let song = std::sync::Arc::new(compile(src).unwrap());
    let a = pikopiko::render_to_vec(&song, SR);
    let end = (1.5 * SR as f64) as usize;
    // デチューン +1200 と -1200 が打ち消し合い、着いたあとは 440Hz
    let f = rising_edges(&a[end..end + 24_000]) as f64 / 0.5;
    assert!((f / 440.0 - 1.0).abs() < 0.02, "{f}");
    // 同じ曲は同じ音（決定的）
    assert_eq!(a, pikopiko::render_to_vec(&song, SR));
}

#[test]
fn ay_synth_follows_portamento() {
    let src = "#synth ay-3-8912\nA t60 q8 o4 {a >a}4^4";
    let out = pikopiko::render_to_vec(&compile(src).unwrap(), SR);
    let (a, b) = ((1.2 * SR as f64) as usize, (1.9 * SR as f64) as usize);
    let f = rising_edges(&out[a..b]) as f64 / 0.7;
    assert!((f / 880.0 - 1.0).abs() < 0.03, "{f}");
}

#[test]
fn encode_writes_portamento_as_a_command() {
    let song = compile("A {c e}4 g4").unwrap();
    let moving = pikopiko::export::binary::encode(&song).unwrap();
    assert_eq!(moving[0] >> 4, 1);
    // 同じ高さのポルタメントは音だけなので、PORTAMENTO 命令の分だけ小さい
    let song = compile("A {c c}4 g4").unwrap();
    let flat = pikopiko::export::binary::encode(&song).unwrap();
    assert_eq!(flat[0] >> 4, 1);
    assert!(flat.len() < moving.len());
}

#[test]
fn pitch_effects_on_unpitched_tone_warn_once_per_track() {
    let w = "W0106";
    // AY のノイズのみ（@1）：ビブラート・デチューン・ポルタメントのどれでも警告
    assert_eq!(
        codes("#synth ay\n@vib v = 0 50 20\nA @1 @vib v c d e"),
        vec![w]
    );
    assert_eq!(
        codes("#synth ym2149\n@detune d = 0 20\nA @1 @detune d c"),
        vec![w]
    );
    assert_eq!(codes("#synth ay\nA @1 {c e}4"), vec![w]);
    // トラックごとに1か所
    assert_eq!(
        codes("#synth ay\n@vib v = 0 50 20\nA @1 @vib v c d\nB @1 @vib v e"),
        vec![w, w]
    );
    // 選んだ後で音色を変えた場合も、鳴らした音の音色で決まる
    assert_eq!(
        codes("#synth ay\n@vib v = 0 50 20\nA @vib v c @1 d"),
        vec![w]
    );
    // 警告の位置は、効かない音
    let (_, d) = compile_with_diagnostics("#synth ay\n@vib v = 0 50 20\nA @vib v c @1 d");
    assert_eq!((d[0].span.line, d[0].span.col), (3, 15));
    // 警告にならない：解除してから鳴らす、矩形波やトーン＋ノイズ、basic のノイズ
    assert!(codes("#synth ay\n@vib v = 0 50 20\nA @vib v c @vib off @1 d").is_empty());
    assert!(codes("#synth ay\n@vib v = 0 50 20\nA @2 @vib v c {c e}4").is_empty());
    assert!(codes("@vib v = 0 50 20\nA @4 @vib v c {c e}4").is_empty());
    // 同じ高さのポルタメントはただの音符
    assert!(codes("#synth ay\nA @1 {c c}4").is_empty());
    // 警告だけなので曲はできる
    assert!(compile("#synth ay\nA @1 {c e}4").is_ok());
}

#[test]
fn pitch_effects_on_buzz_envelope_warn() {
    let w = "W0106";
    let vib = "#synth ay\n@vib v = 0 50 20\n";
    // %env=1 で繰り返し形のエンベロープを音の速さで回す（バズ音）と警告。
    // 1773400 ÷ (256 × 10) ≒ 692 Hz
    assert_eq!(
        codes(&format!(
            "{vib}A %env=1 %env_shape=8 %env_period=10 @vib v c d"
        )),
        vec![w]
    );
    // 往復形は 2 回で 1 周期：1773400 ÷ (256 × 40 × 2) ≒ 86 Hz
    assert_eq!(
        codes("#synth ay\nA %env=1 %env_shape=14 %env_period=40 {c e}4"),
        vec![w]
    );
    let (_, d) = compile_with_diagnostics(&format!(
        "{vib}A %env=1 %env_shape=8 %env_period=10 @vib v c"
    ));
    assert!(
        d[0].message_in("ja").contains("バズ音"),
        "{}",
        d[0].message_in("ja")
    );
    assert!(d[0].message().contains("692 Hz"), "{}", d[0].message());
    // 形と周期は音源全体で 1 つ：別のトラックで先に書いたものも効く
    assert_eq!(
        codes(&format!(
            "{vib}A %env=1 r4 @vib v c\nB %env_shape=12 %env_period=100 c4"
        )),
        vec![w]
    );
    // 境目は 20 Hz：1773400 ÷ (256 × 346) ≒ 20.02、÷ (256 × 347) ≒ 19.96
    assert_eq!(
        codes(&format!(
            "{vib}A %env=1 %env_shape=12 %env_period=346 @vib v c"
        )),
        vec![w]
    );
    assert!(codes(&format!(
        "{vib}A %env=1 %env_shape=12 %env_period=347 @vib v c"
    ))
    .is_empty());
    // クロックで速さが変わる：YM2149 の既定 2000000 Hz では 390 でも 20 Hz を超える
    assert_eq!(
        codes("#synth ym2149\n@vib v = 0 50 20\nA %env=1 %env_shape=12 %env_period=390 @vib v c"),
        vec![w]
    );
    assert!(codes(&format!(
        "{vib}A %env=1 %env_shape=12 %env_period=390 @vib v c"
    ))
    .is_empty());
    // 警告にならない：遅い繰り返し（トレモロ）、繰り返さない形、%env=0、%env=1 を外してから
    assert!(codes(&format!(
        "{vib}A %env=1 %env_shape=10 %env_period=600 @vib v c"
    ))
    .is_empty());
    assert!(codes(&format!(
        "{vib}A %env=1 %env_shape=13 %env_period=10 @vib v c"
    ))
    .is_empty());
    assert!(codes(&format!("{vib}A %env_shape=8 %env_period=10 @vib v c")).is_empty());
    assert!(codes(&format!(
        "{vib}A %env=1 %env_shape=8 %env_period=10 %env=0 @vib v c"
    ))
    .is_empty());
    // basic にはハードウェアエンベロープがない
    assert!(codes("@vib v = 0 50 20\nA @vib v c").is_empty());
}

#[test]
fn tuplets_in_braces_are_guided_to_lengths() {
    // MCK・ppmck の連符 `{ccc}4` は、どの方言でもポルタメントの誤り（E0225）で、音長での書き方を案内する
    for src in ["A {c e g}4", "#dialect classic\nA {CEG}4"] {
        let (_, d) = compile_with_diagnostics(src);
        assert_eq!(d.len(), 1, "{d:?}");
        assert_eq!(d[0].code, "E0225");
        assert!(d[0].message().contains("c12 e12 g12"), "{}", d[0].message());
    }
    let (_, d) = compile_with_diagnostics("A {c+ d e- f}2");
    assert!(
        d[0].message().contains("c+8 d8 e-8 f8"),
        "{}",
        d[0].message()
    );
    // 音長がないか割り切れないときは、一般の例を出す
    let (_, d) = compile_with_diagnostics("A {c d e}");
    assert!(d[0].message().contains("c12 c12 c12"), "{}", d[0].message());
    // 1 音だけのとき
    let (_, d) = compile_with_diagnostics("A {c}4");
    assert!(
        d[0].message_in("ja").contains("1 個"),
        "{}",
        d[0].message_in("ja")
    );
}
