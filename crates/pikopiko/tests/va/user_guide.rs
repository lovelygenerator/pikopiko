//! 取扱説明書 docs/guide/06-va.md（拡張音源 va）と 13-finishing.md（曲を仕上げる）の例が動くことを確かめる。
#![cfg(feature = "va")]

use std::sync::Arc;

#[test]
fn section21_1_library() {
    let src = "#synth va\nA t138 @5 o1 [a4]4\nB @1 %cutoff=60 %duck=80 o4 l8 [c e g >c<]4";
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty());
    let song = Arc::new(song.unwrap());
    let mut player = pikopiko::synth::player(song.clone(), 48_000);
    let mut buf = vec![[0.0f32; 2]; 512];
    player.render(&mut buf);
    let pcm = pikopiko::synth::render(&song, 48_000, 1);
    let kick = pikopiko::synth::va::render_solo(&song, 48_000, 0, Some(0));
    assert!(pcm.len() > kick.len() / 2);
    assert_ne!(pcm, kick);

    // 自分の CompileOptions と synth::create で鳴らす
    let opts = pikopiko::CompileOptions::default().with_synths(pikopiko::synth::ALL);
    let song = pikopiko::compile_with(src, &opts).0.unwrap();
    let synth = pikopiko::synth::create(
        pikopiko::synth::ALL,
        song.primary_synth(),
        48_000,
        song.tracks.len(),
    );
    let a = pikopiko::render_to_vec_with(&song, 48_000, synth);
    assert_eq!(a, pikopiko::synth::render(&song, 48_000, 0));
}

#[test]
fn section21_2_example() {
    let src = "#synth va
A t138 @5 o1 l4 [a a a a]4                          ; キック（サイドチェインの起点）
B @1 %fenv=60 %cutoff=40 %duck=80 %rev=30 %dly=30 o5 l16 [a >c e a e c< a >e<]4
C @3 %duck=60 o2 l16 [r a a a]16                    ; サイン波のベース
D @7 %decay=5 o5 l8 [r c]8                          ; ハイハット
E @6 %rev=20 o4 l4 [r c]4                           ; クラップ
";
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    let pcm = pikopiko::synth::render(&song.unwrap(), 48_000, 0);
    assert!(pcm.iter().flatten().any(|s| s.abs() > 0.05));
}

/// 取扱説明書の表は VA の音色・パラメータと一致する。
#[test]
fn section21_tables_match_the_synth() {
    let guide = include_str!("../../../../docs/guide/06-va.md");
    let ch = &guide[guide.find("# 拡張音源 va").unwrap()..];
    for t in pikopiko::synth::va::VA.tones {
        assert!(ch.contains(&format!("| `@{}` |", t.id)), "@{}", t.id);
    }
    for p in pikopiko::synth::va::VA.params {
        assert!(ch.contains(&format!("`{}`", p.name)), "{}", p.name);
    }
}

#[test]
fn section21_2_lfo_example() {
    let src = "#synth va
A t140 @1 %ftype=0 %cutoff=40 %res=60 %lfo_dest=1 %lfo_depth=70 %lfo_sync=2 o2 l2 [c c]4   ; 8 分音符で開閉する「うねるベース」
B @2 %pw=50 %lfo_dest=4 %lfo_depth=60 %lfo_wave=1 %lfo_rate=4 o4 l1 [c e g e]1             ; ゆっくり幅が変わる PWM
C @3 %lfo_dest=2 %lfo_depth=100 %lfo_wave=3 %lfo_sync=1 o5 c1^1                              ; 16 分音符で刻むトランスゲート
D @1 %lfo_dest=2 %lfo_depth=70 %lfo_sync=2 %lfo2_dest=1 %lfo2_depth=40 %lfo2_sync=2 o4 'c e g'1   ; 音量とフィルターを一緒に揺らすワブルの和音
E @2 %pw=30 %penv=60 %pdecay=2 %decay=20 %sustain=0 o5 l8 c e g e                                ; 頭で 1 オクターブ上から跳ねるプラック
";
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    let pcm = pikopiko::synth::render(&song.unwrap(), 48_000, 0);
    assert!(pcm.iter().flatten().any(|s| s.abs() > 0.05));
    let guide = include_str!("../../../../docs/guide/06-va.md");
    assert!(guide.contains(src.trim_end()), "取扱説明書の例と同じ");
}

#[test]
fn section21_3_presets() {
    let guide = include_str!("../../../../docs/guide/06-va.md");
    let ch = &guide[guide.find("## プリセット").unwrap()..guide.find("## 注意点").unwrap()];
    for p in pikopiko::synth::va::presets::PRESETS {
        assert!(ch.contains(&format!("`{}`", p.name)), "{}", p.name);
    }
    // 例のマクロの中身はプリセットと同じ
    for name in ["kick", "trance_lead"] {
        assert!(ch.contains(
            &pikopiko::synth::va::presets::find(name)
                .unwrap()
                .macro_line()
        ));
    }
    let src = "#synth va
$kick = @5 %decay=60 %gain=264
$trance_lead = @1 %poly=0 %voices=11 %detune=45 %width=85 %hpf=35 %cutoff=100 %fenv=25 %fdecay=25 %res=15 %osc2=1 %osc2_oct=3 %osc2_fine=54 %osc2_mix=35 %lfo_dest=1 %lfo_depth=25 %lfo_sync=32 %release=25 %rev=40 %dly=35 %cho=30 %vel_tone=50 %gain=139
A t140 $kick o1 [a4]16
B $trance_lead %rev=40 o5 l8 [a >c e a<]8
";
    assert!(ch.contains(src.trim_end()));
    assert!(pikopiko::synth::compile(src).1.is_empty());
}

#[test]
fn section21_3_lead_expression() {
    let src = "#synth va
@vib lead = 30 55 25
$trance_lead = @1 %poly=0 %voices=11 %detune=45 %width=85 %hpf=35 %cutoff=100 %fenv=25 %fdecay=25 %res=15 %osc2=1 %osc2_oct=3 %osc2_fine=54 %osc2_mix=35 %lfo_dest=1 %lfo_depth=25 %lfo_sync=32 %release=25 %rev=40 %dly=35 %cho=30 %vel_tone=50 %gain=139
A t140 $trance_lead @vib lead v12 o5 e4. d8 c4 {c d}4 v13 e4. g8 v12 a2
";
    let guide = include_str!("../../../../docs/guide/06-va.md");
    assert!(guide.contains(src.trim_end()));
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    assert!(!pikopiko::synth::render(&song.unwrap(), 48_000, 0).is_empty());
    // 例のマクロはプリセットと同じ
    assert!(src.contains(
        &pikopiko::synth::va::presets::find("trance_lead")
            .unwrap()
            .macro_line()
    ));
}

#[test]
fn section21_5_drum_samples() -> Result<(), Box<dyn std::error::Error>> {
    use pikopiko::synth::va::{engine::tone, DrumSample, VaSynth};

    let (song, _) = pikopiko::synth::compile("#synth va\nA t140 @5 o2 c4 c4 c4 c4");
    let song = song.unwrap();
    // 取扱説明書では std::fs::read("kick.wav") で読む
    let wav = pikopiko::export::wav::encode_pcm16(&[[0.5, -0.5]; 2400], 44_100);
    let kick = DrumSample::from_wav(&wav)?;
    let mut synth = VaSynth::new(song.primary_synth(), 48_000, song.tracks.len());
    synth.set_drum_sample(tone::KICK, Some(kick))?;
    let pcm = pikopiko::render_to_vec_looped_with(&song, 48_000, Box::new(synth), 0);
    assert!(!pcm.is_empty());
    Ok(())
}

#[test]
fn fm_example() {
    let src = "#synth va
A t120 @12 %fm_ratio=350 %fm_index=10 %fm_env=40 %fm_decay=20 %decay=60 %sustain=0 %release=60 %rev=40 o6 l8 c e g >c<   ; オルゴール
B @12 %fm_ratio=140 %fm_index=15 %fm_env=50 %fm_decay=40 %decay=150 %sustain=0 %release=150 o5 l2 'c e g'                ; ベル
C @12 %fm_ratio=100 %fm_index=12 %fm_env=30 %fm_decay=15 %decay=80 %sustain=30 o4 l4 'c e g b' 'f a > c e'                ; エレピ
";
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    let pcm = pikopiko::synth::render(&song.unwrap(), 48_000, 0);
    assert!(pcm.iter().flatten().any(|s| s.abs() > 0.05));
    let guide = include_str!("../../../../docs/guide/06-va.md");
    assert!(guide.contains(src.trim_end()), "取扱説明書の例と同じ");
}

#[test]
fn formant_example() {
    let src = "#synth va
A t140 @1 %voices=5 %formant=100 %vowel=0 %formant_shift=17 %vowel=100,2 o5 l8 c e g e c e g e                         ; 「あ」から「い」へ
B @0 %formant=90 %vowel=200 %formant_shift=19 %lfo_dest=7 %lfo_depth=50 %lfo_sync=4 %penv=52 %pdecay=3 o5 l4 c e g e   ; 母音が揺れる声のリード
";
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    let pcm = pikopiko::synth::render(&song.unwrap(), 48_000, 0);
    assert!(pcm.iter().flatten().any(|s| s.abs() > 0.05));
    let guide = include_str!("../../../../docs/guide/06-va.md");
    assert!(guide.contains(src.trim_end()), "取扱説明書の例と同じ");
}

#[test]
fn param_ramp_example() {
    let src = "#synth va
A t138 @1 %cutoff=30 %cutoff=127,%7680 o4 l16 [c e g >c<]16   ; 4 小節かけてフィルターを開く（音長は 1 小節より長いので tick で書く。全音符 = 1920）
B %rev=10 r1^1^1 %rev=60,1 r1                                  ; 4 小節目でリバーブを深くしていく
";
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    let pcm = pikopiko::synth::render(&song.unwrap(), 48_000, 0);
    assert!(pcm.iter().flatten().any(|s| s.abs() > 0.05));
    let guide = include_str!("../../../../docs/guide/06-va.md");
    assert!(guide.contains(src.trim_end()), "取扱説明書の例と同じ");
}

#[test]
fn own_patch_example() {
    let src = "#synth va
$my_bell = @12 %fm_ratio=250 %fm_index=8 %fm_env=50 %fm_decay=15 %decay=80 %sustain=0 %release=80 %rev=40   ; 自分で作ったベル
$my_wobble = @1 %voices=9 %lfo_dest=2 %lfo_depth=60 %lfo_sync=3 %lfo2_dest=1 %lfo2_depth=40 %lfo2_sync=3 %duck=80   ; 3 連符で揺れる和音
A t150 $my_bell o6 l8 c e g e
B $my_wobble o4 l1 'c e g'
";
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    let pcm = pikopiko::synth::render(&song.unwrap(), 48_000, 0);
    assert!(pcm.iter().flatten().any(|s| s.abs() > 0.05));
    let guide = include_str!("../../../../docs/guide/06-va.md");
    assert!(guide.contains(src.trim_end()), "取扱説明書の例と同じ");
}

#[test]
fn strings_example() {
    let src = "#synth va
A t96 @0 %body=85 %bow=18 %scratch=35 %attack=6 %sustain=85 %release=18 %lfo_dest=0 %lfo_depth=12 %lfo_rate=55 %lfo_key=1 %lfo_fade=45 %rev=30 o5 l4 e f+ g2 {g a}4 b4 a2   ; ヴァイオリンの独奏
B @0 %poly=1 %humanize=25 %body=85 %bow=18 %attack=6 %release=18 o4 l2 'd a' 'd b' 'e b' 'd a'                                     ; 重音（音ごとに少しずれる）
C @0 %body=85 %body_shift=7 %bow=22 %attack=10 %release=28 %lfo_dest=0 %lfo_depth=9 %lfo_rate=50 %lfo_fade=55 o3 l1 g e                     ; チェロ
";
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    let pcm = pikopiko::synth::render(&song.unwrap(), 48_000, 0);
    assert!(pcm.iter().flatten().any(|s| s.abs() > 0.05));
    let guide = include_str!("../../../../docs/guide/06-va.md");
    assert!(guide.contains(src.trim_end()), "取扱説明書の例と同じ");
}

/// 「EQ と歪み」の例は、警告なしで鳴り、プリセットのマクロと同じ定義を使う。
#[test]
fn eq_and_drive_example() {
    let guide = include_str!("../../../../docs/guide/06-va.md");
    let ch = &guide[guide.find("### EQ と歪み").unwrap()..];
    let src = &ch[ch.find("```text\n#synth va").unwrap() + 8..];
    let src = &src[..src.find("```").unwrap()];
    assert!(src.contains(
        &pikopiko::synth::va::presets::find("dist_guitar")
            .unwrap()
            .macro_line()
    ));
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    let pcm = pikopiko::synth::render(&song.unwrap(), 48_000, 0);
    assert!(pcm.iter().flatten().any(|s| s.abs() > 0.05));
    assert!(pcm.iter().flatten().all(|s| s.abs() <= 1.0));
}

#[test]
fn granular_example() {
    let src = "#synth va
A t150 @0 %osc2=1 %osc2_fine=60 %grain=100 %gr_track=1 %gr_align=1 %gr_size=6 %gr_pitch=31 %gr_spread=0 %gr_width=30 %tdrive=55 %cutoff=110 o3 l8 ['c e g' 'c e g' r 'c e g' 'a > c e' r 'a > c e' r]2   ; colour bass 風の刻んだコード
B @1 %grain=100 %gr_chord=9 %gr_crange=12 %gr_size=40 %gr_density=120 %gr_atk=5 %gr_dcy=60 %gr_curve=30 %gr_pos=5 %gr_spread=10 %gr_ljit=60 %gr_tjit=40 %gr_width=100 %rev=40 %shimmer=40 o4 l1 'c e g' 'a > c e'   ; コードの粒のきらめき
C @3 %grain=100 %gr_chord=3 %gr_crange=8 %gr_strum=1 %gr_sync=2 %gr_size=90 %gr_atk=2 %gr_dcy=70 %gr_pos=0 %gr_spread=0 %dly=40 o5 l1 c a   ; 拍に合わせた粒のアルペジオ
D @1 %attack=60 %release=120 %grain=90 %gr_size=60 %gr_count=8 %gr_tjit=60 %gr_pos=30 %gr_spread=50 %gr_jitter=15 %gr_rev=30 %gr_width=90 %rev=50 o4 l1 'c e g b' %gr_freeze=1 %gr_pos=0 %gr_pos=100,1 r1   ; 粒の雲を凍らせ、読む位置を 1 小節で動かす
";
    let guide = include_str!("../../../../docs/guide/06-va.md");
    assert!(guide.contains(src.trim_end()), "取扱説明書の例と同じ");
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    let pcm = pikopiko::synth::render(&song.unwrap(), 48_000, 0);
    assert!(pcm.iter().any(|f| f[0].abs() > 0.01));
}

/// 音色集の節：例が通り、表に音色集の全部のファイルと音色が載っている。
#[test]
fn tone_library_section() {
    let src = "#synth va
#include \"@va/bass\"
#include \"@va/lead\"
A t128 $saw_lead o5 l8 c d e g a4 g4
B $pluck_bass %cutoff=60 o2 l8 [c c >c< c]2
";
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    assert!(song.is_some());
    let guide = include_str!("../../../../docs/guide/06-va.md");
    assert!(guide.contains(src.trim_end()), "取扱説明書の例と同じ");
    let ch = &guide
        [guide.find("### 音色集").unwrap()..guide.find("**大まかなつまみで寄せる**").unwrap()];
    for f in pikopiko::synth::va::VA.tone_files {
        assert!(ch.contains(&format!("| `@va/{}` |", f.name)), "{}", f.name);
    }
    for t in pikopiko::synth::tones::tones(&pikopiko::synth::va::VA) {
        assert!(ch.contains(&format!("`{}`", t.name)), "{}", t.name);
    }
}

/// 「曲を仕上げる」の例は、日本語版と英語版で同じで、警告なしに翻訳できる。
#[test]
fn finishing_examples_compile_and_match_the_english_page() {
    let examples = |guide: &'static str| -> Vec<&'static str> {
        guide
            .split("```mml\n")
            .skip(1)
            .map(|rest| rest.split("```").next().unwrap())
            .collect()
    };
    let ja = examples(include_str!("../../../../docs/guide/13-finishing.md"));
    let en = examples(include_str!("../../../../docs/en/guide/13-finishing.md"));
    assert_eq!(ja.len(), 2);
    assert_eq!(ja, en);
    for src in ja {
        let (song, diags) = pikopiko::synth::compile(src);
        assert!(song.is_some() && diags.is_empty(), "{diags:?}\n{src}");
    }
}
