#![cfg(feature = "va")]
use super::util::render;
use pikopiko::synth::va::engine::{param, tone};
use pikopiko::synth::va::VA;

const DEMOS: [&str; 29] = [
    include_str!("../../songs/va/demo_trance.mml"),
    include_str!("../../songs/va/demo_hyper180.mml"),
    include_str!("../../songs/va/demo_presets.mml"),
    include_str!("../../songs/va/demo_future_bass.mml"),
    include_str!("../../songs/va/demo_future_bass_full.mml"),
    include_str!("../../songs/va/demo_trance_full.mml"),
    include_str!("../../songs/va/demo_future_bass_structured.mml"),
    include_str!("../../songs/va/demo_future_bass_finished.mml"),
    include_str!("../../songs/va/demo_hitech190.mml"),
    include_str!("../../songs/va/demo_hitech190_full.mml"),
    include_str!("../../songs/va/demo_hard_bounce.mml"),
    include_str!("../../songs/va/demo_hard_bounce_8bit2va.mml"),
    include_str!("../../songs/va/demo_hitech_fullon152_v1.mml"),
    include_str!("../../songs/va/demo_hitech_fullon152.mml"),
    include_str!("../../songs/va/demo_hitech_fullon152_v3.mml"),
    include_str!("../../songs/va/demo_hitech_fullon_orbital_dawn.mml"),
    include_str!("../../songs/va/demo_hitech_fullon_orbital_dawn_hard.mml"),
    include_str!("../../songs/va/demo_hitech_fullon_neon_chase.mml"),
    include_str!("../../songs/va/demo_hitech_fullon_neon_chase_hard.mml"),
    include_str!("../../songs/va/demo_hitech_fullon_abyssal_signal.mml"),
    include_str!("../../songs/va/demo_hitech_fullon_abyssal_signal_hard.mml"),
    include_str!("../../songs/va/demo_danmaku174.mml"),
    include_str!("../../songs/va/demo_swing160.mml"),
    include_str!("../../songs/va/demo_artcore_glass_requiem.mml"),
    include_str!("../../songs/va/demo_kaiju_appears.mml"),
    include_str!("../../songs/va/demo_kaiju_battle.mml"),
    include_str!("../../songs/va/demo_kaiju_battle_dread.mml"),
    include_str!("../../songs/va/demo_kaiju_battle_dread_slow.mml"),
    include_str!("../../songs/va/demo_drum_bus.mml"),
];

#[test]
fn param_indices_match_spec() {
    let names = [
        (param::CUTOFF, "cutoff"),
        (param::RES, "res"),
        (param::FENV, "fenv"),
        (param::FDECAY, "fdecay"),
        (param::ATTACK, "attack"),
        (param::DECAY, "decay"),
        (param::SUSTAIN, "sustain"),
        (param::RELEASE, "release"),
        (param::DETUNE, "detune"),
        (param::WIDTH, "width"),
        (param::PAN, "pan"),
        (param::GAIN, "gain"),
        (param::DUCK, "duck"),
        (param::REV, "rev"),
        (param::DLY, "dly"),
        (param::DRIVE, "drive"),
        (param::SUB, "sub"),
        (param::FTYPE, "ftype"),
        (param::FSLOPE, "fslope"),
        (param::HPF, "hpf"),
        (param::PW, "pw"),
        (param::LFO_WAVE, "lfo_wave"),
        (param::LFO_RATE, "lfo_rate"),
        (param::LFO_SYNC, "lfo_sync"),
        (param::LFO_DEPTH, "lfo_depth"),
        (param::LFO_DEST, "lfo_dest"),
        (param::LFO_KEY, "lfo_key"),
        (param::VOICES, "voices"),
        (param::OSC2, "osc2"),
        (param::OSC2_OCT, "osc2_oct"),
        (param::OSC2_FINE, "osc2_fine"),
        (param::OSC2_MIX, "osc2_mix"),
        (param::CHO, "cho"),
        (param::DUCK_RELEASE, "duck_release"),
        (param::DLY_STEPS, "dly_steps"),
        (param::DLY_FB, "dly_fb"),
        (param::REV_SIZE, "rev_size"),
        (param::MASTER, "master"),
        (param::BASS_BOOST, "bass_boost"),
        (param::SAT, "sat"),
        (param::CHO_RATE, "cho_rate"),
        (param::CHO_DEPTH, "cho_depth"),
        (param::REV_PRE, "rev_pre"),
        (param::REV_DAMP, "rev_damp"),
        (param::DLY_TONE, "dly_tone"),
        (param::DLY_LOWCUT, "dly_lowcut"),
        (param::DUCK_ATTACK, "duck_attack"),
        (param::SHIMMER, "shimmer"),
        (param::PHASER, "phaser"),
        (param::PH_RATE, "ph_rate"),
        (param::PH_FB, "ph_fb"),
        (param::FLANGER, "flanger"),
        (param::FL_RATE, "fl_rate"),
        (param::FL_FB, "fl_fb"),
        (param::CRUSH_BITS, "crush_bits"),
        (param::CRUSH_RATE, "crush_rate"),
        (param::COMP, "comp"),
        (param::COMP_ATTACK, "comp_attack"),
        (param::COMP_RELEASE, "comp_release"),
        (param::EQ_FREQ, "eq_freq"),
        (param::EQ_GAIN, "eq_gain"),
        (param::EQ_Q, "eq_q"),
        (param::LFO2_WAVE, "lfo2_wave"),
        (param::LFO2_RATE, "lfo2_rate"),
        (param::LFO2_SYNC, "lfo2_sync"),
        (param::LFO2_DEPTH, "lfo2_depth"),
        (param::LFO2_DEST, "lfo2_dest"),
        (param::LFO2_KEY, "lfo2_key"),
        (param::PENV, "penv"),
        (param::PDECAY, "pdecay"),
        (param::FM_RATIO, "fm_ratio"),
        (param::FM_INDEX, "fm_index"),
        (param::FM_ENV, "fm_env"),
        (param::FM_DECAY, "fm_decay"),
        (param::FM_FB, "fm_fb"),
        (param::FORMANT, "formant"),
        (param::VOWEL, "vowel"),
        (param::FORMANT_SHIFT, "formant_shift"),
        (param::GRAIN, "grain"),
        (param::GR_SIZE, "gr_size"),
        (param::GR_POS, "gr_pos"),
        (param::GR_FREEZE, "gr_freeze"),
        (param::GR_TRACK, "gr_track"),
        (param::ORD_GRAIN, "ord_grain"),
    ];
    assert_eq!(VA.params.len(), param::COUNT);
    for (i, name) in names {
        assert_eq!(VA.params[i as usize].name, name);
    }
    // 最初からある分は、トラック単位のパラメータが先、音源全体のパラメータが後に並ぶ。
    // 後から足した分（param::SHIMMER 以降）は番号を変えないよう末尾に足し、scope で区別する
    for (i, p) in VA.params.iter().enumerate().take(param::SHIMMER as usize) {
        let track = i < param::TRACK_COUNT;
        assert_eq!(
            p.scope == pikopiko::synth::Scope::Track,
            track,
            "{}",
            p.name
        );
    }
    let synth_only = [
        usize::from(param::SHIMMER),
        usize::from(param::MST_MBC),
        usize::from(param::MST_MBC_LOW),
        usize::from(param::MST_MBC_HIGH),
        usize::from(param::MST_CRK),
        usize::from(param::MST_CRK_LVL),
        usize::from(param::MST_CRK_BIG),
        usize::from(param::REV_LOW),
        // 2 ページ目（256 番以降）
        usize::from(param::RESO_DECAY),
        usize::from(param::DLY_MODE),
        usize::from(param::DLY_STEPS_R),
        usize::from(param::DLY_FEEL),
        usize::from(param::DLY_WOW),
        usize::from(param::DLY_SAT),
        usize::from(param::REV_TYPE),
        usize::from(param::REV_LEN),
        usize::from(param::SAT_OS),
    ];
    for (i, p) in VA.params.iter().enumerate().skip(param::SHIMMER as usize) {
        let synth = synth_only.contains(&i);
        assert_eq!(
            p.scope == pikopiko::synth::Scope::Synth,
            synth,
            "{}",
            p.name
        );
    }
    assert!(VA.has_tone(tone::HAT));
}

/// この機能の組み合わせで鳴らせる曲か。ショットの中身に `sfx-hd` を使うデモ曲（future bass）は、
/// `sfx-hd` 機能がないと E0501 になるので、`va` 機能だけでテストするときは飛ばす
/// （pre-commit は全部の機能を入れて回すので、そこでは全部の曲を確かめる）。
fn synths_available(src: &str) -> bool {
    cfg!(feature = "sfx-hd") || !src.contains("sfx-hd")
}

#[test]
fn demos_compile_without_diagnostics() {
    for src in DEMOS.into_iter().filter(|s| synths_available(s)) {
        let (song, diags) = pikopiko::synth::compile(src);
        assert!(diags.is_empty(), "{diags:?}");
        assert_eq!(song.unwrap().primary_synth().name, "va");
    }
}

#[test]
fn render_is_deterministic_and_bounded() {
    let src = "#synth va\n\
        A t138 @5 o1 [a4]4\n\
        B @1 %fenv=60 %cutoff=40 %duck=80 %rev=40 %dly=40 o5 l16 [c e g >c<]4\n\
        C @7 %decay=5 o5 [r8 c8]4\n\
        D @6 o4 r4 c4 r4 c4\n\
        E @4 %cutoff=60 o4 c1\n\
        F @0 %drive=60 %sub=80 %bass_boost=12 %sat=60 o2 l8 [r8 e8]4";
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    let song = song.unwrap();
    let a = pikopiko::synth::render(&song, 48_000, 0);
    let b = pikopiko::synth::render(&song, 48_000, 0);
    assert_eq!(a, b);
    assert!(a.len() > 48_000);
    assert!(a.iter().flatten().all(|s| s.is_finite() && s.abs() <= 1.0));
    assert!(a.iter().flatten().any(|s| s.abs() > 0.05));
}

#[test]
fn solo_renders_only_one_track() {
    let src = "#synth va\nA t138 @5 o1 [a4]4\nB @3 o4 c1";
    let song = pikopiko::synth::compile(src).0.unwrap();
    let all = pikopiko::synth::render(&song, 48_000, 0);
    let kick = pikopiko::synth::va::render_solo(&song, 48_000, 0, Some(0));
    assert_eq!(all.len(), kick.len());
    assert_ne!(all, kick);
}

#[test]
fn builtin_synths_still_work() {
    let (song, diags) = pikopiko::synth::compile("#synth ay\nA t120 o4 l8 cdef");
    assert!(diags.is_empty(), "{diags:?}");
    assert!(!pikopiko::synth::render(&song.unwrap(), 48_000, 0).is_empty());
}

#[test]
fn bpm_option_is_gone() {
    // テンポは曲から受け取るので、#synth va のオプションは無い
    let (_, diags) = pikopiko::synth::compile("#synth va bpm=138\nA t138 c");
    assert_eq!(diags.len(), 1);
    assert_eq!(diags[0].code, "E0502");
}

#[test]
fn delay_and_tail_follow_the_song_tempo() {
    let cfg = pikopiko::synth::compile("#synth va\nA c")
        .0
        .unwrap()
        .synths
        .remove(0);
    let mut synth = (VA.create)(&cfg, 48_000, 1);
    synth.set_param(0, param::DLY, 50);
    synth.set_tempo(120_000);
    let fast = synth.tail_frames();
    synth.set_tempo(60_000);
    let slow = synth.tail_frames();
    // ディレイの間隔が倍になるので、余韻も長くなる
    assert!(slow > fast, "{slow} > {fast}");
}

#[test]
fn reverb_tail_is_played_after_the_song() {
    let dry = pikopiko::synth::compile("#synth va\nA t240 @1 %release=1 c4")
        .0
        .unwrap();
    let wet = pikopiko::synth::compile("#synth va\nA t240 @1 %release=1 %rev=60 c4")
        .0
        .unwrap();
    let song_frames =
        pikopiko::render_to_vec(&pikopiko::compile("A t240 c4").unwrap(), 48_000).len();
    let dry = pikopiko::synth::render(&dry, 48_000, 0);
    let wet = pikopiko::synth::render(&wet, 48_000, 0);
    // 余韻がなければ曲の長さとほぼ同じ。リバーブを送ると、残響が鳴り終わるまで続く
    assert!(dry.len() < song_frames + 48_000 / 10, "{}", dry.len());
    assert!(wet.len() > song_frames + 48_000, "{}", wet.len());
    // 曲の終わりの後にも音が残っている
    assert!(wet[song_frames..song_frames + 4800]
        .iter()
        .flatten()
        .any(|s| s.abs() > 1e-4));
}

/// 左チャンネルの RMS と、隣り合うサンプルの差の RMS（高音の多さの目安）の比。
fn brightness(pcm: &[[f32; 2]]) -> (f32, f32) {
    let n = pcm.len() as f32;
    let rms = (pcm.iter().map(|f| f[0] * f[0]).sum::<f32>() / n).sqrt();
    let diff = (pcm
        .windows(2)
        .map(|w| (w[1][0] - w[0][0]).powi(2))
        .sum::<f32>()
        / n)
        .sqrt();
    (rms, diff / rms.max(1e-9))
}

#[test]
fn filter_types_shape_the_noise() {
    let noise = |extra: &str| {
        brightness(&render(&format!(
            "#synth va\nA t120 @4 %cutoff=70 {extra} c1"
        )))
        .1
    };
    let lp = noise("%ftype=0");
    let hp = noise("%ftype=1");
    let bp = noise("%ftype=2");
    let lp24 = noise("%ftype=0 %fslope=1");
    // ハイパスは高音が多く、ローパスは少ない。バンドパスはその間
    assert!(hp > bp && bp > lp, "lp {lp} bp {bp} hp {hp}");
    // 24dB/oct は 12dB/oct より高音を急に削る
    assert!(lp24 < lp, "lp24 {lp24} lp {lp}");
    // ノッチは中ほどの帯域だけを削るので、ほぼ元のまま
    let notch = noise("%ftype=3");
    let open = brightness(&render("#synth va\nA t120 @4 c1")).1; // フィルターなし
    assert!(
        (notch - open).abs() / open < 0.3,
        "notch {notch} open {open}"
    );
}

#[test]
fn hpf_removes_the_low_end() {
    let low = |hpf: u32| brightness(&render(&format!("#synth va\nA t120 @3 %hpf={hpf} o2 c1"))).0;
    let dry = low(0);
    let cut = low(70); // 約 900Hz より下を削る
    assert!(cut < dry * 0.1, "dry {dry} cut {cut}");
}

#[test]
fn pulse_width_changes_the_tone_without_dc() {
    let narrow = render("#synth va\nA t120 @2 %pw=10 o4 c1");
    let square = render("#synth va\nA t120 @2 o4 c1");
    assert_ne!(narrow, square);
    // 直流分を引いているので、平均はほぼ 0
    let n = narrow.len() as f32;
    let mean = narrow.iter().map(|f| f[0]).sum::<f32>() / n;
    let (rms, _) = brightness(&narrow);
    assert!(mean.abs() < rms * 0.05, "mean {mean} rms {rms}");
    // 細いパルスは倍音が多い
    assert!(brightness(&narrow).1 > brightness(&square).1);
}

/// `pcm` の `from`〜`to` 秒の、左チャンネルの RMS（48kHz）。
fn rms_between(pcm: &[[f32; 2]], from: f32, to: f32) -> f32 {
    let w = &pcm[(from * 48_000.0) as usize..(to * 48_000.0) as usize];
    (w.iter().map(|f| f[0] * f[0]).sum::<f32>() / w.len() as f32).sqrt()
}

/// `pcm` の `from`〜`to` 秒で、左チャンネルが 0 をまたいだ回数（48kHz）。
fn crossings(pcm: &[[f32; 2]], from: f32, to: f32) -> usize {
    let w = &pcm[(from * 48_000.0) as usize..(to * 48_000.0) as usize];
    w.windows(2)
        .filter(|p| (p[0][0] < 0.0) != (p[1][0] < 0.0))
        .count()
}

#[test]
fn lfo_sync_follows_the_tempo_and_tempo_scale() {
    // 矩形波の LFO で音量を 0 と 100% に切り替える。1周期 = 16分音符 8 個 = 2分音符
    let src = |t: u32| {
        format!(
            "#synth va\nA t{t} @3 %lfo_dest=2 %lfo_depth=100 %lfo_wave=3 %lfo_sync=8 o4 c1^1^1^1"
        )
    };
    // t120 では 1 周期 1 秒：前半は鳴り、後半は消える
    let pcm = render(&src(120));
    assert!(rms_between(&pcm, 0.1, 0.4) > 0.05);
    assert!(rms_between(&pcm, 0.6, 0.9) < 0.005);
    // t60 では 1 周期 2 秒：0.6〜0.9 秒もまだ前半
    let pcm = render(&src(60));
    assert!(rms_between(&pcm, 0.6, 0.9) > 0.05);
    // テンポ倍率 2 倍なら 1 周期 0.5 秒：0.3〜0.45 秒は後半
    let (song, _) = pikopiko::synth::compile(&src(120));
    let mut p = pikopiko::synth::player(std::sync::Arc::new(song.unwrap()), 48_000);
    p.handle(pikopiko::Command::SetTempoScale(2.0));
    let mut pcm = vec![[0.0f32; 2]; 48_000];
    p.render(&mut pcm);
    assert!(rms_between(&pcm, 0.05, 0.2) > 0.05);
    assert!(rms_between(&pcm, 0.3, 0.45) < 0.005);
}

#[test]
fn lfo_on_pitch_bends_the_frequency() {
    // 1Hz のサイン波の LFO で音程を ±2 半音。0.25 秒あたりが一番高く、0.75 秒あたりが一番低い
    let pcm = render("#synth va\nA t120 @3 %lfo_dest=0 %lfo_depth=100 %lfo_rate=10 o5 c1");
    let high = crossings(&pcm, 0.15, 0.35);
    let low = crossings(&pcm, 0.65, 0.85);
    // 窓の中の平均で約 ±1.9 半音ずれるので、上と下の比は約 1.24 倍（2^(3.8/12)）
    let ratio = high as f32 / low as f32;
    assert!((1.2..1.3).contains(&ratio), "high {high} low {low}");
}

#[test]
fn lfo_key_restarts_on_each_note() {
    // 1Hz の矩形波で音量を切り替える。4 分音符（0.5 秒）2 つ
    let src = |key: u32| {
        format!("#synth va\nA t120 @3 %lfo_dest=2 %lfo_depth=100 %lfo_wave=3 %lfo_rate=10 %lfo_key={key} o4 c4 c4")
    };
    // 止めずに回すと、2 つ目の音（0.5 秒〜）は LFO の後半に当たって消える
    let free = render(&src(0));
    assert!(rms_between(&free, 0.55, 0.75) < 0.005);
    // 音ごとに頭から始めると、2 つ目の音も鳴る
    let keyed = render(&src(1));
    assert!(rms_between(&keyed, 0.55, 0.75) > 0.05);
}

#[test]
fn every_preset_compiles_and_sounds() {
    use pikopiko::synth::va::presets::{self, PRESETS};
    let mut names: Vec<&str> = PRESETS.iter().map(|p| p.name).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), PRESETS.len(), "名前が重ならない");
    for p in PRESETS {
        assert!(p
            .name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'));
        let key = if p.kind == presets::kind::DRUM {
            "o1 a4"
        } else {
            "o4 c4"
        };
        // 使う定義の行とマクロの行（`lines`）だけで鳴る
        let src = format!(
            "#synth va\n{}\nA t120 ${} {key} r4",
            p.lines().join("\n"),
            p.name
        );
        let (song, diags) = pikopiko::synth::compile(&src);
        assert!(diags.is_empty(), "{}: {diags:?}", p.name);
        let pcm = pikopiko::synth::render(&song.unwrap(), 48_000, 0);
        let peak = pcm.iter().flatten().fold(0.0f32, |m, s| m.max(s.abs()));
        // 1 拍だけ鳴らすので、4 小節かけて大きくなる上昇音（`sweep_up` など）はまだ小さい
        assert!(peak > 0.01 && peak <= 1.0, "{}: peak {peak}", p.name);
    }
    // 一覧のマクロをまとめて貼っても誤りにならない（使わないマクロ・定義・層の警告 W0101・W0105・W0118 だけ）
    let src = format!(
        "#synth va\n{}\nA t120 $trance_lead c",
        presets::all_macro_lines()
    );
    let (song, diags) = pikopiko::synth::compile(&src);
    assert!(song.is_some());
    assert!(
        diags
            .iter()
            .all(|d| matches!(d.code, "W0101" | "W0105" | "W0118")),
        "{diags:?}"
    );
}

#[test]
fn new_drum_tones_sound_and_stop() {
    for t in [
        tone::SNARE,
        tone::TOM,
        tone::CYMBAL,
        tone::KICK808,
        tone::RIM,
        tone::COWBELL,
        tone::SHAKER,
        tone::TAMBOURINE,
        tone::RIDE,
    ] {
        let pcm = render(&format!("#synth va\nA t120 @{t} o2 c4 r1"));
        let (loud, _) = brightness(&pcm[..4800]);
        let tail = &pcm[pcm.len() - 4800..];
        let (quiet, _) = brightness(tail);
        assert!(loud > 0.02, "@{t} loud {loud}");
        assert!(quiet < loud * 0.05, "@{t} quiet {quiet} loud {loud}");
    }
    // シンバルはタムより高音がずっと多い
    let (_, cym) = brightness(&render("#synth va\nA t120 @10 c4")[..4800]);
    let (_, tom) = brightness(&render("#synth va\nA t120 @9 o2 c4")[..4800]);
    assert!(cym > tom * 10.0, "cymbal {cym} tom {tom}");
    // ライドはシンバルと同じく高音が多く、カウベル・リムは中くらい
    let (_, ride) = brightness(&render("#synth va\nA t120 @25 c4")[..4800]);
    let (_, bell) = brightness(&render("#synth va\nA t120 @22 c4")[..4800]);
    assert!(ride > bell, "ride {ride} cowbell {bell}");
}

/// チョーク（`choke`）：同じ番号の別のトラックのドラムが叩かれると、鳴っている長いオープンハットがすぐ止まる。
/// 番号が違えば止まらない。
#[test]
fn choke_stops_the_open_hat() {
    // 0.5 秒（t120 の 8 分音符 1 つ）の所でクローズを叩き、その 30〜80ms 後のオープンの音量を比べる
    let open_only = |choke: u32, other: u32| {
        let (song, _) = pikopiko::synth::compile(&format!(
            "#synth va\nA t120 @7 %decay=200 %choke={choke} o5 c1\nB @7 %decay=4 %choke={other} o5 r8 c8 r2."
        ));
        let pcm = pikopiko::synth::va::render_solo(&song.unwrap(), 48_000, 0, Some(0));
        brightness(&pcm[24_000 + 1_440..24_000 + 3_840]).0
    };
    let free = open_only(0, 0);
    let choked = open_only(1, 1);
    let other_group = open_only(1, 2);
    assert!(free > 0.01, "free {free}");
    assert!(choked < free * 0.05, "choked {choked} free {free}");
    assert!(
        other_group > free * 0.9,
        "other group {other_group} free {free}"
    );
}

#[test]
fn voices_and_osc2_thicken_the_sound() {
    let one = render("#synth va\nA t120 @1 %voices=1 o4 c2");
    let seven = render("#synth va\nA t120 @1 o4 c2");
    let fifteen = render("#synth va\nA t120 @1 %voices=15 o4 c2");
    assert_ne!(one, seven);
    assert_ne!(seven, fifteen);
    // 数を変えても音量はおおむねそろう（±6dB 以内）
    let (r7, _) = brightness(&seven);
    for pcm in [&one, &fifteen] {
        let (r, _) = brightness(pcm);
        assert!(r > r7 * 0.5 && r < r7 * 2.0, "{r} vs {r7}");
    }
    // 2 つ目の発振器を 1 オクターブ上に重ねると、高音が増える
    let (_, plain) = brightness(&render("#synth va\nA t120 @3 o3 c2"));
    let (_, layered) = brightness(&render(
        "#synth va\nA t120 @3 %osc2=3 %osc2_oct=3 %osc2_mix=100 o3 c2",
    ));
    assert!(layered > plain * 1.3, "layered {layered} plain {plain}");
}

/// 左右の差（サイド）の RMS と、和（ミッド）の RMS の比。
fn width(pcm: &[[f32; 2]]) -> f32 {
    let side: f32 = pcm.iter().map(|f| ((f[0] - f[1]) * 0.5).powi(2)).sum();
    let mid: f32 = pcm.iter().map(|f| ((f[0] + f[1]) * 0.5).powi(2)).sum();
    (side / mid.max(1e-12)).sqrt()
}

#[test]
fn chorus_widens_a_mono_sound() {
    let dry = render("#synth va\nA t120 @0 o4 c1");
    let wet = render("#synth va\nA t120 @0 %cho=80 o4 c1");
    assert!(width(&dry) < 1e-3, "鋸歯状波は左右が同じ");
    assert!(width(&wet) > 0.1, "コーラスで左右に広がる: {}", width(&wet));
}

#[test]
fn reverb_pre_delay_and_damping() {
    // 短い音にリバーブ。プリディレイ 100ms なら、音の直後は残響がまだ来ていない
    let src = |extra: &str| format!("#synth va\nA t240 @3 %release=1 %rev=100 {extra} o5 c32 r2");
    // 音（約 31ms）が消えた直後（45〜90ms）の残響の大きさ
    let early = |pcm: &[[f32; 2]]| brightness(&pcm[2160..4320]).0;
    let now = early(&render(&src("")));
    let later = early(&render(&src("%rev_pre=100")));
    assert!(
        later < now * 0.1,
        "プリディレイ 100ms ならまだ来ていない: now {now} later {later}"
    );
    // 高音の減りを強くすると、残響が暗くなる
    let (_, bright) = brightness(&render(&src("%rev_damp=0"))[9600..]);
    let (_, dark) = brightness(&render(&src("%rev_damp=90"))[9600..]);
    assert!(dark < bright, "dark {dark} bright {bright}");
}

#[test]
fn delay_tone_and_lowcut_shape_the_echoes() {
    let echo = |extra: &str| {
        let pcm = render(&format!(
            "#synth va\nA t120 @0 %release=1 %dly=100 %dly_fb=60 {extra} o2 c16 r1"
        ));
        // 音（16 分音符 = 125ms）の後のディレイの部分
        pcm[9600..48_000].to_vec()
    };
    let (_, bright) = brightness(&echo("%dly_tone=100"));
    let (_, dark) = brightness(&echo("%dly_tone=10"));
    assert!(dark < bright, "dark {dark} bright {bright}");
    let (full, _) = brightness(&echo(""));
    let (cut, _) = brightness(&echo("%dly_lowcut=80"));
    assert!(
        cut < full * 0.7,
        "低音を削ると、低い音のディレイは小さくなる: {cut} {full}"
    );
}

/// 左チャンネルの隣り合うサンプルの差の最大値（プチノイズの目安）。
fn max_jump(pcm: &[[f32; 2]]) -> f32 {
    pcm.windows(2)
        .map(|w| (w[1][0] - w[0][0]).abs())
        .fold(0.0, f32::max)
}

#[test]
fn retriggered_drums_do_not_click() {
    // 長く伸びる 808 を、鳴っている途中で鳴らし直す。前の音を一瞬で消すと約 0.1 跳ぶ
    let pcm = render("#synth va\nA t120 @11 %decay=200 o1 l4 [a a a a]2");
    assert!(max_jump(&pcm) < 0.03, "{}", max_jump(&pcm));
    // 余韻の残るサイン波の後にタム（音色の切り替えと鳴らし直し）
    let pcm = render("#synth va\nA t120 @3 %release=80 o4 a8 @9 o3 a4");
    assert!(max_jump(&pcm) < 0.05, "{}", max_jump(&pcm));
}

#[test]
fn trance_gate_does_not_click() {
    // 矩形波の LFO で音量を 0 と 100% に切り替える。段差のままだと約 0.2 跳ぶ
    let pcm =
        render("#synth va\nA t120 @3 %lfo_dest=2 %lfo_depth=100 %lfo_wave=3 %lfo_sync=1 o4 a1^1");
    assert!(max_jump(&pcm) < 0.03, "{}", max_jump(&pcm));
}

#[test]
fn sidechain_ducking_does_not_click() {
    // キックで沈むサイン波だけを書き出す。一瞬で沈めると約 0.2 跳ぶ
    let (song, _) =
        pikopiko::synth::compile("#synth va\nA t120 @5 o1 [a4]8\nB @3 %duck=100 o4 a1^1");
    let pad = pikopiko::synth::va::render_solo(&song.unwrap(), 48_000, 0, Some(1));
    assert!(max_jump(&pad) < 0.03, "{}", max_jump(&pad));
    // 沈む深さは変わらない（キックの 20〜30ms 後は十分小さい）
    let after_kick = brightness(&pad[48_000 / 2 + 960..48_000 / 2 + 1440]).0;
    let before_kick = brightness(&pad[48_000 / 2 - 2400..48_000 / 2 - 1920]).0;
    assert!(after_kick < before_kick * 0.2, "{after_kick} {before_kick}");
}

/// キックの前後で、サイン波（440Hz）以外の周波数に散らばった音の割合（dB）。
/// 音量の変化が急だと、元の音の周りに広がって歪みのように聞こえる。
fn splatter(pcm: &[[f32; 2]], at: usize) -> f32 {
    use std::f32::consts::PI;
    let n = 7200;
    let seg: Vec<f32> = (0..n)
        .map(|i| {
            let w = 0.5 - 0.5 * (2.0 * PI * i as f32 / n as f32).cos();
            pcm[at - 2400 + i][0] * w
        })
        .collect();
    // 素朴な DFT（440Hz ± 60Hz の外と全体のエネルギー）
    let (mut near, mut total) = (0.0f64, 0.0f64);
    for k in 1..n / 8 {
        let hz = k as f32 * 48_000.0 / n as f32;
        let (mut re, mut im) = (0.0f64, 0.0f64);
        for (i, v) in seg.iter().enumerate() {
            let a = 2.0 * std::f64::consts::PI * k as f64 * i as f64 / n as f64;
            re += *v as f64 * a.cos();
            im -= *v as f64 * a.sin();
        }
        let e = re * re + im * im;
        total += e;
        if (hz - 440.0).abs() <= 60.0 {
            near += e;
        }
    }
    (10.0 * ((total - near) / total).log10()) as f32
}

#[test]
fn sidechain_ducking_stays_clean() {
    // 一瞬で沈めると、サイン波の周りに音が散らばる（約 -15dB）。角を丸めて -25dB 未満に
    let (song, _) =
        pikopiko::synth::compile("#synth va\nA t120 @5 o1 [a4]8\nB @3 %duck=100 o4 a1^1");
    let pad = pikopiko::synth::va::render_solo(&song.unwrap(), 48_000, 0, Some(1));
    let s = splatter(&pad, 48_000 / 2);
    assert!(s < -25.0, "{s} dB");
}

#[test]
fn duck_attack_sets_how_sharply_it_ducks() {
    let pad = |attack: u32| {
        let src =
            format!("#synth va\nA t120 @5 %duck_attack={attack} o1 [a4]8\nB @3 %duck=100 o4 a1^1");
        let (song, _) = pikopiko::synth::compile(&src);
        pikopiko::synth::va::render_solo(&song.unwrap(), 48_000, 0, Some(1))
    };
    // 0 は一瞬で沈む（段差が残る）。大きいほどなめらかで、散らばる音が少ない
    let sharp = pad(0);
    let soft = pad(20);
    assert!(max_jump(&sharp) > 0.1, "{}", max_jump(&sharp));
    assert!(splatter(&soft, 48_000 / 2) < splatter(&pad(5), 48_000 / 2));
    // どの速さでも、キックの後 150ms の間に深く沈む（一番小さい 5ms の音量が、沈む前の 3 割未満）
    for pcm in [&sharp, &soft] {
        let kick = 48_000 / 2;
        let lowest = (0..7200 / 240)
            .map(|i| brightness(&pcm[kick + i * 240..kick + i * 240 + 240]).0)
            .fold(f32::MAX, f32::min);
        let before = brightness(&pcm[kick - 2400..kick - 1920]).0;
        assert!(lowest < before * 0.3, "{lowest} {before}");
    }
}

/// プリセットは音源の説明（`VA.presets`）にも載り、`pikopiko synths`・`list_synths` で案内される。
#[test]
fn presets_are_listed_in_the_synth_spec() {
    use pikopiko::synth::va::presets::{self, kind};
    assert_eq!(pikopiko::synth::va::VA.presets, presets::PRESETS);
    assert_eq!(
        pikopiko::synth::va::VA.preset("kick").map(|p| p.body),
        Some("@5 %decay=60 %gain=264")
    );
    for p in presets::PRESETS {
        assert!(kind::ALL.contains(&p.kind), "{}: {}", p.name, p.kind);
    }
    // どの種類にもプリセットがある
    for k in kind::ALL {
        assert!(presets::PRESETS.iter().any(|p| p.kind == *k), "{k}");
    }
}

#[test]
fn cutoff_ramp_opens_the_filter_over_time() {
    // パラメータを時間で動かす：フィルターを全音符かけて開く
    let (song, d) = pikopiko::synth::compile("#synth va\nA t120 @0 %cutoff=10 %cutoff=120,1 o3 c1");
    let song = song.unwrap_or_else(|| panic!("{d:?}"));
    let pcm = pikopiko::synth::render(&song, 48_000, 0);
    // 高い音の多さの目安：隣り合うサンプルの差のエネルギー ÷ 音のエネルギー
    let brightness = |s: &[[f32; 2]]| {
        let diff: f32 = s.windows(2).map(|w| (w[1][0] - w[0][0]).powi(2)).sum();
        let level: f32 = s.iter().map(|f| f[0].powi(2)).sum();
        diff / level.max(1e-9)
    };
    let quarter = 24_000; // 4分音符（t120 で 0.5 秒）
    let first = brightness(&pcm[2_000..quarter]);
    let last = brightness(&pcm[3 * quarter..4 * quarter]);
    assert!(last > first * 5.0, "{first} {last}");
}

/// デモ曲の先頭のマクロは、同じ名前のプリセットと同じ中身（プリセットを直したらデモ曲も直す）。
#[test]
fn demo_macros_match_presets() {
    use pikopiko::synth::va::presets;
    for src in DEMOS {
        for line in src.lines() {
            let Some(rest) = line.strip_prefix('$') else {
                continue;
            };
            let (name, body) = rest.split_once(" = ").unwrap();
            if let Some(p) = presets::find(name) {
                assert_eq!(body.trim(), p.body, "{name}");
            }
        }
    }
}

/// `%gain` は 0〜400（%）。上限を 400 にしたのは、`%gain=200` でも目安の音量に届かない音色
/// （出だしだけ鳴るドラムなど）を、合成の音を変えずに目安へ持ち上げるため。400 は 200 のちょうど 2 倍。
#[test]
fn gain_goes_up_to_400_percent() {
    let render = |g: u32| {
        let src = format!("#synth va\nA t120 @3 %release=5 %gain={g} v4 o4 a4");
        let (song, d) = pikopiko::synth::compile(&src);
        assert!(d.is_empty(), "{d:?}");
        pikopiko::synth::render(&song.unwrap(), 48_000, 0)
    };
    let peak = |s: &[[f32; 2]]| s.iter().fold(0.0f32, |m, v| m.max(v[0].abs()));
    let (a, b) = (peak(&render(200)), peak(&render(400)));
    assert!((b / a - 2.0).abs() < 0.02, "{a} {b}");
    let (_, d) = pikopiko::synth::compile("#synth va\nA @3 %gain=401 a");
    assert_eq!(d[0].code, "E0301", "{d:?}");
}
