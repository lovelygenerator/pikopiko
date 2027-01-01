//! `va` で鳴らすとき、`Player::render()`（`VaSynth::next()` を含む）がメモリ確保をしないことを確かめる。
//! 確保を数えるグローバルアロケータ（音源共通の部品 `pikopiko_runtime::kit::testing`）で検出する。
#![cfg(feature = "va")]

use std::sync::Arc;

use pikopiko_runtime::kit::testing::{allocations, Counting};

#[global_allocator]
static A: Counting = Counting;

/// この機能の組み合わせで鳴らせる曲か。ショットの中身に `sfx-hd` を使うデモ曲（future bass）は、
/// `sfx-hd` 機能がないと E0501 になるので、`va` 機能だけでテストするときは飛ばす
/// （pre-commit は全部の機能を入れて回すので、そこでは全部の曲を確かめる）。
fn synths_available(src: &str) -> bool {
    cfg!(feature = "sfx-hd") || !src.contains("sfx-hd")
}

fn exercise(src: &str) {
    if !synths_available(src) {
        return;
    }
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    let mut p = pikopiko::synth::player(Arc::new(song.unwrap()), 48_000);
    let mut buf = vec![[0.0f32; 2]; 256];
    let n = allocations(|| {
        for _ in 0..2000 {
            p.render(&mut buf);
        }
    });
    assert_eq!(n, 0, "render() の中で {n} 回確保した");
}

/// 物理モデルの弦（`@17`）：単音・和音・ポリフォニックで弾き、離し、音程を動かしても確保しない
/// （遅延線は音源を作るときに確保してある）。
#[test]
fn string_renders_without_allocating() {
    exercise(
        "#synth va\n\
         A t140 @17 o3 l16 [c e g >c< g e]8\n\
         B @17 o3 l4 ['c e g' 'f a >c<']4\n\
         C @17 %poly=1 %str_hard=100 %str_pos=80 o2 l8 ['c g' 'e b' r 'd a']4\n\
         D @17 %lfo_dest=0 %lfo_depth=40 o4 {c g}2 c2 {g b}2\n\
         E @17 %str_exc=1 %str_inh=100 %str_beat=100 %str_key=60 %body=80 %body_type=1 o2 l8 [c g v6 e v15 b]4\n\
         F @17 %str_exc=2 %body=80 %body_type=2 %poly=1 o3 l4 ['c e g' v5 'd f a' v15]2\n\
         G @17 %mute=90 %mute_vel=50 o2 l16 [e v6 e v15 e e]4 %mute=0 %nharm=1 e4 %nharm=3 a4\n\
         H @17 %fbk=100 %fbk_time=100 %poly=1 o3 'g >d<'1 {g a}2",
    );
}

/// ノイズで鳴らす管（`@18`）：2 つの作りを単音・和音・ポリフォニックで吹き、離し、音程を動かしても
/// 確保しない（状態は音源を作るときに確保してある）。
#[test]
fn tube_renders_without_allocating() {
    exercise(
        "#synth va\n\
         A t140 @18 o4 l16 [c e g >c< g e]4\n\
         B @18 %tube_mode=0 %tube_odd=1 %tube_q=90 %tube_air=50 o4 l4 ['c e g' 'f a >c<']2\n\
         C @18 %tube_mode=1 %poly=1 o4 l8 ['c g' 'e b' r 'd a']2\n\
         D @18 %tube_mode=1 %tube_jet=70 %lfo_dest=0 %lfo_depth=40 o5 {c g}2 c2",
    );
}

#[test]
fn every_tone_and_effect_renders_without_allocating() {
    exercise(
        "#synth va\n\
         A t138 @5 o1 [a4]8\n\
         B @1 %fenv=60 %cutoff=40 %duck=80 %rev=40 %dly=40 o5 l16 [c e g >c<]8\n\
         C @7 %decay=5 o5 [r8 c8]8\n\
         D @6 o4 [r4 c4]4\n\
         E @4 %cutoff=60 o4 c1^1\n\
         F @0 %drive=60 %sub=80 %bass_boost=12 %sat=60 o2 l8 [r8 e8]8\n\
         G @2 o4 l8 [c&e4 g]4\n\
         H @3 o3 c1^1\n\
         I @2 %pw=20 %ftype=2 %fslope=1 %cutoff=80 %res=60 o4 l8 [c g]8\n\
         J @1 %hpf=60 %ftype=1 %cutoff=50 o4 c1^1\n\
         K @4 %ftype=3 %cutoff=90 o4 c1^1\n\
         L @2 %lfo_dest=4 %lfo_depth=80 %lfo_sync=16 o3 c1^1\n\
         M @1 %lfo_dest=1 %lfo_depth=60 %lfo_wave=4 %lfo_sync=2 %cutoff=60 o4 l8 [c e]8\n\
         N @0 %lfo_dest=3 %lfo_depth=100 %lfo_wave=1 %lfo_rate=30 %lfo_key=1 o4 l4 [c g]4\n\
         O @3 %lfo_dest=0 %lfo_depth=20 %lfo_wave=2 %lfo_rate=60 o5 c1^1\n\
         P @1 %voices=15 %osc2=1 %osc2_oct=3 %osc2_fine=60 o4 c1^1\n\
         Q @0 %voices=1 %osc2=2 %osc2_oct=1 o3 l8 [c g]8\n\
         R @8 o4 l4 [c r]4\n\
         S @9 o2 l8 [c e g e]4\n\
         T @10 %decay=80 o4 c2 c2\n\
         U @11 %decay=160 o1 l2 [a e]2\n\
         V @1 %cho=70 %rev=60 %dly=50 %rev_pre=80 %rev_damp=70 %dly_tone=20 %dly_lowcut=50 %cho_rate=20 %cho_depth=90 o4 l4 [c e g e]4",
    );
}

#[test]
fn chords_render_without_allocating() {
    // 和音（同時発音）。つなぎ目のレガート、和音と単音の行き来、8 音
    exercise("#synth va\nA t160 @1 %osc2=1 %sub=30 o4 l8 'c e g' 'c f a' 'd g b' c 'c e g >c' r 'c d e f g a b >c'4\nB @3 q6 l4 ['c e' 'd f']4");
}

#[test]
fn tail_after_the_song_does_not_allocate() {
    // 短い曲で、曲の終わりの後の余韻（Synth::tail_frames）まで鳴らす
    exercise("#synth va\nA t240 @1 %rev=60 %dly=40 o4 l8 c e g >c");
}

#[test]
fn demo_songs_render_without_allocating() {
    exercise(include_str!("../songs/va/demo_trance.mml"));
    exercise(include_str!("../songs/va/demo_hyper180.mml"));
    exercise(include_str!("../songs/va/demo_presets.mml"));
    exercise(include_str!("../songs/va/demo_future_bass.mml"));
    exercise(include_str!("../songs/va/demo_future_bass_full.mml"));
    exercise(include_str!("../songs/va/demo_trance_full.mml"));
    exercise(include_str!("../songs/va/demo_future_bass_structured.mml"));
    exercise(include_str!("../songs/va/demo_hitech190.mml"));
    exercise(include_str!("../songs/va/demo_hitech190_full.mml"));
    exercise(include_str!("../songs/va/demo_hard_bounce.mml"));
    exercise(include_str!("../songs/va/demo_hard_bounce_8bit2va.mml"));
    exercise(include_str!("../songs/va/demo_hitech_fullon152_v1.mml"));
    exercise(include_str!("../songs/va/demo_hitech_fullon152.mml"));
    exercise(include_str!("../songs/va/demo_hitech_fullon152_v3.mml"));
    exercise(include_str!(
        "../songs/va/demo_hitech_fullon_orbital_dawn.mml"
    ));
    exercise(include_str!(
        "../songs/va/demo_hitech_fullon_orbital_dawn_hard.mml"
    ));
    exercise(include_str!(
        "../songs/va/demo_hitech_fullon_neon_chase.mml"
    ));
    exercise(include_str!(
        "../songs/va/demo_hitech_fullon_neon_chase_hard.mml"
    ));
    exercise(include_str!(
        "../songs/va/demo_hitech_fullon_abyssal_signal.mml"
    ));
    exercise(include_str!(
        "../songs/va/demo_hitech_fullon_abyssal_signal_hard.mml"
    ));
    exercise(include_str!("../songs/va/demo_kaiju_appears.mml"));
    exercise(include_str!("../songs/va/demo_kaiju_battle.mml"));
    exercise(include_str!("../songs/va/demo_kaiju_battle_dread.mml"));
    exercise(include_str!("../songs/va/demo_kaiju_battle_dread_slow.mml"));
}

#[test]
fn shimmer_renders_without_allocating() {
    exercise("#synth va\nA t120 @1 %rev=80 %rev_size=100 %rev_damp=0 %shimmer=100 o4 l2 'c e g' 'a > c e' r1");
}

#[test]
fn modulation_effects_render_without_allocating() {
    exercise("#synth va\nA t120 @1 %phaser=80 %ph_fb=70 o4 l8 [c e g >c<]4\nB @4 %flanger=100 %fl_fb=80 o4 c1 c1");
}

#[test]
fn crusher_renders_without_allocating() {
    exercise("#synth va\nA t120 @1 %crush_bits=4 %crush_rate=60 o4 l8 [c e g >c<]4");
}

#[test]
fn comp_and_eq_render_without_allocating() {
    exercise("#synth va\nA t120 @1 %comp=80 %eq_freq=70 %eq_gain=36 %eq_q=20 o4 l8 [c e g >c<]4\nB @5 %comp=60 %eq_gain=10 o1 [a4]8");
}

#[test]
fn multiband_eq_and_track_drive_render_without_allocating() {
    exercise("#synth va\nA t120 @0 %osc2=1 %tdrive=70 %tdrive_type=2 %tdrive_os=1 %drive=30 %drive_type=3 %eq_type=5 %eq_freq=25 %eq_pre=1 %eq2_type=2 %eq2_freq=33 %eq2_gain=30 %eq3_type=6 %eq3_freq=55 %eq4_type=4 %eq4_freq=100 %lfo_dest=8 %lfo_depth=50 o3 l8 ['e b' 'g d']4\nB @1 %tdrive=50 %tdrive_type=1 %eq_type=1 %eq_gain=40 %lfo2_dest=8 %lfo2_depth=60 o4 l4 [c e]4");
}

#[test]
fn fx_order_and_expression_render_without_allocating() {
    // 鳴っている途中でエフェクトの順番と表情を変えても確保しない（並べ直し・なめらかにつなぐ処理）
    exercise("#synth va\nA t120 @0 %poly=0 %body=80 %bow=30 %tdrive=50 %comp=60 %flanger=40 %expr=30 %expr=100,2 o4 l4 a %ord_comp=0 b %ord_flanger=0 %ord_tdrive=9 'c e' d\nB @1 %poly=1 %expr=60 %expr=10,1 o3 'c e g'1");
}

#[test]
fn granular_renders_without_allocating() {
    // 粒を作る・凍結を切り替えて継ぎ目を整える・読む位置を時間で動かす・音の高さに合わせる・
    // 並ぶ位置を変える処理でも確保しない
    exercise("#synth va\nA t120 @1 %grain=80 %gr_density=2000 %gr_size=300 %gr_rev=50 %gr_jitter=50 o4 l4 'c e g' %gr_freeze=1 %gr_pos=0 %gr_pos=100,1 'c f a' %gr_freeze=0 %gr_sync=4 %gr_curve=20 %gr_chord=11 %gr_crange=16 %gr_strum=3 %gr_ljit=50 %gr_tjit=50 'd g b'\nB @0 %grain=100 %gr_track=1 %gr_align=1 %gr_size=5 %ord_grain=9 o2 l8 [c g]4\nC @1 %grain=100 %gr_count=40 %gr_density=5000 %gr_chord=3 o4 l2 c e");
}

#[test]
fn harmonizer_renders_without_allocating() {
    // 音の高さが変わる（スケールの段を求め直す）・設定を鳴っている途中で変える・声を足す・並ぶ位置を変える処理でも確保しない
    exercise("#synth va\nA t120 @1 %harm=80 %harm_int=26 %harm_int2=31 %harm_det=15 o4 l8 c d e f %harm_mode=0 %harm_int=36 g a %harm_key=7 %harm_scale=1 %ord_harm=0 b >c<\nB @0 %harm=100 %harm_int=17 o2 l4 {c g}2 'c e g'");
}

#[test]
fn drum_samples_render_without_allocating() {
    use pikopiko::synth::va::{engine::tone, DrumSample, VaSynth};
    let (song, _) = pikopiko::synth::compile(
        "#synth va\nA t160 @5 o2 l8 [c c c c]4\nB @8 o4 l8 [r c]8\nC @9 o3 l8 [c e g]4",
    );
    let song = Arc::new(song.unwrap());
    let sine: Vec<f32> = (0..4800).map(|i| (i as f32 * 0.05).sin() * 0.8).collect();
    let mut synth = VaSynth::new(song.primary_synth(), 48_000, song.tracks.len());
    synth
        .set_drum_sample(
            tone::KICK,
            Some(DrumSample::from_mono(&sine, 44_100).unwrap()),
        )
        .unwrap();
    synth
        .set_drum_sample(
            tone::TOM,
            Some(
                DrumSample::from_mono(&sine, 48_000)
                    .unwrap()
                    .with_root_key(60),
            ),
        )
        .unwrap();
    let mut p = pikopiko::Player::with_synth(song, 48_000, Box::new(synth));
    let mut buf = vec![[0.0f32; 2]; 256];
    let n = allocations(|| {
        for _ in 0..1000 {
            p.render(&mut buf);
        }
    });
    assert_eq!(n, 0, "render() の中で {n} 回確保した");
}

#[test]
fn second_lfo_and_pitch_envelope_render_without_allocating() {
    exercise("#synth va\nA t120 @1 %lfo2_dest=2 %lfo2_depth=80 %lfo2_wave=4 %lfo_dest=5 %lfo_depth=50 %osc2=1 %penv=60 %pdecay=5 o4 l8 'c e g' c e g");
}

#[test]
fn fm_renders_without_allocating() {
    exercise("#synth va\nA t120 @12 %fm_ratio=350 %fm_env=50 %fm_fb=50 %lfo_dest=6 %lfo_depth=50 o5 l8 'c e g' c e g");
}

#[test]
fn formant_renders_without_allocating() {
    exercise("#synth va\nA t120 @1 %formant=100 %vowel=100 %lfo_dest=7 %lfo_depth=60 o5 l8 'c e g' c e g");
}

#[test]
fn strings_and_poly_render_without_allocating() {
    exercise("#synth va\nA t120 @0 %body=80 %bow=40 %scratch=60 %lfo_dest=0 %lfo_depth=10 %lfo_fade=40 o5 l8 c e g e\nB @1 %poly=1 %humanize=80 %osc2=1 %sub=30 %fenv=40 %cutoff=70 %release=60 o4 l8 'c e g' 'c f a' c e 'c e g >c' r 'c d e f g a b >c'4");
}

#[test]
fn mod_envelopes_render_without_allocating() {
    exercise("#synth va\nA t120 @1 %poly=0 %fenv=60 %fattack=20 %fsustain=40 %frelease=30 %menv1_attack=10 %menv1_sustain=50 %mod1_src=9 %mod1_dst=1 %mod1_amt=180 %menv2_decay=5 %mod2_src=10 %mod2_dst=2 %mod2_amt=60 o4 l8 'c e g' c e g\nB @1 %poly=1 %fenv=60 %fattack=20 %fsustain=40 %frelease=30 %mseg_loop=1 %mod1_src=12 %mod1_dst=1 %mod1_amt=160 %mod2_src=12 %mod2_dst=2 %mod2_amt=60 o4 l8 'c e g' r 'c f a'");
}

#[test]
fn osc2_extensions_render_without_allocating() {
    // ハードシンク・リング・2 つ目の発振器のユニゾン・ノイズの層を、単音・和音（パラフォニック）・ポリで鳴らす
    exercise("#synth va\nA t120 @1 %poly=0 %osc2=1 %osc2_mix=80 %sync=1 %sync_pitch=9 %ring=40 %osc2_voices=5 %osc2_det=50 %width=100 %noise=30 %noise_tone=40 %lfo_dest=15 %lfo_depth=30 o4 l8 c e g 'c e g'\nB @1 %poly=1 %osc2=1 %osc2_mix=70 %sync=1 %sync_pitch=5 %osc2_voices=3 %noise=20 %lfo_dest=16 %lfo_depth=40 o4 l8 'c e g' r 'c f a'\nC @1 %osc2=2 %osc2_mix=60 %ring=100 %osc2_voices=7 o3 l4 c g");
}

#[test]
fn delay_extensions_render_without_allocating() {
    exercise("#synth va\nA t120 @1 %dly=80 %dly_mode=1 %dly_steps=3 %dly_steps_r=5 %dly_feel=1 %dly_wow=60 %dly_sat=50 o4 l8 c e g 'c e g'\nB @1 %dly=60 %dly_mode=2 o3 l4 c g");
}

#[test]
fn reverb_types_render_without_allocating() {
    exercise("#synth va\nA t120 @1 %rev=80 %rev_type=1 o4 l8 c e g 'c e g'\nB @5 %rev=80 %rev_type=2 %rev_len=20 o2 l4 c g\nC @1 %rev=60 %rev_type=3 %rev_len=40 %shimmer=30 o4 l8 c e g r");
}

#[test]
fn filter_extensions_render_without_allocating() {
    exercise("#synth va\nA t120 @1 %poly=0 %fmode=1 %cutoff=50 %res=80 %fdrive=60 %fenv=40 o3 l8 c e g 'c e g'\nB @1 %poly=1 %f2=1 %f2_type=1 %f2_cut=80 %cutoff=60 o4 l8 'c e g' r 'c f a'\nC @1 %f2=2 %f2_type=2 %f2_cut=40 %fdrive=30 o3 l4 c g");
}

#[test]
fn step_and_mseg_render_without_allocating() {
    exercise("#synth va\nA t120 @1 %cutoff=40 %step_n=4 %step_rate=2 %step_glide=30 %stp1=100 %stp2=20 %stp3=70 %stp4=0 %mod1_src=11 %mod1_dst=1 %mod1_amt=170 %mseg_loop=1 %mseg_t2=20 %mod2_src=12 %mod2_dst=2 %mod2_amt=40 o3 l8 c e g 'c e g'\nB @1 %poly=1 %step_n=8 %stp1=100 %stp3=100 %mod1_src=11 %mod1_dst=2 %mod1_amt=0 %mod2_src=12 %mod2_dst=1 %mod2_amt=150 o4 l8 'c e g' r 'c f a'");
}

#[test]
fn gate_deess_exciter_imager_fshift_render_without_allocating() {
    exercise("#synth va\nA t120 @1 %gate_th=40 %gate_rel=10 %gate_hold=20 %step_key=1 %fshift_fb=60 %stut=16 %stut_dot=1 %deess=70 %deess_th=10 %exc=50 %img=160 %img_mono=40 %fshift=130 %fshift_mix=60 %osc2=1 %osc2_voices=5 o3 l8 c e g 'c e g'\nB @1 %poly=1 %img=0 %fshift=80 %exc=30 o4 l8 'c e g' r 'c f a'\nC @7 %gate_th=20 %deess=100 o5 l8 c c c c");
}

#[test]
fn stutter_renders_without_allocating() {
    exercise("#synth va\nA t138 @1 %stut=16 %stut_gate=60 o3 l16 [c e g >c<]8\nB @1 o3 l8 c %stut=12 d e %stut=0 f");
}

#[test]
fn multiband_comp_and_wavetable_render_without_allocating() {
    exercise(
        "#synth va\n\
         A t138 @13 %wt=3 %wt_pos=40 %wt_warp=30 %voices=5 %lfo_dest=9 %lfo_depth=50 %mbc=80 o3 l16 [c e g >c<]8\n\
         B @3 %mbc=100 %mbc_speed=90 %ord_mbc=1 o2 l8 [c g]4\n\
         C @1 %mst_mbc=100 o4 l4 c e g\n",
    );
}

#[test]
fn tape_tstop_and_crackle_render_without_allocating() {
    exercise(
        "#synth va\n\
         A t138 @1 %tape=80 %tape_flutter=150 %tape_sat=120 o3 l16 [c e g >c<]8\n\
         B @5 %tstop=100,4 o2 l4 [c c c c]4\n\
         C @0 %mst_crk=100 %mst_crk_big=50 o4 l4 'c e g'\n",
    );
}

#[test]
fn fmx_renders_without_allocating() {
    exercise(
        "#synth va\n\
         A t138 @15 %fmx_ops=3 %fmx_algo=2 %fmx2_ratio=350 %fmx2_env=100 %fmx_fb=30 %fm_uni=3 %fm_drift=50 o3 l16 [c e g >c<]8\n\
         B @15 %poly=1 %fmx_ops=2 o4 l4 'c e g' 'a > c e'\n",
    );
}

#[test]
fn additive_renders_without_allocating() {
    // 加算合成（@16）：全部の部品（底打ち・粒・響板・うなり・打弦・強さ連動・音域の補正・ユニゾン）を使う
    exercise(
        "#synth va\n\
         A t138 @16 %add_n=32 %fm_uni=3 %fm_det=4 %add_thump=40 %add_thump_var=80 %add_click=30 %add_body=60 \
         %add_beat=40 %add_strike=60 %add_vel=50 %add_lev=80 %add_even=6 %add_fund=6 %add_after=35 %add_key=40 \
         %rev=40 %rev_low=60 o3 l16 [c e g >c<]8\n\
         B @16 %poly=1 %fm_uni=2 %add_thump=30 %add_click=20 o4 l4 'c e g' 'a > c e'\n",
    );
}

#[test]
fn pedal_and_resonance_render_without_allocating() {
    // ダンパーペダル（16 音の保持）と弦の共鳴（88 本の共振器）、2 ページ目の番号（poly_norm・reso_decay）
    exercise(
        "#synth va\n\
         A t138 @16 %poly=1 %poly_norm=60 %reso=70 %reso_decay=80 %rev=40 %pedal=1 o3 l16 [c e g >c< e g >c e<]4 \
         %pedal=0 [c e g]2 %pedal=1 'c e g >c<'1 %pedal=0 r2\n",
    );
}

#[test]
fn fm_unison_and_drift_render_without_allocating() {
    exercise(
        "#synth va\n\
         A t138 @12 %fm_ratio=200 %fm_index=15 %fm_uni=4 %fm_det=40 %fm_drift=100 o3 l16 [c e g >c<]8\n\
         B @12 %fm_uni=3 %fm_drift=50 o4 l4 'c e g' 'a > c e'\n",
    );
}

#[test]
fn bus_renders_without_allocating() {
    exercise(
        "#synth va\n\
         A t138 @1 %bus=3 o3 l16 [c e g >c<]8\n\
         B @0 %bus=3 o4 l8 [c g]4\n\
         C @3 %comp=80 %tdrive=40 %mbc=60 r1\n",
    );
}

#[test]
fn sampler_renders_without_allocating() {
    use pikopiko::synth::va::{DrumSample, VaSynth};
    use std::sync::Arc;
    let (song, _) = pikopiko::synth::compile(
        "#synth va\nA t160 @14 %smp=0 o3 l8 [c e g >c<]4\nB @14 %smp=0 %smp_loop=1 o2 l1 c",
    );
    let song = Arc::new(song.unwrap());
    let rec: Vec<f32> = (0..4800).map(|i| (i as f32 * 0.05).sin() * 0.8).collect();
    let mut synth = VaSynth::new(song.primary_synth(), 48_000, song.tracks.len());
    synth
        .set_sample(
            0,
            Some(
                DrumSample::from_mono(&rec, 44_100)
                    .unwrap()
                    .with_root_key(60),
            ),
        )
        .unwrap();
    let mut p = pikopiko::Player::with_synth(song, 48_000, Box::new(synth));
    let mut buf = vec![[0.0f32; 2]; 256];
    let n = allocations(|| {
        for _ in 0..1000 {
            p.render(&mut buf);
        }
    });
    assert_eq!(n, 0, "render allocated {n} times");
}

#[test]
fn reverse_reverb_renders_without_allocating() {
    // 先読みを入れ、速い音（膨らみの置き場が満杯になる）・和音・ミュートされたトラック・ショットを混ぜる
    exercise(
        "#synth va rrev_lead=200\n\
         A t138 @1 %rrev=100 %rrev_len=200 %rev=30 o4 l16 [c e g >c<]16\n\
         B @2 %rrev=60 %rrev_len=50 o3 l4 ['c e g' 'd f a']8\n\
         C @5 %bus=0 o1 [a4]16",
    );
}

#[test]
fn supersaw_quality_params_render_without_allocating() {
    exercise("#synth va\nA t120 @1 %voices=9 %uni_blend=80 %uni_curve=70 %uni_drift=60 %hpf=40 %hpf_key=100 %phase_mode=1 o3 l8 c e g 'c e g'\nB @1 %poly=1 %voices=7 %uni_curve=30 %uni_drift=100 %hpf=30 %hpf_key=50 %phase_mode=2 o4 l8 'c e g' r 'c f a'");
}

/// 取り込んだウェーブテーブル（`#wavetable`、`%wt=9`）：表は音源を作るときに作り、鳴らす間は読むだけ。
/// 列の間（`wt_pos` を LFO で動かす）・段の間（高い音へ上がる）・空のスロット・ポリフォニックも通す。
#[test]
fn imported_wavetable_renders_without_allocating() {
    use pikopiko::compiler::include::{Files, Include};
    let dir = std::env::temp_dir().join(format!("pikopiko-rt-wt-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let pcm: Vec<[f32; 2]> = (0..2048 * 8)
        .map(|i| {
            let (f, t) = (i / 2048, (i % 2048) as f32 / 2048.0);
            let v = (1..=f * 4 + 1)
                .map(|h| (std::f32::consts::TAU * h as f32 * t).sin() / h as f32)
                .sum::<f32>()
                * 0.4;
            [v, v]
        })
        .collect();
    std::fs::write(
        dir.join("t.wav"),
        pikopiko::export::wav::encode_pcm16(&pcm, 44_100),
    )
    .unwrap();
    let files = Files::new(&dir);
    let opts = pikopiko::CompileOptions::default()
        .with_synths(pikopiko::synth::ALL)
        .with_include(Some(&files as &dyn Include));
    let (song, diags) = pikopiko::compile_with(
        "#synth va\n#wavetable 2 \"t.wav\"\n\
         A t150 @13 %wt=9 %wt_slot=2 %voices=7 %detune=40 %lfo_dest=9 %lfo_rate=40 %lfo_depth=100 \
         o2 l8 [c g >c g >c g >c g <<<]2\n\
         B @13 %poly=1 %wt=9 %wt_slot=2 %voices=3 o4 l4 'c e g b'2 'd f a'2\n\
         C @13 %wt=9 %wt_slot=5 o4 l4 c d e f",
        &opts,
    );
    assert!(diags.is_empty(), "{diags:?}");
    let mut p = pikopiko::synth::player(Arc::new(song.unwrap()), 48_000);
    let mut buf = vec![[0.0f32; 2]; 256];
    let n = allocations(|| {
        for _ in 0..1000 {
            p.render(&mut buf);
        }
    });
    std::fs::remove_dir_all(&dir).ok();
    assert_eq!(n, 0, "render() の中で {n} 回確保した");
}
