//! トラックのミキサーが読むパラメータの番号と、読む番号の宣言（`ReadsParams`）。
//!
//! 何のためにあるか：エフェクト（`fx`）は、パラメータの値の並び（`%名前=値` の生の値）を番号で読む。番号は `va` の番号を
//! そのまま正本にする（移す前と同じ番号なので、音・MML・保存した値は変わらない）。ほかの音源は、自分の値をこの番号の
//! 並びに入れてミキサーへ渡す。名前・範囲・説明の正本は今は `va` の一覧（`synth::va::engine::catalog::params` の `va_params!`）で、
//! ここの定数と情報（`INFO`）が同じ番号・名前・範囲・既定であることを `va` のテスト（`mixer_params_match_va`）が確かめる。
//!
//! 読む番号の宣言（[`ReadsParams`]）は、開発のビルドで「宣言していない番号を読んでいない」ことを確かめるための仕組み。

/// 番号の広さ（パラメータの値の並びの長さの上限）。音源の番号の数はこれを超えない（`va` は `const` で確かめる）。
pub(crate) const ID_SPACE: usize = 512;

/// 番号のビットの表の長さ（64 ビットの語の数）。
#[cfg_attr(not(debug_assertions), allow(dead_code))]
pub(crate) const MASK_WORDS: usize = ID_SPACE / 64;

/// 番号の並びから、ビットの表を作る（`const` で求め、確かめるときは 1 回のビットの読みで済ませる）。
#[cfg_attr(not(debug_assertions), allow(dead_code))]
pub(crate) const fn mask_of(uses: &[usize]) -> [u64; MASK_WORDS] {
    let mut m = [0u64; MASK_WORDS];
    let mut k = 0;
    while k < uses.len() {
        let i = uses[k];
        m[i / 64] |= 1 << (i % 64);
        k += 1;
    }
    m
}

/// 部品が読むパラメータの番号の宣言。
#[cfg_attr(not(debug_assertions), allow(dead_code))]
pub(crate) trait ReadsParams {
    /// 読むパラメータの番号（重ねない）。
    const USES: &'static [usize];
    /// `USES` のビットの表。
    const MASK: [u64; MASK_WORDS] = mask_of(Self::USES);
}

/// 番号を `usize` にする（`USES` を `const` で書くため）。
#[cfg_attr(not(debug_assertions), allow(dead_code))]
pub(crate) const fn id8(i: u8) -> usize {
    i as usize
}

/// 番号を `usize` にする（2 ページ目、`USES` を `const` で書くため）。
#[cfg_attr(not(debug_assertions), allow(dead_code))]
pub(crate) const fn id16(i: u16) -> usize {
    i as usize
}

// ミキサーが読むパラメータの番号（`va` の番号と同じ。名前・範囲・既定は `INFO`）。
pub(crate) const PAN: u8 = 10;
pub(crate) const SEND_PRE: u16 = 471;
pub(crate) const DUCK: u8 = 12;
pub(crate) const DUCK_RELEASE: u8 = 33;
pub(crate) const DUCK_ATTACK: u8 = 46;
pub(crate) const RREV: u8 = 165;
pub(crate) const RREV_LEN: u8 = 166;
pub(crate) const RESO: u16 = 257;
pub(crate) const REV: u8 = 13;
pub(crate) const DLY: u8 = 14;
pub(crate) const CHO: u8 = 32;
pub(crate) const DLY_STEPS: u8 = 34;
pub(crate) const DLY_FB: u8 = 35;
pub(crate) const REV_SIZE: u8 = 36;
pub(crate) const MASTER: u8 = 37;
pub(crate) const BASS_BOOST: u8 = 38;
pub(crate) const SAT: u8 = 39;
pub(crate) const CHO_RATE: u8 = 40;
pub(crate) const CHO_DEPTH: u8 = 41;
pub(crate) const REV_PRE: u8 = 42;
pub(crate) const REV_DAMP: u8 = 43;
pub(crate) const DLY_TONE: u8 = 44;
pub(crate) const DLY_LOWCUT: u8 = 45;
pub(crate) const SHIMMER: u8 = 47;
pub(crate) const PHASER: u8 = 48;
pub(crate) const PH_RATE: u8 = 49;
pub(crate) const PH_FB: u8 = 50;
pub(crate) const FLANGER: u8 = 51;
pub(crate) const FL_RATE: u8 = 52;
pub(crate) const FL_FB: u8 = 53;
pub(crate) const CRUSH_BITS: u8 = 54;
pub(crate) const CRUSH_RATE: u8 = 55;
pub(crate) const COMP: u8 = 56;
pub(crate) const COMP_ATTACK: u8 = 57;
pub(crate) const COMP_RELEASE: u8 = 58;
pub(crate) const EQ_FREQ: u8 = 59;
pub(crate) const EQ_GAIN: u8 = 60;
pub(crate) const EQ_Q: u8 = 61;
pub(crate) const EQ_TYPE: u8 = 87;
pub(crate) const EQ_PRE: u8 = 88;
pub(crate) const EQ2_TYPE: u8 = 89;
pub(crate) const EQ2_FREQ: u8 = 90;
pub(crate) const EQ2_GAIN: u8 = 91;
pub(crate) const EQ2_Q: u8 = 92;
pub(crate) const EQ2_PRE: u8 = 93;
pub(crate) const EQ3_TYPE: u8 = 94;
pub(crate) const EQ3_FREQ: u8 = 95;
pub(crate) const EQ3_GAIN: u8 = 96;
pub(crate) const EQ3_Q: u8 = 97;
pub(crate) const EQ3_PRE: u8 = 98;
pub(crate) const EQ4_TYPE: u8 = 99;
pub(crate) const EQ4_FREQ: u8 = 100;
pub(crate) const EQ4_GAIN: u8 = 101;
pub(crate) const EQ4_Q: u8 = 102;
pub(crate) const EQ4_PRE: u8 = 103;
pub(crate) const TDRIVE: u8 = 104;
pub(crate) const TDRIVE_TYPE: u8 = 105;
pub(crate) const TDRIVE_OS: u8 = 107;
pub(crate) const ORD_TDRIVE: u8 = 108;
pub(crate) const ORD_CRUSH: u8 = 109;
pub(crate) const ORD_EQ: u8 = 110;
pub(crate) const ORD_COMP: u8 = 111;
pub(crate) const ORD_PHASER: u8 = 112;
pub(crate) const ORD_FLANGER: u8 = 113;
pub(crate) const GRAIN: u8 = 115;
pub(crate) const GR_SIZE: u8 = 116;
pub(crate) const GR_DENSITY: u8 = 117;
pub(crate) const GR_SYNC: u8 = 118;
pub(crate) const GR_POS: u8 = 119;
pub(crate) const GR_SPREAD: u8 = 120;
pub(crate) const GR_PITCH: u8 = 121;
pub(crate) const GR_JITTER: u8 = 122;
pub(crate) const GR_REV: u8 = 123;
pub(crate) const GR_WIDTH: u8 = 124;
pub(crate) const GR_FREEZE: u8 = 125;
pub(crate) const GR_TRACK: u8 = 126;
pub(crate) const ORD_GRAIN: u8 = 127;
pub(crate) const GR_COUNT: u8 = 128;
pub(crate) const GR_CHORD: u8 = 129;
pub(crate) const GR_CRANGE: u8 = 130;
pub(crate) const GR_STRUM: u8 = 131;
pub(crate) const GR_ATK: u8 = 132;
pub(crate) const GR_DCY: u8 = 133;
pub(crate) const GR_CURVE: u8 = 134;
pub(crate) const GR_TJIT: u8 = 135;
pub(crate) const GR_LJIT: u8 = 136;
pub(crate) const GR_ALIGN: u8 = 137;
pub(crate) const HARM: u8 = 138;
pub(crate) const HARM_MODE: u8 = 139;
pub(crate) const HARM_INT: u8 = 140;
pub(crate) const HARM_INT2: u8 = 141;
pub(crate) const HARM_KEY: u8 = 142;
pub(crate) const HARM_SCALE: u8 = 143;
pub(crate) const HARM_DET: u8 = 144;
pub(crate) const HARM_WIDTH: u8 = 145;
pub(crate) const ORD_HARM: u8 = 146;
pub(crate) const MBC: u8 = 147;
pub(crate) const MBC_LOW: u8 = 148;
pub(crate) const MBC_HIGH: u8 = 149;
pub(crate) const MBC_SPEED: u8 = 150;
pub(crate) const ORD_MBC: u8 = 151;
pub(crate) const MST_MBC: u8 = 152;
pub(crate) const MST_MBC_LOW: u8 = 153;
pub(crate) const MST_MBC_HIGH: u8 = 154;
pub(crate) const BUS: u8 = 161;
pub(crate) const TAPE: u8 = 200;
pub(crate) const TAPE_WOW: u8 = 201;
pub(crate) const TAPE_FLUTTER: u8 = 202;
pub(crate) const TAPE_SAT: u8 = 203;
pub(crate) const TAPE_TONE: u8 = 204;
pub(crate) const ORD_TAPE: u8 = 205;
pub(crate) const TSTOP: u8 = 206;
pub(crate) const ORD_TSTOP: u8 = 207;
pub(crate) const MST_CRK: u8 = 208;
pub(crate) const MST_CRK_LVL: u8 = 209;
pub(crate) const MST_CRK_BIG: u8 = 210;
pub(crate) const ROT: u8 = 211;
pub(crate) const ROT_SPEED: u8 = 212;
pub(crate) const ROT_HORN: u8 = 213;
pub(crate) const ORD_ROT: u8 = 214;
pub(crate) const TS_ATK: u8 = 215;
pub(crate) const TS_SUS: u8 = 216;
pub(crate) const ORD_TS: u8 = 217;
pub(crate) const FOLD: u8 = 218;
pub(crate) const FOLD_SYM: u8 = 219;
pub(crate) const ORD_FOLD: u8 = 220;
pub(crate) const COMB: u8 = 221;
pub(crate) const COMB_FB: u8 = 222;
pub(crate) const COMB_NEG: u8 = 223;
pub(crate) const COMB_TRACK: u8 = 224;
pub(crate) const COMB_HZ: u8 = 225;
pub(crate) const ORD_COMB: u8 = 226;
pub(crate) const GR_SRC: u8 = 233;
pub(crate) const GR_VOICES: u8 = 234;
pub(crate) const REV_LOW: u8 = 254;
pub(crate) const RESO_DECAY: u16 = 258;
pub(crate) const DLY_MODE: u16 = 291;
pub(crate) const DLY_STEPS_R: u16 = 292;
pub(crate) const DLY_FEEL: u16 = 293;
pub(crate) const DLY_WOW: u16 = 294;
pub(crate) const DLY_SAT: u16 = 295;
pub(crate) const REV_TYPE: u16 = 296;
pub(crate) const REV_LEN: u16 = 297;
pub(crate) const GATE_TH: u16 = 331;
pub(crate) const GATE_REL: u16 = 332;
pub(crate) const ORD_GATE: u16 = 333;
pub(crate) const DEESS: u16 = 334;
pub(crate) const DEESS_FREQ: u16 = 335;
pub(crate) const DEESS_TH: u16 = 336;
pub(crate) const ORD_DEESS: u16 = 337;
pub(crate) const EXC: u16 = 338;
pub(crate) const EXC_FREQ: u16 = 339;
pub(crate) const ORD_EXC: u16 = 340;
pub(crate) const IMG: u16 = 341;
pub(crate) const IMG_MONO: u16 = 342;
pub(crate) const ORD_IMG: u16 = 343;
pub(crate) const FSHIFT: u16 = 344;
pub(crate) const FSHIFT_MIX: u16 = 345;
pub(crate) const ORD_FSHIFT: u16 = 346;
pub(crate) const STUT: u16 = 347;
pub(crate) const STUT_GATE: u16 = 348;
pub(crate) const ORD_STUT: u16 = 349;
pub(crate) const GATE_HOLD: u16 = 351;
pub(crate) const FSHIFT_FB: u16 = 353;
pub(crate) const STUT_DOT: u16 = 354;
pub(crate) const GR_FB: u16 = 454;
pub(crate) const GR_QUANT: u16 = 455;
pub(crate) const SAT_OS: u16 = 456;
pub(crate) const FOLD_OS: u16 = 457;
pub(crate) const COMP_RATIO: u16 = 458;
pub(crate) const COMP_KNEE: u16 = 459;
pub(crate) const COMP_MAKEUP: u16 = 460;
pub(crate) const TAPE_OS: u16 = 466;
pub(crate) const COMP_MIX: u16 = 468;
pub(crate) const TRIM: u16 = 469;
pub(crate) const FADER: u16 = 470;

/// ミキサーのパラメータの情報（番号・名前・範囲・既定・音源全体の値か）。`va` の一覧と同じであることをテストが確かめる
/// （`mixer_params_match_va`）。ほかの音源は、この情報から自分の一覧の後ろにミキサーのパラメータを足す。
#[derive(Clone, Copy, Debug)]
pub(crate) struct Info {
    /// 番号（値の並びの添字）。
    pub(crate) id: usize,
    /// `%名前=値` の名前。
    pub(crate) name: &'static str,
    /// 最小（`%名前=値` で書く整数）。
    pub(crate) min: u32,
    /// 最大。
    pub(crate) max: u32,
    /// 既定。
    pub(crate) default: u32,
    /// 音源全体の値（どのトラックから書いても同じものが変わる）か。偽ならトラックごと。
    pub(crate) synth: bool,
}

const fn info(
    id: usize,
    name: &'static str,
    min: u32,
    max: u32,
    default: u32,
    synth: bool,
) -> Info {
    Info {
        id,
        name,
        min,
        max,
        default,
        synth,
    }
}

/// ミキサーのパラメータの情報（番号の順）。
pub(crate) const INFO: &[Info] = &[
    info(10, "pan", 0, 16, 8, false),
    info(12, "duck", 0, 100, 0, false),
    info(13, "rev", 0, 100, 0, false),
    info(14, "dly", 0, 100, 0, false),
    info(32, "cho", 0, 100, 0, false),
    info(33, "duck_release", 1, 100, 18, true),
    info(34, "dly_steps", 1, 16, 3, true),
    info(35, "dly_fb", 0, 90, 40, true),
    info(36, "rev_size", 0, 100, 70, true),
    info(37, "master", 0, 200, 100, true),
    info(38, "bass_boost", 0, 24, 0, true),
    info(39, "sat", 0, 100, 0, true),
    info(40, "cho_rate", 1, 100, 8, true),
    info(41, "cho_depth", 0, 100, 50, true),
    info(42, "rev_pre", 0, 200, 0, true),
    info(43, "rev_damp", 0, 100, 30, true),
    info(44, "dly_tone", 1, 100, 40, true),
    info(45, "dly_lowcut", 0, 127, 0, true),
    info(46, "duck_attack", 0, 50, 5, true),
    info(47, "shimmer", 0, 100, 0, true),
    info(48, "phaser", 0, 100, 0, false),
    info(49, "ph_rate", 1, 200, 5, false),
    info(50, "ph_fb", 0, 90, 40, false),
    info(51, "flanger", 0, 100, 0, false),
    info(52, "fl_rate", 1, 200, 3, false),
    info(53, "fl_fb", 0, 90, 50, false),
    info(54, "crush_bits", 0, 16, 0, false),
    info(55, "crush_rate", 0, 480, 0, false),
    info(56, "comp", 0, 100, 0, false),
    info(57, "comp_attack", 0, 100, 10, false),
    info(58, "comp_release", 1, 100, 15, false),
    info(59, "eq_freq", 0, 127, 64, false),
    info(60, "eq_gain", 0, 48, 24, false),
    info(61, "eq_q", 1, 100, 10, false),
    info(87, "eq_type", 0, 6, 0, false),
    info(88, "eq_pre", 0, 1, 0, false),
    info(89, "eq2_type", 0, 6, 0, false),
    info(90, "eq2_freq", 0, 127, 64, false),
    info(91, "eq2_gain", 0, 48, 24, false),
    info(92, "eq2_q", 1, 100, 10, false),
    info(93, "eq2_pre", 0, 1, 0, false),
    info(94, "eq3_type", 0, 6, 0, false),
    info(95, "eq3_freq", 0, 127, 64, false),
    info(96, "eq3_gain", 0, 48, 24, false),
    info(97, "eq3_q", 1, 100, 10, false),
    info(98, "eq3_pre", 0, 1, 0, false),
    info(99, "eq4_type", 0, 6, 0, false),
    info(100, "eq4_freq", 0, 127, 64, false),
    info(101, "eq4_gain", 0, 48, 24, false),
    info(102, "eq4_q", 1, 100, 10, false),
    info(103, "eq4_pre", 0, 1, 0, false),
    info(104, "tdrive", 0, 100, 0, false),
    info(105, "tdrive_type", 0, 3, 0, false),
    info(107, "tdrive_os", 0, 1, 0, false),
    info(108, "ord_tdrive", 0, 9, 1, false),
    info(109, "ord_crush", 0, 9, 2, false),
    info(110, "ord_eq", 0, 9, 3, false),
    info(111, "ord_comp", 0, 9, 4, false),
    info(112, "ord_phaser", 0, 9, 5, false),
    info(113, "ord_flanger", 0, 9, 6, false),
    info(115, "grain", 0, 100, 0, false),
    info(116, "gr_size", 5, 500, 30, false),
    info(117, "gr_density", 1, 5000, 50, false),
    info(118, "gr_sync", 0, 32, 0, false),
    info(119, "gr_pos", 0, 100, 10, false),
    info(120, "gr_spread", 0, 100, 20, false),
    info(121, "gr_pitch", 0, 48, 24, false),
    info(122, "gr_jitter", 0, 1200, 0, false),
    info(123, "gr_rev", 0, 100, 0, false),
    info(124, "gr_width", 0, 100, 50, false),
    info(125, "gr_freeze", 0, 1, 0, false),
    info(126, "gr_track", 0, 1, 0, false),
    info(127, "ord_grain", 0, 9, 0, false),
    info(128, "gr_count", 0, 64, 0, false),
    info(129, "gr_chord", 0, 11, 0, false),
    info(130, "gr_crange", 1, 16, 4, false),
    info(131, "gr_strum", 0, 3, 0, false),
    info(132, "gr_atk", 0, 100, 50, false),
    info(133, "gr_dcy", 0, 100, 50, false),
    info(134, "gr_curve", 0, 100, 50, false),
    info(135, "gr_tjit", 0, 100, 0, false),
    info(136, "gr_ljit", 0, 100, 0, false),
    info(137, "gr_align", 0, 1, 0, false),
    info(138, "harm", 0, 100, 0, false),
    info(139, "harm_mode", 0, 1, 1, false),
    info(140, "harm_int", 0, 48, 31, false),
    info(141, "harm_int2", 0, 48, 24, false),
    info(142, "harm_key", 0, 11, 0, false),
    info(143, "harm_scale", 0, 6, 0, false),
    info(144, "harm_det", 0, 50, 0, false),
    info(145, "harm_width", 0, 100, 50, false),
    info(146, "ord_harm", 0, 9, 7, false),
    info(147, "mbc", 0, 100, 0, false),
    info(148, "mbc_low", 40, 400, 120, false),
    info(149, "mbc_high", 1000, 8000, 2500, false),
    info(150, "mbc_speed", 1, 100, 50, false),
    info(151, "ord_mbc", 0, 9, 4, false),
    info(152, "mst_mbc", 0, 100, 0, true),
    info(153, "mst_mbc_low", 40, 400, 120, true),
    info(154, "mst_mbc_high", 1000, 8000, 2500, true),
    info(161, "bus", 0, 32, 0, false),
    info(165, "rrev", 0, 100, 0, false),
    info(166, "rrev_len", 20, 500, 300, false),
    info(200, "tape", 0, 100, 0, false),
    info(201, "tape_wow", 0, 200, 100, false),
    info(202, "tape_flutter", 0, 200, 100, false),
    info(203, "tape_sat", 0, 200, 100, false),
    info(204, "tape_tone", 0, 200, 100, false),
    info(205, "ord_tape", 0, 9, 9, false),
    info(206, "tstop", 0, 100, 0, false),
    info(207, "ord_tstop", 0, 9, 8, false),
    info(208, "mst_crk", 0, 100, 0, true),
    info(209, "mst_crk_lvl", 0, 100, 50, true),
    info(210, "mst_crk_big", 0, 100, 10, true),
    info(211, "rot", 0, 100, 0, false),
    info(212, "rot_speed", 0, 100, 0, false),
    info(213, "rot_horn", 0, 100, 50, false),
    info(214, "ord_rot", 0, 9, 8, false),
    info(215, "ts_atk", 0, 200, 100, false),
    info(216, "ts_sus", 0, 200, 100, false),
    info(217, "ord_ts", 0, 9, 4, false),
    info(218, "fold", 0, 100, 0, false),
    info(219, "fold_sym", 0, 100, 0, false),
    info(220, "ord_fold", 0, 9, 1, false),
    info(221, "comb", 0, 100, 0, false),
    info(222, "comb_fb", 0, 99, 60, false),
    info(223, "comb_neg", 0, 1, 0, false),
    info(224, "comb_track", 0, 1, 1, false),
    info(225, "comb_hz", 20, 2000, 220, false),
    info(226, "ord_comb", 0, 9, 6, false),
    info(233, "gr_src", 0, 8, 0, false),
    info(234, "gr_voices", 0, 1, 0, false),
    info(254, "rev_low", 0, 100, 0, true),
    info(257, "reso", 0, 100, 0, false),
    info(258, "reso_decay", 0, 100, 50, true),
    info(291, "dly_mode", 0, 2, 0, true),
    info(292, "dly_steps_r", 0, 16, 0, true),
    info(293, "dly_feel", 0, 2, 0, true),
    info(294, "dly_wow", 0, 100, 0, true),
    info(295, "dly_sat", 0, 100, 0, true),
    info(296, "rev_type", 0, 6, 0, true),
    info(297, "rev_len", 1, 100, 30, true),
    info(331, "gate_th", 0, 100, 0, false),
    info(332, "gate_rel", 1, 100, 20, false),
    info(333, "ord_gate", 0, 9, 0, false),
    info(334, "deess", 0, 100, 0, false),
    info(335, "deess_freq", 0, 127, 100, false),
    info(336, "deess_th", 1, 100, 30, false),
    info(337, "ord_deess", 0, 9, 5, false),
    info(338, "exc", 0, 100, 0, false),
    info(339, "exc_freq", 0, 127, 90, false),
    info(340, "ord_exc", 0, 9, 6, false),
    info(341, "img", 0, 200, 100, false),
    info(342, "img_mono", 0, 127, 0, false),
    info(343, "ord_img", 0, 9, 9, false),
    info(344, "fshift", 0, 200, 100, false),
    info(345, "fshift_mix", 0, 100, 50, false),
    info(346, "ord_fshift", 0, 9, 7, false),
    info(347, "stut", 0, 96, 0, false),
    info(348, "stut_gate", 1, 100, 100, false),
    info(349, "ord_stut", 0, 9, 9, false),
    info(351, "gate_hold", 0, 100, 0, false),
    info(353, "fshift_fb", 0, 95, 0, false),
    info(354, "stut_dot", 0, 2, 0, false),
    info(454, "gr_fb", 0, 95, 0, false),
    info(455, "gr_quant", 0, 4, 0, false),
    info(456, "sat_os", 0, 1, 0, true),
    info(457, "fold_os", 0, 1, 0, false),
    info(458, "comp_ratio", 0, 200, 0, false),
    info(459, "comp_knee", 0, 24, 0, false),
    info(460, "comp_makeup", 0, 100, 50, false),
    info(466, "tape_os", 0, 1, 0, false),
    info(468, "comp_mix", 0, 100, 100, false),
    info(469, "trim", 0, 200, 100, false),
    info(470, "fader", 0, 200, 100, false),
    info(471, "send_pre", 0, 1, 0, false),
];

/// 番号 `i` の名前（ミキサーの番号でなければ `"?"`）。開発のビルドで、宣言していない番号を読んだときの文に使う。
#[cfg_attr(not(debug_assertions), allow(dead_code))]
pub(crate) fn name_of(i: usize) -> &'static str {
    INFO.iter().find(|p| p.id == i).map_or("?", |p| p.name)
}

/// 既定の値の並び。`synth` が真なら音源全体の値の既定、偽ならトラックごとの値の既定を入れる
/// （もう一方とミキサーの番号でない所は 0）。
pub(crate) fn defaults(synth: bool) -> [u32; ID_SPACE] {
    let mut v = [0u32; ID_SPACE];
    for p in INFO {
        if p.synth == synth {
            v[p.id] = p.default;
        }
    }
    v
}
