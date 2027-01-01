//! 機種をまたいで同じ音（同じサンプル列）になることを確かめる。
//!
//! 三角関数・指数関数は `libm`（pure Rust）だけを使うので、CPU や OS が違っても結果は
//! ビット単位で同じになるはず。ここでは書き出したサンプル列のハッシュを固定値と比べる。
//! 別の機種（Windows・macOS・ARM）でこのテストが落ちたら、どこかで標準ライブラリの
//! 数学関数を使っている。音を意図して変えたときは、値を更新する。
#![cfg(feature = "va")]

use super::sound_hash::hash;

/// 音色・エフェクトをひととおり使う短い曲。
const SONG: &str = "#synth va
A t140 @5 %duck_attack=3 %rev_pre=20 %dly_lowcut=40 %cho_rate=12 o1 [a4]4
B @1 %voices=11 %cho=40 %rev=30 %dly=30 %duck=70 %lfo_dest=1 %lfo_depth=30 %lfo_sync=8 o4 l8 [a >c e a<]4
C @0 %osc2=1 %osc2_fine=60 %sub=50 %drive=30 %ftype=0 %fslope=1 %cutoff=50 %res=40 %fenv=50 o2 l16 [r a a a]8
D @2 %pw=30 %lfo_dest=4 %lfo_depth=50 %lfo_wave=1 %lfo_rate=30 %hpf=30 o5 l4 [c e]4
E @7 %decay=5 o5 l16 [c c r c]8
F @8 o4 [r4 c4]4
G @10 %decay=80 %ftype=2 o4 c1
H @11 %decay=120 o1 a2 e2
I @3 %lfo_dest=2 %lfo_depth=100 %lfo_wave=4 %lfo_sync=1 o5 a1
";

#[test]
fn same_samples_on_every_machine() {
    let (song, diags) = pikopiko::synth::compile(SONG);
    assert!(diags.is_empty(), "{diags:?}");
    let pcm = pikopiko::synth::render(&song.unwrap(), 48_000, 0);
    assert_eq!(hash(&pcm), EXPECTED, "len {}", pcm.len());
}

const EXPECTED: u64 = 2342633962361719751;

/// 和音（同時発音）を使う短い曲。
const CHORDS: &str = "#synth va
A t138 @1 %osc2=1 %osc2_oct=3 %sub=30 %cutoff=80 %fenv=30 %lfo_dest=0 %lfo_depth=10 o4 l4 'c e g' & 'c f a' 'd g b' c 'c e g > c'2
B @3 q6 o3 l8 ['c g' 'e b']4
";

#[test]
fn same_chord_samples_on_every_machine() {
    let (song, diags) = pikopiko::synth::compile(CHORDS);
    assert!(diags.is_empty(), "{diags:?}");
    let pcm = pikopiko::synth::render(&song.unwrap(), 48_000, 0);
    assert_eq!(hash(&pcm), CHORD_EXPECTED, "len {}", pcm.len());
}

const CHORD_EXPECTED: u64 = 16523950281942405137;

/// 後から足したエフェクト（シマーなど）を使う短い曲。
const EFFECTS: &str = "#synth va
A t100 @1 %rev=70 %rev_size=95 %rev_damp=5 %shimmer=80 o4 l2 'c e g' 'a > c e' r1
";

#[test]
fn same_effect_samples_on_every_machine() {
    let (song, diags) = pikopiko::synth::compile(EFFECTS);
    assert!(diags.is_empty(), "{diags:?}");
    let pcm = pikopiko::synth::render(&song.unwrap(), 48_000, 0);
    assert_eq!(hash(&pcm), EFFECTS_EXPECTED, "len {}", pcm.len());
}

const EFFECTS_EXPECTED: u64 = 1425412144365840145;

/// フェイザー・フランジャー（トラックごと）を使う短い曲。
const MODULATION: &str = "#synth va
A t120 @1 %phaser=80 %ph_rate=8 %ph_fb=60 o4 l8 [c e g >c<]2
B @0 %flanger=70 %fl_rate=4 %fl_fb=70 o3 l4 c g c g
";

#[test]
fn same_modulation_samples_on_every_machine() {
    let (song, diags) = pikopiko::synth::compile(MODULATION);
    assert!(diags.is_empty(), "{diags:?}");
    let pcm = pikopiko::synth::render(&song.unwrap(), 48_000, 0);
    assert_eq!(hash(&pcm), MODULATION_EXPECTED, "len {}", pcm.len());
}

const MODULATION_EXPECTED: u64 = 3394837031098010115;

/// ビットクラッシャーを使う短い曲。
const CRUSH: &str = "#synth va
A t120 @1 %crush_bits=5 %crush_rate=110 o4 l8 [c e g >c<]2
B @2 %crush_bits=3 o3 l4 c g
";

#[test]
fn same_crush_samples_on_every_machine() {
    let (song, diags) = pikopiko::synth::compile(CRUSH);
    assert!(diags.is_empty(), "{diags:?}");
    let pcm = pikopiko::synth::render(&song.unwrap(), 48_000, 0);
    assert_eq!(hash(&pcm), CRUSH_EXPECTED, "len {}", pcm.len());
}

const CRUSH_EXPECTED: u64 = 14243936865615810575;

/// コンプレッサーと EQ を使う短い曲。
const DYNAMICS: &str = "#synth va
A t120 @1 %comp=70 %comp_attack=3 %eq_freq=80 %eq_gain=34 %eq_q=15 o4 l8 v15 c v8 e v15 g v8 >c<
B @5 %comp=50 %eq_freq=30 %eq_gain=14 o1 [a4]4
";

#[test]
fn same_dynamics_samples_on_every_machine() {
    let (song, diags) = pikopiko::synth::compile(DYNAMICS);
    assert!(diags.is_empty(), "{diags:?}");
    let pcm = pikopiko::synth::render(&song.unwrap(), 48_000, 0);
    assert_eq!(hash(&pcm), DYNAMICS_EXPECTED, "len {}", pcm.len());
}

const DYNAMICS_EXPECTED: u64 = 17988462716403476814;

/// 2 つ目の LFO・LFO の行き先・音程のエンベロープを使う短い曲。
const LFO2: &str = "#synth va
A t128 @1 %lfo_dest=1 %lfo_depth=40 %lfo_sync=4 %lfo2_dest=2 %lfo2_depth=80 %lfo2_wave=1 %lfo2_sync=2 %penv=52 %pdecay=8 o4 l4 'c e g' 'a > c e'
B @2 %osc2=3 %lfo_dest=5 %lfo_depth=70 %lfo_wave=4 %lfo_rate=60 %lfo2_dest=3 %lfo2_depth=50 %lfo2_key=1 %penv=36 %pdecay=20 o5 l8 c e g e
";

#[test]
fn same_lfo2_samples_on_every_machine() {
    let (song, diags) = pikopiko::synth::compile(LFO2);
    assert!(diags.is_empty(), "{diags:?}");
    let pcm = pikopiko::synth::render(&song.unwrap(), 48_000, 0);
    assert_eq!(hash(&pcm), LFO2_EXPECTED, "len {}", pcm.len());
}

const LFO2_EXPECTED: u64 = 4672659371018930430;

/// FM の音色（`@12`）を使う短い曲。
const FM: &str = "#synth va
A t120 @12 %fm_ratio=350 %fm_index=10 %fm_env=40 %fm_decay=20 %decay=60 %sustain=0 o6 l8 c e g >c<
B @12 %fm_ratio=100 %fm_index=15 %fm_fb=60 %lfo_dest=6 %lfo_depth=40 %lfo_sync=4 %osc2=3 %sub=20 o4 l4 'c e g' 'f a > c'
";

#[test]
fn same_fm_samples_on_every_machine() {
    let (song, diags) = pikopiko::synth::compile(FM);
    assert!(diags.is_empty(), "{diags:?}");
    let pcm = pikopiko::synth::render(&song.unwrap(), 48_000, 0);
    assert_eq!(hash(&pcm), FM_EXPECTED, "len {}", pcm.len());
}

const FM_EXPECTED: u64 = 17792318286060449997;

/// フォルマント（母音）のフィルターを使う短い曲。
const FORMANT: &str = "#synth va
A t140 @1 %voices=5 %formant=100 %vowel=0 %formant_shift=17 %vowel=300,2 o5 l8 c e g e c e g e
B @0 %formant=60 %vowel=200 %lfo_dest=7 %lfo_depth=50 %lfo_sync=4 o4 l4 'c e' g
";

#[test]
fn same_formant_samples_on_every_machine() {
    let (song, diags) = pikopiko::synth::compile(FORMANT);
    assert!(diags.is_empty(), "{diags:?}");
    let pcm = pikopiko::synth::render(&song.unwrap(), 48_000, 0);
    assert_eq!(hash(&pcm), FORMANT_EXPECTED, "len {}", pcm.len());
}

const FORMANT_EXPECTED: u64 = 150667680599414156;

/// 弦楽器向けの部品（胴の共鳴・弓のノイズ・LFO のフェードイン）とポリフォニック（`humanize` を含む）。
const STRINGS: &str = "#synth va
A t96 @0 %body=80 %bow=30 %scratch=50 %lfo_dest=0 %lfo_depth=6 %lfo_rate=55 %lfo_fade=60 %attack=8 %release=20 o5 l4 e f+ g2
B @0 %poly=1 %humanize=60 %body=70 %body_shift=19 %bow=20 %attack=15 %release=40 %cutoff=95 o4 l2 'c e g' & 'c f a' 'd g b' c
";

#[test]
fn same_strings_samples_on_every_machine() {
    let (song, diags) = pikopiko::synth::compile(STRINGS);
    assert!(diags.is_empty(), "{diags:?}");
    let pcm = pikopiko::synth::render(&song.unwrap(), 48_000, 0);
    assert_eq!(hash(&pcm), STRINGS_EXPECTED, "len {}", pcm.len());
}
const STRINGS_EXPECTED: u64 = 352137609697058161;

/// マスターの仕上げ（重低音・サチュレーション・リミッター）とセンド（シマーつきのリバーブ・
/// ディレイ・コーラス）を強めにかける短い曲。
const MASTER: &str = "#synth va
A t150 %bass_boost=9 %sat=60 %shimmer=40 %rev_size=70 @5 o1 [a4]4
B @1 %voices=7 %rev=40 %dly=40 %cho=30 o4 l8 [a >c e a<]4
C @0 %drive=20 o2 l16 [r a a a]8
";

#[test]
fn same_master_samples_on_every_machine() {
    let (song, diags) = pikopiko::synth::compile(MASTER);
    assert!(diags.is_empty(), "{diags:?}");
    let pcm = pikopiko::synth::render(&song.unwrap(), 48_000, 0);
    assert_eq!(hash(&pcm), MASTER_EXPECTED, "len {}", pcm.len());
}

const MASTER_EXPECTED: u64 = 9283028817739795348;

/// 4 バンドの EQ（種類・歪みの前）、トラック単位の歪み（種類・2 倍のレート）、1 音ずつの歪みの
/// 種類、ワウを使う短い曲。
const GUITAR: &str = "#synth va
A t140 @0 %osc2=1 %osc2_fine=53 %tdrive=70 %tdrive_type=2 %tdrive_os=1 %eq_type=5 %eq_freq=25 %eq_pre=1 %eq2_type=2 %eq2_freq=33 %eq2_gain=30 %eq3_type=1 %eq3_freq=89 %eq3_gain=30 %eq4_type=4 %eq4_freq=101 %eq4_q=7 o3 l8 ['e b' 'e b' 'g d' 'a e']2
B @1 %drive=40 %drive_type=2 %tdrive=40 %tdrive_type=3 %eq_type=1 %eq_freq=70 %eq_gain=44 %eq_q=40 %lfo_dest=8 %lfo_depth=60 %lfo_sync=8 o4 l4 [c e g e]2
C @3 %drive=60 %drive_type=1 %tdrive=60 %tdrive_type=1 %eq2_type=6 %eq2_freq=60 %eq3_type=3 %eq3_freq=95 %eq3_gain=12 o5 l8 [c g]4
";

#[test]
fn same_guitar_samples_on_every_machine() {
    let (song, diags) = pikopiko::synth::compile(GUITAR);
    assert!(diags.is_empty(), "{diags:?}");
    let pcm = pikopiko::synth::render(&song.unwrap(), 48_000, 0);
    assert_eq!(hash(&pcm), GUITAR_EXPECTED, "len {}", pcm.len());
}

const GUITAR_EXPECTED: u64 = 3817573875955578582;

/// グラニュラー（逆再生・高さのばらつき・拍に合わせる刻み・音の高さに合わせる並び・凍結・
/// 読む位置の時間変化・並ぶ位置・コードモード・粒の音量の形・ばらつき・位相合わせ）を使う短い曲。
const GRANULAR: &str = "#synth va
A t120 @1 %attack=20 %release=40 %grain=80 %gr_size=120 %gr_density=40 %gr_pos=25 %gr_spread=40 %gr_pitch=36 %gr_jitter=20 %gr_rev=30 %gr_width=80 %rev=40 o4 l2 'c e g' 'a > c e' %gr_freeze=1 %gr_pos=0 %gr_pos=100,1 r1
B @0 %grain=100 %gr_track=1 %gr_size=6 %gr_pitch=30 %gr_spread=0 %tdrive=50 o2 l8 [c c g f]2
C @3 %grain=60 %gr_sync=2 %gr_atk=12 %gr_dcy=12 %gr_chord=6 %gr_crange=8 %gr_strum=3 %gr_ljit=40 %ord_grain=9 o5 l8 [c g]4
D @0 %grain=100 %gr_track=1 %gr_align=1 %gr_count=6 %gr_tjit=30 %gr_curve=20 o3 l4 c e
";

#[test]
fn same_granular_samples_on_every_machine() {
    let (song, diags) = pikopiko::synth::compile(GRANULAR);
    assert!(diags.is_empty(), "{diags:?}");
    let pcm = pikopiko::synth::render(&song.unwrap(), 48_000, 0);
    assert_eq!(hash(&pcm), GRANULAR_EXPECTED, "len {}", pcm.len());
}

const GRANULAR_EXPECTED: u64 = 9677753028044636267;

/// マルチバンドコンプ（トラックとマスター）とウェーブテーブル（表・位置・ワープ・LFO・ユニゾン）を使う短い曲。
const MBC_WAVETABLE: &str = "#synth va
A t120 @13 %wt=2 %wt_pos=30 %wt_warp=40 %voices=5 %detune=20 %lfo_dest=9 %lfo_depth=60 %lfo_rate=40 %mbc=70 %mbc_speed=60 o3 l4 c e g > c
B @13 %wt=5 %wt_pos=0 %wt_pos=100,2 %voices=1 %mbc=100 %mbc_low=150 %mbc_high=3000 %ord_mbc=2 o4 l2 a e
C @3 %mst_mbc=80 %mst_mbc_low=100 %mst_mbc_high=4000 o2 l8 [c c g f]2
";

#[test]
fn same_mbc_wavetable_samples_on_every_machine() {
    let (song, diags) = pikopiko::synth::compile(MBC_WAVETABLE);
    assert!(diags.is_empty(), "{diags:?}");
    let pcm = pikopiko::synth::render(&song.unwrap(), 48_000, 0);
    assert_eq!(hash(&pcm), MBC_WAVETABLE_EXPECTED, "len {}", pcm.len());
}

const MBC_WAVETABLE_EXPECTED: u64 = 6448134926851657285;

/// FM のユニゾンとドリフト（声の数・ずらし・広がり・ドリフト）を使う短い曲。
const FM_UNISON: &str = "#synth va
A t120 @12 %fm_ratio=200 %fm_index=15 %fm_uni=4 %fm_det=40 %fm_drift=80 %width=90 o3 l4 c e g > c
B @12 %fm_ratio=350 %fm_index=10 %fm_fb=20 %fm_uni=2 %fm_det=20 o5 l8 [c g]4
";

#[test]
fn same_fm_unison_samples_on_every_machine() {
    let (song, diags) = pikopiko::synth::compile(FM_UNISON);
    assert!(diags.is_empty(), "{diags:?}");
    let pcm = pikopiko::synth::render(&song.unwrap(), 48_000, 0);
    assert_eq!(hash(&pcm), FM_UNISON_EXPECTED, "len {}", pcm.len());
}

const FM_UNISON_EXPECTED: u64 = 5208321628600283135;

/// 多オペレーター FM（`@15`）：3 本のアルゴリズム・帰還・オペレーターごとの減衰・ユニゾン・和音を使う短い曲。
const FMX: &str = "#synth va
A t120 @15 %fmx_ops=3 %fmx_algo=1 %fmx2_ratio=350 %fmx2_level=60 %fmx2_env=100 %fmx2_decay=20 %fmx3_ratio=100 %fmx3_level=30 %fmx_fb=20 %fm_uni=2 %fm_det=20 o3 l4 c e g > c
B @15 %fmx_ops=2 %fmx_algo=0 %fmx2_ratio=140 %fmx2_level=40 o4 l4 'c e g' 'a > c e'
D @15 %fmx_ops=6 %fmx_algo=21 %fmx2_ratio=200 %fmx2_level=30 %fmx3_ratio=300 %fmx3_level=20 %fmx4_ratio=500 %fmx4_level=15 %fmx4_env=60 %fmx5_ratio=350 %fmx5_level=20 %fmx6_ratio=100 %fmx6_level=40 %fmx_fb=25 o3 l8 [c e g]4
E @15 %fmx_ops=5 %fmx_algo=3 %fmx2_ratio=150 %fmx2_level=30 %fmx4_ratio=300 %fmx5_level=20 o4 l4 [c g]4
C @15 %fmx_ops=4 %fmx_algo=2 %fmx2_ratio=200 %fmx2_level=40 %fmx3_ratio=350 %fmx3_level=50 %fmx3_env=80 %fmx4_ratio=100 %fmx4_level=20 %fmx_fb=15 o3 l8 [c g]4
";

#[test]
fn same_fmx_samples_on_every_machine() {
    let (song, diags) = pikopiko::synth::compile(FMX);
    assert!(diags.is_empty(), "{diags:?}");
    let pcm = pikopiko::synth::render(&song.unwrap(), 48_000, 0);
    assert_eq!(hash(&pcm), FMX_EXPECTED, "len {}", pcm.len());
}

/// テープ風・テープストップ・クラックル：揺れ・飽和・止まる音・粒を全部使う短い曲。
const TAPE: &str = "#synth va
A t120 @1 %cutoff=100 %tape=70 %tape_flutter=150 o3 l8 c e g > c < g e c4
B @5 %tstop=0 o2 l4 c c %tstop=100,2 c c c c
C @0 %mst_crk=70 %mst_crk_big=30 %mst_crk_lvl=60 o4 l2 'ceg' 'dfa'
";

#[test]
fn same_tape_samples_on_every_machine() {
    let (song, diags) = pikopiko::synth::compile(TAPE);
    assert!(diags.is_empty(), "{diags:?}");
    let pcm = pikopiko::synth::render(&song.unwrap(), 48_000, 0);
    assert_eq!(hash(&pcm), TAPE_EXPECTED, "len {}", pcm.len());
}

const TAPE_EXPECTED: u64 = 8930538129166910742;

// トラックの番号を名前で決める（C・D・E の並び）ようにして更新した（2026-11-18）
const FMX_EXPECTED: u64 = 1700688432631539421;

/// バス（2 つのトラックを 3 つ目のトラックのエフェクトに通す）を使う短い曲。
const BUS: &str = "#synth va
A t120 @1 %bus=3 o3 l4 c e g > c
B @0 %bus=3 o4 l8 [c g]4
C @3 %comp=80 %tdrive=40 %mbc=60 %rev=30 r1
";

#[test]
fn same_bus_samples_on_every_machine() {
    let (song, diags) = pikopiko::synth::compile(BUS);
    assert!(diags.is_empty(), "{diags:?}");
    let pcm = pikopiko::synth::render(&song.unwrap(), 48_000, 0);
    assert_eq!(hash(&pcm), BUS_EXPECTED, "len {}", pcm.len());
}

const BUS_EXPECTED: u64 = 3679860856174106778;

/// サンプラー（登録した録音を音符の高さで鳴らす。1 回だけ・繰り返し・開始位置）の短い曲。
#[test]
fn same_sampler_samples_on_every_machine() {
    use pikopiko::synth::va::{DrumSample, VaSynth};
    // 録音も機種によらず同じにする。標準の `f32::sin` は OS の数学ライブラリを呼ぶことがあり、
    // 機種で最後の桁が変わって、合成が同じでもハッシュが合わなくなる（Windows で外れた）。
    let rec: Vec<f32> = (0..9_600)
        .map(|i| pikopiko_runtime::kit::m::sin(i as f32 * 0.06) * 0.7 * (1.0 - i as f32 / 9_600.0))
        .collect();
    let src = "#synth va
A t120 @14 %smp=0 %release=10 o4 l4 c e g > c
B @14 %smp=0 %smp_loop=1 %smp_start=20 %cutoff=90 o3 l2 c g
";
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    let song = song.unwrap();
    let mut synth = VaSynth::new(song.primary_synth(), 48_000, song.tracks.len());
    synth
        .set_sample(
            0,
            Some(
                DrumSample::from_mono(&rec, 48_000)
                    .unwrap()
                    .with_root_key(60),
            ),
        )
        .unwrap();
    let pcm = pikopiko::render_to_vec_with(&song, 48_000, Box::new(synth));
    assert_eq!(hash(&pcm), SAMPLER_EXPECTED, "len {}", pcm.len());
}

const SAMPLER_EXPECTED: u64 = 5118887460799207713;

/// 加算合成（@16）を、全部の部品を使って鳴らす曲。ポリフォニックと単音の両方。
const ADDITIVE: &str = "#synth va
A t120 @16 %add_n=32 %add_tilt=11 %add_fund=6 %add_inh=8 %add_even=6 %add_lev=80 %fm_uni=3 %fm_det=4 %width=40 %add_decay=12 %add_after=35 %add_key=40 %add_body=60 %add_strike=60 %add_beat=40 %add_thump=30 %add_thump_var=80 %add_click=25 %add_vel=50 %rev=40 %rev_low=60 o4 v11 l8 [b >c+ f+]4
B @16 %poly=1 %fm_uni=2 %add_thump=30 %add_thump_var=80 %add_click=20 o3 l4 'c e g' 'a > c e'
";

#[test]
fn same_additive_samples_on_every_machine() {
    let (song, diags) = pikopiko::synth::compile(ADDITIVE);
    assert!(diags.is_empty(), "{diags:?}");
    let pcm = pikopiko::synth::render(&song.unwrap(), 48_000, 0);
    assert_eq!(hash(&pcm), ADDITIVE_EXPECTED, "len {}", pcm.len());
}

const ADDITIVE_EXPECTED: u64 = 11827443471198178988;

// ---- 経路ごとのハッシュ ----
//
// 何のためにあるか：エンジンの内部（単音・パラフォニックの和音・ポリフォニック・ドラム）を
// 作り直すときに、音が 1 サンプルも変わらないことを経路ごとに確かめるため。上の曲は機能ごとに
// 分けてあるが、後から足した機能（フィルターのエンベロープの ADSR・汎用のエンベロープ・ステップ変調・
// 多段エンベロープ・2 つ目の発振器の拡張・ノイズの層・表情・ペダル）と、全部のドラムを通る曲がない。
// どれかが外れたら、その経路の作り直しで計算の順番が変わっている。

/// 変調のソース（フィルターのエンベロープの ADSR・汎用のエンベロープ 2 本・ステップ変調・多段エンベロープ・
/// スロット・表情）を、単音とパラフォニックの和音で通す曲。
const MOD_SOURCES: &str = "#synth va
A t120 @1 %fenv=60 %fattack=20 %fsustain=40 %frelease=30 %menv1_attack=10 %menv1_sustain=50 %mod1_src=9 %mod1_dst=1 %mod1_amt=180 %menv2_decay=5 %mod2_src=10 %mod2_dst=2 %mod2_amt=60 o4 l8 'c e g' c e g & a 'c f a'4 r4
B @1 %cutoff=40 %step_n=4 %step_rate=2 %step_glide=30 %stp1=100 %stp2=20 %stp3=70 %stp4=0 %mod1_src=11 %mod1_dst=1 %mod1_amt=170 %mseg_loop=1 %mseg_t2=20 %mod2_src=12 %mod2_dst=2 %mod2_amt=40 %mod3_src=7 %mod3_dst=0 %mod3_amt=110 o3 l8 c e g 'c e g' c e g4
C @0 %fmode=1 %res=60 %fdrive=40 %f2=1 %f2_type=1 %f2_cut=80 %expr=30 %expr=100,1 o4 l4 a 'a > c e' r2
";

#[test]
fn same_mod_source_samples_on_every_machine() {
    let (song, diags) = pikopiko::synth::compile(MOD_SOURCES);
    assert!(diags.is_empty(), "{diags:?}");
    let pcm = pikopiko::synth::render(&song.unwrap(), 48_000, 0);
    assert_eq!(hash(&pcm), MOD_SOURCES_EXPECTED, "len {}", pcm.len());
}

const MOD_SOURCES_EXPECTED: u64 = 4412963566744091924;

/// 2 つ目の発振器の拡張（ハードシンク・リング・ユニゾン）とノイズの層を、単音・パラフォニックの和音・
/// ポリフォニックの 3 つの経路で通す曲。
const OSC2_PATHS: &str = "#synth va
A t120 @1 %osc2=1 %osc2_mix=80 %sync=1 %sync_pitch=9 %ring=40 %osc2_voices=5 %osc2_det=50 %width=100 %noise=30 %noise_tone=40 %lfo_dest=15 %lfo_depth=30 o4 l8 c e g 'c e g' 'c f a'4 r4
B @1 %poly=1 %osc2=1 %osc2_mix=70 %sync=1 %sync_pitch=5 %osc2_voices=3 %noise=20 %lfo_dest=16 %lfo_depth=40 o4 l8 'c e g' r 'c f a' c4 r4
C @1 %osc2=2 %osc2_mix=60 %ring=100 %osc2_voices=7 o3 l4 c g 'c g' r
D @3 %osc2=3 %osc2_oct=3 %ring=100 %osc2_mix=100 %poly=1 o5 l4 'c e' g r2
";

#[test]
fn same_osc2_path_samples_on_every_machine() {
    let (song, diags) = pikopiko::synth::compile(OSC2_PATHS);
    assert!(diags.is_empty(), "{diags:?}");
    let pcm = pikopiko::synth::render(&song.unwrap(), 48_000, 0);
    assert_eq!(hash(&pcm), OSC2_PATHS_EXPECTED, "len {}", pcm.len());
}

const OSC2_PATHS_EXPECTED: u64 = 12891302763455809132;

/// ポリフォニックの経路：フィルターのエンベロープの ADSR、つないだ音（`&`。和音の後ろには書けない）、
/// 鳴らせる数（16）を超えたときの使い回し、ペダル、ばらつき（`humanize`）、FM の深さのエンベロープ、
/// 音程のエンベロープ、サブオシレーター、ポリフォニックから単音への切り替え。
const POLY_PATHS: &str = "#synth va
A t140 @1 %poly=1 %fenv=60 %fattack=20 %fsustain=40 %frelease=30 %humanize=40 %penv=52 %pdecay=10 %sub=30 %cutoff=70 o4 l8 'c e g' & 'c f a' c & d [c e g b >c e g b<]2 %pedal=1 'c e g'4 'd f a'4 %pedal=0 r4 %poly=0 c e g r
B @12 %poly=1 %fm_env=60 %fm_decay=10 %fm_index=8 o5 l8 'c e g >c<' r 'a > c e' r
";

#[test]
fn same_poly_path_samples_on_every_machine() {
    let (song, diags) = pikopiko::synth::compile(POLY_PATHS);
    assert!(diags.is_empty(), "{diags:?}");
    let pcm = pikopiko::synth::render(&song.unwrap(), 48_000, 0);
    assert_eq!(hash(&pcm), POLY_PATHS_EXPECTED, "len {}", pcm.len());
}

const POLY_PATHS_EXPECTED: u64 = 12120294123261068457;

/// 全部のドラム（`@5`〜`@11`・`@21`〜`@25`）を、強さとばらつき（`humanize`）を変えて鳴らす曲。
/// 上の `SONG` にはクラップ（`@6`）とタム（`@9`）がない。最後の 2 トラックはチョーク（`choke`）：
/// 長いオープンハットを、別のトラックのクローズハットが止める。
const DRUMS: &str = "#synth va
A t140 @5 %humanize=50 o1 l8 [v15 a v9 a]2
B @6 %humanize=50 o4 l8 [r c v10 c v15]2
C @7 %humanize=50 %decay=5 o5 l16 [c v8 c v15]4
D @8 %humanize=50 o4 l4 [r c]2
E @9 %humanize=50 o3 l8 c e g >c<
F @10 %decay=80 o4 c2
G @11 %decay=120 %humanize=50 o1 a4 v8 e4
H @21 %humanize=50 o4 l8 [c v9 c v15]2
I @22 %decay=30 o4 l8 c c r c
J @23 %decay=6 %humanize=50 o5 l16 [c v8 c v15]4
K @24 %decay=20 %humanize=50 o5 l8 c r c c
L @25 %decay=60 o4 l4 c v8 c
M @7 %decay=60 %choke=1 o5 l4 c r
N @7 %decay=4 %choke=1 o5 l8 r r c r
";

#[test]
fn same_drum_samples_on_every_machine() {
    let (song, diags) = pikopiko::synth::compile(DRUMS);
    assert!(diags.is_empty(), "{diags:?}");
    let pcm = pikopiko::synth::render(&song.unwrap(), 48_000, 0);
    assert_eq!(hash(&pcm), DRUMS_EXPECTED, "len {}", pcm.len());
}

const DRUMS_EXPECTED: u64 = 11503361549634882189;

/// ドラムを録音に差し替えた経路（キックを録音、ほかは合成のまま）。
#[test]
fn same_drum_sample_samples_on_every_machine() {
    use pikopiko::synth::va::{engine::tone, DrumSample, VaSynth};
    // 録音も機種によらず同じにする（`m::sin` を使う。上のサンプラーの曲と同じ理由）
    let rec: Vec<f32> = (0..4_800)
        .map(|i| pikopiko_runtime::kit::m::sin(i as f32 * 0.02) * (1.0 - i as f32 / 4_800.0))
        .collect();
    let src = "#synth va
A t140 @5 o1 l8 [a a r a]2
B @8 o4 l4 [r c]2
";
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    let song = song.unwrap();
    let synth = VaSynth::new(song.primary_synth(), 48_000, song.tracks.len())
        .with_drum_sample(tone::KICK, DrumSample::from_mono(&rec, 48_000).unwrap())
        .unwrap();
    let pcm = pikopiko::render_to_vec_with(&song, 48_000, Box::new(synth));
    assert_eq!(hash(&pcm), DRUM_SAMPLE_EXPECTED, "len {}", pcm.len());
}

const DRUM_SAMPLE_EXPECTED: u64 = 18417571203993995713;

/// 物理モデルの弦（`@17`）：単音・和音・ポリフォニック、硬さ・弾く位置・減衰、弾き方（指・ハンマー）・
/// 非調和性・2 つの振動面・音域による減衰・胴の種類を変えて弾く。ミュート・ハーモニクス・フィードバック・
/// スライドも。
const STRING_SONG: &str = "#synth va
A t140 @17 %str_hard=80 %str_pos=10 o3 l16 [c e g >c< g e]4
B @17 %str_damp=20 %str_decay=180 o3 l4 ['c e g' 'f a >c<']2
C @17 %poly=1 %str_hard=20 %str_pos=60 o2 l8 ['c g' 'e b' r 'd a']2
D @17 %str_exc=1 %str_inh=60 %str_beat=40 %str_key=30 %body=60 %body_type=1 o3 l8 v8 c g >c< g v15 e2
E @17 %str_exc=2 %str_vel=80 %body=50 %body_type=2 %poly=1 o2 l4 v6 'c g' v15 'e b'
F @17 %mute=80 %mute_vel=40 o2 l16 [e e v8 e v15 e]2 %mute=0 %nharm=1 o3 e4 %nharm=2 a4
G @17 %fbk=100 %fbk_time=200 o3 g1 {g b}2
";

#[test]
fn same_string_samples_on_every_machine() {
    let (song, diags) = pikopiko::synth::compile(STRING_SONG);
    assert!(diags.is_empty(), "{diags:?}");
    let pcm = pikopiko::synth::render(&song.unwrap(), 48_000, 0);
    assert_eq!(hash(&pcm), STRING_EXPECTED, "len {}", pcm.len());
}

const STRING_EXPECTED: u64 = 11815644437093765029;

/// ノイズで鳴らす管（`@18`）：共鳴の束（奇数の倍音・鋭さ）と、管とジェット（吹く強さ・ジェットの長さ）。
const TUBE_SONG: &str = "#synth va
A t120 @18 %tube_mode=0 %tube_q=80 %tube_air=60 o4 l8 c d e g a4
B @18 %tube_mode=0 %tube_odd=1 %tube_q=95 o3 l2 'c g'
C @18 %tube_blow=70 %tube_breath=70 %tube_dark=30 o5 l8 c e g e c4
D @18 %tube_jet=60 %poly=1 o4 l4 'c e' 'd f'
";

#[test]
fn same_tube_samples_on_every_machine() {
    let (song, diags) = pikopiko::synth::compile(TUBE_SONG);
    assert!(diags.is_empty(), "{diags:?}");
    let pcm = pikopiko::synth::render(&song.unwrap(), 48_000, 0);
    assert_eq!(hash(&pcm), TUBE_EXPECTED, "len {}", pcm.len());
}

const TUBE_EXPECTED: u64 = 15255828317482123821;

/// リードで鳴らす管と自由リード（`@26`）：円錐・円筒の管とリード、自由リード（和音・ポリフォニック）、揺らぎ。
const REED_SONG: &str = "#synth va
A t120 @26 %reed_stiff=75 %reed_press=80 %reed_wobble=40 o5 l8 a b >c+ d e4
B @26 %reed_bore=1 %reed_dark=70 o3 l1 a
C @26 %reed_mode=1 %reed_breath=40 o4 l2 'd f+ a' 'c+ e a'
D @26 %reed_mode=1 %poly=1 %reed_stiff=20 o4 l4 'c e' 'd f'
";

#[test]
fn same_reed_samples_on_every_machine() {
    let (song, diags) = pikopiko::synth::compile(REED_SONG);
    assert!(diags.is_empty(), "{diags:?}");
    let pcm = pikopiko::synth::render(&song.unwrap(), 48_000, 0);
    assert_eq!(hash(&pcm), REED_EXPECTED, "len {}", pcm.len());
}

const REED_EXPECTED: u64 = 13123474996740496709;
