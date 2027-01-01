//! `va` のパラメータの一覧（番号・名前・範囲・既定値・単位）と、部品がパラメータを読む口。
//!
//! 何のためにあるか：パラメータは、番号（`param::…`。`Channel::params` の添字とイベント列の中身が共有する
//! 約束）と、説明（`PARAMS`：MML に書く名前 `%名前`・範囲・既定値・トラック単位か）の 2 つで決まる。
//! 以前はこの 2 つを `ids.rs` と `spec.rs` に別々に並べていたので、パラメータを 1 つ足すたびに 2 か所を
//! 同じ順に直す必要があり、並びがずれても気づきにくかった。ここでは 1 つの一覧 `va_params!` に
//! 1 行ずつ書き、番号の定数と `PARAMS` の両方をそこから作る。
//!
//! 守っている約束：
//! - **番号は変えない・新しいものは末尾に足す**（曲のイベント列と `Synth::set_param` の番号が変わる）。
//!   一覧の 1 行ごとに番号を書き、並びの位置と一致することをコンパイルのときに確かめる（ずれたらビルドが止まる）。
//! - 256 番からは 2 ページ目（`Synth::set_param_hi`）で、番号の型は `u16`。それより前は `u8`。
//! - 名前を付けない行（`= 171 => …`）は、ブロックの先頭からのずれで読むパラメータ（多オペレーターの FM の
//!   オペレーターごとの値、ステップ変調の段など）。
//!
//! 部品がパラメータを読む口は [`ParamView`] と [`PartParams`]：部品は 442 個の配列全体ではなく、自分が
//! 読むパラメータだけを持つ型を受け取り、読む番号を `USES` で宣言する。
//!
//! 関係するもの：音色の番号と分類 `ids.rs`、音源の説明 `spec.rs`（`VA`）、パラメータを読む `Channel::param`・`raw`。

use super::*;

/// パラメータの一覧から、番号の定数（`pub mod param`）と説明の表（`PARAMS`）を作る。
///
/// なぜマクロか：番号と説明を別々に並べると、足すたびに 2 か所を同じ順に直すことになり、写し間違いで
/// 番号と名前がずれても気づけない。1 行に両方を書き、番号が並びの位置と同じことを `const` の検査で確かめる。
/// 展開した結果は、手で書いた定数と配列と同じ。
///
/// 書き方：`名前: 型 = 番号 => ("MML の名前", 最小, 最大, 既定, 範囲),`。名前を付けない行は
/// `= 番号 => (…),`。行の前の `///` は番号の定数の説明になる。`mod param { … }` の中には、
/// パラメータ以外の定数（ブロックの中のずれなど）を書く。
macro_rules! va_params {
    (
        $(#[$mod_meta:meta])*
        mod param { $($extra:item)* }
        $(
            $( $(#[$meta:meta])* $name:ident : $ty:ty )? = $n:literal
                => ($s:literal, $min:expr, $max:expr, $def:expr, $scope:ident)
        ),* $(,)?
    ) => {
        $(#[$mod_meta])*
        pub mod param {
            $($extra)*
            $( $( $(#[$meta])* pub const $name: $ty = $n; )? )*
            /// パラメータの総数。
            pub const COUNT: usize = [$( $n as usize ),*].len();
        }

        /// パラメータの説明（MML の名前・範囲・既定値・トラック単位か）。添字は [`param`] の番号。
        pub(in crate::synth::va::engine) const PARAMS: [ParamInfo; param::COUNT] = [
            $( ParamInfo { name: $s, min: $min, max: $max, default: $def, scope: Scope::$scope } ),*
        ];

        // 番号が一覧の並びの位置と同じこと（ずれていたらビルドを止める）
        const _: () = {
            let ns = [$( $n as usize ),*];
            let mut i = 0;
            while i < ns.len() {
                assert!(ns[i] == i, "va のパラメータの番号が一覧の並びと違う");
                i += 1;
            }
        };
    };
}

va_params! {
    /// パラメータの番号（`VA.params` の添字と同じ順）。
    mod param {
        pub const FMX_OP_PARAMS: u8 = 5;
        pub const FMX_RATIO: u8 = 0;
        pub const FMX_LEVEL: u8 = 1;
        pub const FMX_ENV: u8 = 2;
        pub const FMX_DECAY: u8 = 3;
        pub const FMX_DET: u8 = 4;
        /// 0〜32 はトラック単位のパラメータ（最初からある分）。
        pub const TRACK_COUNT: usize = 33;
    }
    CUTOFF: u8 = 0 => ("cutoff", 0, 127, 127, Track),
    RES: u8 = 1 => ("res", 0, 100, 10, Track),
    FENV: u8 = 2 => ("fenv", 0, 127, 0, Track),
    FDECAY: u8 = 3 => ("fdecay", 1, 255, 20, Track),
    ATTACK: u8 = 4 => ("attack", 0, 255, 0, Track),
    DECAY: u8 = 5 => ("decay", 1, 255, 30, Track),
    SUSTAIN: u8 = 6 => ("sustain", 0, 100, 100, Track),
    RELEASE: u8 = 7 => ("release", 1, 255, 10, Track),
    DETUNE: u8 = 8 => ("detune", 0, 100, 30, Track),
    WIDTH: u8 = 9 => ("width", 0, 100, 70, Track),
    PAN: u8 = 10 => ("pan", 0, 16, 8, Track),
    GAIN: u8 = 11 => ("gain", 0, 400, 100, Track),
    DUCK: u8 = 12 => ("duck", 0, 100, 0, Track),
    REV: u8 = 13 => ("rev", 0, 100, 0, Track),
    DLY: u8 = 14 => ("dly", 0, 100, 0, Track),
    DRIVE: u8 = 15 => ("drive", 0, 100, 0, Track),
    SUB: u8 = 16 => ("sub", 0, 100, 0, Track),
    FTYPE: u8 = 17 => ("ftype", 0, 3, 0, Track),
    FSLOPE: u8 = 18 => ("fslope", 0, 1, 0, Track),
    HPF: u8 = 19 => ("hpf", 0, 127, 0, Track),
    PW: u8 = 20 => ("pw", 5, 95, 50, Track),
    LFO_WAVE: u8 = 21 => ("lfo_wave", 0, 4, 0, Track),
    LFO_RATE: u8 = 22 => ("lfo_rate", 1, 200, 50, Track),
    LFO_SYNC: u8 = 23 => ("lfo_sync", 0, 64, 0, Track),
    LFO_DEPTH: u8 = 24 => ("lfo_depth", 0, 100, 0, Track),
    LFO_DEST: u8 = 25 => ("lfo_dest", 0, LFO_DEST_MAX, 0, Track),
    LFO_KEY: u8 = 26 => ("lfo_key", 0, 1, 0, Track),
    VOICES: u8 = 27 => ("voices", 1, 15, 7, Track),
    OSC2: u8 = 28 => ("osc2", 0, 3, 0, Track),
    OSC2_OCT: u8 = 29 => ("osc2_oct", 0, 4, 2, Track),
    OSC2_FINE: u8 = 30 => ("osc2_fine", 0, 100, 50, Track),
    OSC2_MIX: u8 = 31 => ("osc2_mix", 0, 100, 50, Track),
    CHO: u8 = 32 => ("cho", 0, 100, 0, Track),
    /// ここから下は音源全体のパラメータ。
    DUCK_RELEASE: u8 = 33 => ("duck_release", 1, 100, 18, Synth),
    DLY_STEPS: u8 = 34 => ("dly_steps", 1, 16, 3, Synth),
    DLY_FB: u8 = 35 => ("dly_fb", 0, 90, 40, Synth),
    REV_SIZE: u8 = 36 => ("rev_size", 0, 100, 70, Synth),
    MASTER: u8 = 37 => ("master", 0, 200, 100, Synth),
    BASS_BOOST: u8 = 38 => ("bass_boost", 0, 24, 0, Synth),
    SAT: u8 = 39 => ("sat", 0, 100, 0, Synth),
    CHO_RATE: u8 = 40 => ("cho_rate", 1, 100, 8, Synth),
    CHO_DEPTH: u8 = 41 => ("cho_depth", 0, 100, 50, Synth),
    REV_PRE: u8 = 42 => ("rev_pre", 0, 200, 0, Synth),
    REV_DAMP: u8 = 43 => ("rev_damp", 0, 100, 30, Synth),
    DLY_TONE: u8 = 44 => ("dly_tone", 1, 100, 40, Synth),
    DLY_LOWCUT: u8 = 45 => ("dly_lowcut", 0, 127, 0, Synth),
    DUCK_ATTACK: u8 = 46 => ("duck_attack", 0, 50, 5, Synth),
    /// ここから下は後から足したもの。トラック単位と音源全体が混ざる（番号を変えないため、
    /// どちらかは `PARAMS` の `scope` で決める）。
    SHIMMER: u8 = 47 => ("shimmer", 0, 100, 0, Synth),
    PHASER: u8 = 48 => ("phaser", 0, 100, 0, Track),
    PH_RATE: u8 = 49 => ("ph_rate", 1, 200, 5, Track),
    PH_FB: u8 = 50 => ("ph_fb", 0, 90, 40, Track),
    FLANGER: u8 = 51 => ("flanger", 0, 100, 0, Track),
    FL_RATE: u8 = 52 => ("fl_rate", 1, 200, 3, Track),
    FL_FB: u8 = 53 => ("fl_fb", 0, 90, 50, Track),
    CRUSH_BITS: u8 = 54 => ("crush_bits", 0, 16, 0, Track),
    CRUSH_RATE: u8 = 55 => ("crush_rate", 0, 480, 0, Track),
    COMP: u8 = 56 => ("comp", 0, 100, 0, Track),
    COMP_ATTACK: u8 = 57 => ("comp_attack", 0, 100, 10, Track),
    COMP_RELEASE: u8 = 58 => ("comp_release", 1, 100, 15, Track),
    EQ_FREQ: u8 = 59 => ("eq_freq", 0, 127, 64, Track),
    EQ_GAIN: u8 = 60 => ("eq_gain", 0, 48, 24, Track),
    EQ_Q: u8 = 61 => ("eq_q", 1, 100, 10, Track),
    /// 2 つ目の LFO（`lfo_*` と同じ意味）。
    LFO2_WAVE: u8 = 62 => ("lfo2_wave", 0, 4, 0, Track),
    LFO2_RATE: u8 = 63 => ("lfo2_rate", 1, 200, 50, Track),
    LFO2_SYNC: u8 = 64 => ("lfo2_sync", 0, 64, 0, Track),
    LFO2_DEPTH: u8 = 65 => ("lfo2_depth", 0, 100, 0, Track),
    LFO2_DEST: u8 = 66 => ("lfo2_dest", 0, LFO_DEST_MAX, 0, Track),
    LFO2_KEY: u8 = 67 => ("lfo2_key", 0, 1, 0, Track),
    /// 音程のエンベロープ（出だしの高さのずれと、戻る速さ）。
    PENV: u8 = 68 => ("penv", 0, 96, 48, Track),
    PDECAY: u8 = 69 => ("pdecay", 1, 255, 10, Track),
    /// FM（`@12`）：変調の周波数の比・深さ・出だしで足す深さとその減り方・変調の帰還。
    FM_RATIO: u8 = 70 => ("fm_ratio", 1, 1600, 100, Track),
    FM_INDEX: u8 = 71 => ("fm_index", 0, 100, 20, Track),
    FM_ENV: u8 = 72 => ("fm_env", 0, 100, 0, Track),
    FM_DECAY: u8 = 73 => ("fm_decay", 1, 255, 30, Track),
    FM_FB: u8 = 74 => ("fm_fb", 0, 100, 0, Track),
    /// フォルマント（母音）のフィルター：かかり具合・母音・高さのずらし。
    FORMANT: u8 = 75 => ("formant", 0, 100, 0, Track),
    VOWEL: u8 = 76 => ("vowel", 0, 400, 0, Track),
    FORMANT_SHIFT: u8 = 77 => ("formant_shift", 0, 24, 12, Track),
    /// 弦楽器の胴の共鳴：かかり具合と、共鳴の高さのずらし（楽器の大きさ）。
    BODY: u8 = 78 => ("body", 0, 100, 0, Track),
    BODY_SHIFT: u8 = 79 => ("body_shift", 0, 36, 24, Track),
    /// 弓のノイズ：鳴っている間のこすれる音と、弾き始めのざらつき。
    BOW: u8 = 80 => ("bow", 0, 100, 0, Track),
    SCRATCH: u8 = 81 => ("scratch", 0, 100, 0, Track),
    /// LFO を新しい音の頭から少しずつ深くする時間（1 つ目・2 つ目）。
    LFO_FADE: u8 = 82 => ("lfo_fade", 0, 255, 0, Track),
    LFO2_FADE: u8 = 83 => ("lfo2_fade", 0, 255, 0, Track),
    /// ポリフォニック（和音の音ごとに音量のエンベロープ・フィルターを持つ）と、音ごとのばらつき。
    POLY: u8 = 84 => ("poly", 0, 1, 1, Track),
    HUMANIZE: u8 = 85 => ("humanize", 0, 100, 0, Track),
    /// 強弱でフィルターの開きを変える量（`v` が小さいほど閉じる。`v15` では変えない）。
    VEL_CUTOFF: u8 = 86 => ("vel_cutoff", 0, 100, 0, Track),
    /// EQ の 1 バンド目の種類（0 = なし、1 = 山型、2 = 低音シェルフ、3 = 高音シェルフ、
    /// 4 = ローパス、5 = ハイパス、6 = ノッチ）と、歪み（`tdrive`）の前に置くか（1 = 前）。
    /// 1 バンド目の周波数・量・Q は `eq_freq`・`eq_gain`・`eq_q`。種類が 0 でも `eq_gain` が 24 以外なら
    /// 山型として働く（2 バンドに広げる前の曲と同じ音）。
    EQ_TYPE: u8 = 87 => ("eq_type", 0, 6, 0, Track),
    EQ_PRE: u8 = 88 => ("eq_pre", 0, 1, 0, Track),
    /// EQ の 2〜4 バンド目（種類・周波数・量・Q・歪みの前か）。単位は 1 バンド目と同じ。
    EQ2_TYPE: u8 = 89 => ("eq2_type", 0, 6, 0, Track),
    EQ2_FREQ: u8 = 90 => ("eq2_freq", 0, 127, 64, Track),
    EQ2_GAIN: u8 = 91 => ("eq2_gain", 0, 48, 24, Track),
    EQ2_Q: u8 = 92 => ("eq2_q", 1, 100, 10, Track),
    EQ2_PRE: u8 = 93 => ("eq2_pre", 0, 1, 0, Track),
    EQ3_TYPE: u8 = 94 => ("eq3_type", 0, 6, 0, Track),
    EQ3_FREQ: u8 = 95 => ("eq3_freq", 0, 127, 64, Track),
    EQ3_GAIN: u8 = 96 => ("eq3_gain", 0, 48, 24, Track),
    EQ3_Q: u8 = 97 => ("eq3_q", 1, 100, 10, Track),
    EQ3_PRE: u8 = 98 => ("eq3_pre", 0, 1, 0, Track),
    EQ4_TYPE: u8 = 99 => ("eq4_type", 0, 6, 0, Track),
    EQ4_FREQ: u8 = 100 => ("eq4_freq", 0, 127, 64, Track),
    EQ4_GAIN: u8 = 101 => ("eq4_gain", 0, 48, 24, Track),
    EQ4_Q: u8 = 102 => ("eq4_q", 1, 100, 10, Track),
    EQ4_PRE: u8 = 103 => ("eq4_pre", 0, 1, 0, Track),
    /// トラック単位の歪み（0 = なし。和音や重なった音が混ざってから歪む）と、その種類。
    /// 種類は 0 = 柔らかい（`tanh`）、1 = 硬い、2 = 真空管風（非対称）、3 = ファズ。
    TDRIVE: u8 = 104 => ("tdrive", 0, 100, 0, Track),
    TDRIVE_TYPE: u8 = 105 => ("tdrive_type", 0, 3, 0, Track),
    /// 1 音ずつの歪み（`drive`）の種類（`tdrive_type` と同じ値）。
    DRIVE_TYPE: u8 = 106 => ("drive_type", 0, 3, 0, Track),
    /// トラック単位の歪みを 2 倍のレートで計算して、折り返しノイズを減らすか（1 = する）。
    TDRIVE_OS: u8 = 107 => ("tdrive_os", 0, 1, 0, Track),
    /// トラックのエフェクトの順番（小さいほど先。同じ値なら既定の順）。既定値は今の順
    /// （歪み 1 → ビットクラッシャー 2 → EQ の後のバンド 3 → コンプ 4 → フェイザー 5 →
    /// フランジャー 6）。EQ の歪みの前のバンドは、いつも歪みの直前に付いて動く。
    ORD_TDRIVE: u8 = 108 => ("ord_tdrive", 0, 9, 1, Track),
    ORD_CRUSH: u8 = 109 => ("ord_crush", 0, 9, 2, Track),
    ORD_EQ: u8 = 110 => ("ord_eq", 0, 9, 3, Track),
    ORD_COMP: u8 = 111 => ("ord_comp", 0, 9, 4, Track),
    ORD_PHASER: u8 = 112 => ("ord_phaser", 0, 9, 5, Track),
    ORD_FLANGER: u8 = 113 => ("ord_flanger", 0, 9, 6, Track),
    /// 表情（0〜100、既定 100 = 変えない）。音量・フィルターの開き・弓のノイズを 1 つで動かす
    /// （弓の圧力と速さ、息の強さ）。`v` と違い、音符をまたいで `%expr=値,音長` でなめらかに動かす。
    EXPR: u8 = 114 => ("expr", 0, 100, 100, Track),
    /// グラニュラー（トラックごとのインサート）のかかり具合（0 = なし、100 = 粒の音だけ）。
    GRAIN: u8 = 115 => ("grain", 0, 100, 0, Track),
    /// グラニュラーの形（どれもトラック単位。意味と単位は `fx::granular` と取扱説明書）：
    /// 粒の長さ・出す速さ・拍に合わせる・読む位置とばらつき・高さとばらつき・逆再生・左右・凍結・
    /// 音の高さに合わせる・並ぶ位置・重なる数で出す・コード（種類・音域・選び方）・粒の音量の形
    /// （立ち上がり・消え際・曲がり具合）・タイミングと音量のばらつき・位相合わせ。
    GR_SIZE: u8 = 116 => ("gr_size", 5, 500, 30, Track),
    GR_DENSITY: u8 = 117 => ("gr_density", 1, 5000, 50, Track),
    GR_SYNC: u8 = 118 => ("gr_sync", 0, 32, 0, Track),
    GR_POS: u8 = 119 => ("gr_pos", 0, 100, 10, Track),
    GR_SPREAD: u8 = 120 => ("gr_spread", 0, 100, 20, Track),
    GR_PITCH: u8 = 121 => ("gr_pitch", 0, 48, 24, Track),
    GR_JITTER: u8 = 122 => ("gr_jitter", 0, 1200, 0, Track),
    GR_REV: u8 = 123 => ("gr_rev", 0, 100, 0, Track),
    GR_WIDTH: u8 = 124 => ("gr_width", 0, 100, 50, Track),
    GR_FREEZE: u8 = 125 => ("gr_freeze", 0, 1, 0, Track),
    GR_TRACK: u8 = 126 => ("gr_track", 0, 1, 0, Track),
    ORD_GRAIN: u8 = 127 => ("ord_grain", 0, 9, 0, Track),
    GR_COUNT: u8 = 128 => ("gr_count", 0, 64, 0, Track),
    GR_CHORD: u8 = 129 => ("gr_chord", 0, 11, 0, Track),
    GR_CRANGE: u8 = 130 => ("gr_crange", 1, 16, 4, Track),
    GR_STRUM: u8 = 131 => ("gr_strum", 0, 3, 0, Track),
    GR_ATK: u8 = 132 => ("gr_atk", 0, 100, 50, Track),
    GR_DCY: u8 = 133 => ("gr_dcy", 0, 100, 50, Track),
    GR_CURVE: u8 = 134 => ("gr_curve", 0, 100, 50, Track),
    GR_TJIT: u8 = 135 => ("gr_tjit", 0, 100, 0, Track),
    GR_LJIT: u8 = 136 => ("gr_ljit", 0, 100, 0, Track),
    GR_ALIGN: u8 = 137 => ("gr_align", 0, 1, 0, Track),
    /// ハーモナイザー（トラックごとのインサート。意味と単位は `fx::harmonizer` と取扱説明書）：
    /// 重ねる量（0 = なし）・ずらし方（0 = 半音の固定、1 = スケール追従）・1 声目と 2 声目のずれ
    /// （24 が 0）・スケールの主音と種類・声のデチューン（セント）・左右の広がり・並ぶ位置。
    HARM: u8 = 138 => ("harm", 0, 100, 0, Track),
    HARM_MODE: u8 = 139 => ("harm_mode", 0, 1, 1, Track),
    HARM_INT: u8 = 140 => ("harm_int", 0, 48, 31, Track),
    HARM_INT2: u8 = 141 => ("harm_int2", 0, 48, 24, Track),
    HARM_KEY: u8 = 142 => ("harm_key", 0, 11, 0, Track),
    HARM_SCALE: u8 = 143 => ("harm_scale", 0, 6, 0, Track),
    HARM_DET: u8 = 144 => ("harm_det", 0, 50, 0, Track),
    HARM_WIDTH: u8 = 145 => ("harm_width", 0, 100, 50, Track),
    ORD_HARM: u8 = 146 => ("ord_harm", 0, 9, 7, Track),
    /// マルチバンドコンプ（意味と単位は `fx::mbc` と取扱説明書）。トラック用：強さ（0 = なし）・
    /// 下の分け目（Hz）・上の分け目（Hz）・動きの速さ・並ぶ位置。マスター用（音源全体）：強さ・
    /// 下の分け目・上の分け目。
    MBC: u8 = 147 => ("mbc", 0, 100, 0, Track),
    MBC_LOW: u8 = 148 => ("mbc_low", 40, 400, 120, Track),
    MBC_HIGH: u8 = 149 => ("mbc_high", 1000, 8000, 2500, Track),
    MBC_SPEED: u8 = 150 => ("mbc_speed", 1, 100, 50, Track),
    ORD_MBC: u8 = 151 => ("ord_mbc", 0, 9, 4, Track),
    MST_MBC: u8 = 152 => ("mst_mbc", 0, 100, 0, Synth),
    MST_MBC_LOW: u8 = 153 => ("mst_mbc_low", 40, 400, 120, Synth),
    MST_MBC_HIGH: u8 = 154 => ("mst_mbc_high", 1000, 8000, 2500, Synth),
    // 0〜7 は内蔵の表、8 は `@wave` で書いた波形
    /// ウェーブテーブル（音色 `@13`）：表の種類（0〜7）・表の中の位置（0〜100）・位相のゆがみ（0〜100）。
    WT: u8 = 155 => ("wt", 0, WT_TABLES as u32 + 1, 0, Track),
    WT_POS: u8 = 156 => ("wt_pos", 0, 100, 0, Track),
    WT_WARP: u8 = 157 => ("wt_warp", 0, 100, 0, Track),
    /// FM のユニゾン：声の数（1〜4）・声のずらし（0〜100）・ゆっくりした音程の揺れ（0〜100）。
    FM_UNI: u8 = 158 => ("fm_uni", 1, 4, 1, Track),
    FM_DET: u8 = 159 => ("fm_det", 0, 100, 0, Track),
    FM_DRIFT: u8 = 160 => ("fm_drift", 0, 100, 0, Track),
    /// 出力の送り先のトラック（0 = 全体へ直接、1〜32 = そのトラックのエフェクトを通してから全体へ）。
    BUS: u8 = 161 => ("bus", 0, 32, 0, Track),
    /// サンプラー（`@14`）：録音のスロット（0〜7）・繰り返し（0 / 1）・開始位置（0〜100%）。
    SMP: u8 = 162 => ("smp", 0, SAMPLE_SLOTS as u32 - 1, 0, Track),
    SMP_LOOP: u8 = 163 => ("smp_loop", 0, 1, 0, Track),
    SMP_START: u8 = 164 => ("smp_start", 0, 100, 0, Track),
    /// 逆再生リバーブ（`#synth va rrev_lead=…` で先読みを入れた曲だけで効く。`fx` ではなく `rrev`）：
    /// 量（0 = なし）・膨らみの長さ（ミリ秒）。
    RREV: u8 = 165 => ("rrev", 0, 100, 0, Track),
    RREV_LEN: u8 = 166 => ("rrev_len", 20, 500, 300, Track),
    /// 多オペレーター FM（`@15`）：オペレーターの本数（2〜6）・つなぎ方（アルゴリズム）の番号・帰還（0〜100）。
    FMX_OPS: u8 = 167 => ("fmx_ops", 2, 6, 2, Track),
    FMX_ALGO: u8 = 168 => ("fmx_algo", 0, 63, 0, Track),
    FMX_FB: u8 = 169 => ("fmx_fb", 0, 100, 0, Track),
    /// オペレーターごとのパラメータの先頭の番号と、1 本あたりの数。`fmx1_ratio` が 170、`fmx2_ratio` が 175…。
    FMX_OP_BASE: u8 = 170 => ("fmx1_ratio", 0, 3200, 100, Track),
    = 171 => ("fmx1_level", 0, 400, 100, Track),
    = 172 => ("fmx1_env", 0, 400, 0, Track),
    = 173 => ("fmx1_decay", 1, 500, 30, Track),
    = 174 => ("fmx1_det", 0, 200, 100, Track),
    = 175 => ("fmx2_ratio", 0, 3200, 100, Track),
    = 176 => ("fmx2_level", 0, 400, 50, Track),
    = 177 => ("fmx2_env", 0, 400, 0, Track),
    = 178 => ("fmx2_decay", 1, 500, 30, Track),
    = 179 => ("fmx2_det", 0, 200, 100, Track),
    = 180 => ("fmx3_ratio", 0, 3200, 100, Track),
    = 181 => ("fmx3_level", 0, 400, 30, Track),
    = 182 => ("fmx3_env", 0, 400, 0, Track),
    = 183 => ("fmx3_decay", 1, 500, 30, Track),
    = 184 => ("fmx3_det", 0, 200, 100, Track),
    = 185 => ("fmx4_ratio", 0, 3200, 100, Track),
    = 186 => ("fmx4_level", 0, 400, 20, Track),
    = 187 => ("fmx4_env", 0, 400, 0, Track),
    = 188 => ("fmx4_decay", 1, 500, 30, Track),
    = 189 => ("fmx4_det", 0, 200, 100, Track),
    = 190 => ("fmx5_ratio", 0, 3200, 100, Track),
    = 191 => ("fmx5_level", 0, 400, 15, Track),
    = 192 => ("fmx5_env", 0, 400, 0, Track),
    = 193 => ("fmx5_decay", 1, 500, 30, Track),
    = 194 => ("fmx5_det", 0, 200, 100, Track),
    = 195 => ("fmx6_ratio", 0, 3200, 100, Track),
    = 196 => ("fmx6_level", 0, 400, 10, Track),
    = 197 => ("fmx6_env", 0, 400, 0, Track),
    = 198 => ("fmx6_decay", 1, 500, 30, Track),
    = 199 => ("fmx6_det", 0, 200, 100, Track),
    /// オペレーター 1 本分の中の並び：周波数の比（×100）・音量または変調の深さ・出だしで足す量・その減衰の速さ・音程のずれ。
    /// テープ風の揺れと飽和（`fx::tape`）：全体の量（0 = なし）・ワウ・フラッター・飽和・高域の丸めの倍率
    /// （100 が標準）・並ぶ位置。テープストップ（`fx::tstop`）：止まり具合・並ぶ位置。
    /// マスターのクラックル（`fx::crackle`）：粒の多さ・粒の大きさ・大きい粒の割合。
    TAPE: u8 = 200 => ("tape", 0, 100, 0, Track),
    TAPE_WOW: u8 = 201 => ("tape_wow", 0, 200, 100, Track),
    TAPE_FLUTTER: u8 = 202 => ("tape_flutter", 0, 200, 100, Track),
    TAPE_SAT: u8 = 203 => ("tape_sat", 0, 200, 100, Track),
    TAPE_TONE: u8 = 204 => ("tape_tone", 0, 200, 100, Track),
    ORD_TAPE: u8 = 205 => ("ord_tape", 0, 9, 9, Track),
    TSTOP: u8 = 206 => ("tstop", 0, 100, 0, Track),
    ORD_TSTOP: u8 = 207 => ("ord_tstop", 0, 9, 8, Track),
    MST_CRK: u8 = 208 => ("mst_crk", 0, 100, 0, Synth),
    MST_CRK_LVL: u8 = 209 => ("mst_crk_lvl", 0, 100, 50, Synth),
    MST_CRK_BIG: u8 = 210 => ("mst_crk_big", 0, 100, 10, Synth),
    /// ロータリー（`fx::rotary`）：混ぜ具合・回転の速さ（0 遅い〜100 速い）・ホーンとドラムの割合・並ぶ位置。
    ROT: u8 = 211 => ("rot", 0, 100, 0, Track),
    ROT_SPEED: u8 = 212 => ("rot_speed", 0, 100, 0, Track),
    ROT_HORN: u8 = 213 => ("rot_horn", 0, 100, 50, Track),
    ORD_ROT: u8 = 214 => ("ord_rot", 0, 9, 8, Track),
    /// トランジェントシェイパー（`fx::transient`）：アタック・サステイン（どちらも 100 で何もしない）・並ぶ位置。
    TS_ATK: u8 = 215 => ("ts_atk", 0, 200, 100, Track),
    TS_SUS: u8 = 216 => ("ts_sus", 0, 200, 100, Track),
    ORD_TS: u8 = 217 => ("ord_ts", 0, 9, 4, Track),
    /// ウェーブフォルダー（`fx::fold`）：折り返しの強さ・非対称・並ぶ位置。
    FOLD: u8 = 218 => ("fold", 0, 100, 0, Track),
    FOLD_SYM: u8 = 219 => ("fold_sym", 0, 100, 0, Track),
    ORD_FOLD: u8 = 220 => ("ord_fold", 0, 9, 1, Track),
    /// コムフィルター（`fx::comb`）：混ぜ具合・帰還・帰還を逆相に・音の高さに合わせる・固定の周波数・並ぶ位置。
    COMB: u8 = 221 => ("comb", 0, 100, 0, Track),
    COMB_FB: u8 = 222 => ("comb_fb", 0, 99, 60, Track),
    COMB_NEG: u8 = 223 => ("comb_neg", 0, 1, 0, Track),
    COMB_TRACK: u8 = 224 => ("comb_track", 0, 1, 1, Track),
    COMB_HZ: u8 = 225 => ("comb_hz", 20, 2000, 220, Track),
    ORD_COMB: u8 = 226 => ("ord_comb", 0, 9, 6, Track),
    MUTE: u8 = 227 => ("mute", 0, 100, 0, Track),
    MUTE_VEL: u8 = 228 => ("mute_vel", 0, 100, 0, Track),
    NHARM: u8 = 229 => ("nharm", 0, 3, 0, Track),
    NHARM_MIX: u8 = 230 => ("nharm_mix", 0, 100, 100, Track),
    FBK: u8 = 231 => ("fbk", 0, 100, 0, Track),
    FBK_TIME: u8 = 232 => ("fbk_time", 50, 4000, 800, Track),
    GR_SRC: u8 = 233 => ("gr_src", 0, SAMPLE_SLOTS as u32, 0, Track),
    GR_VOICES: u8 = 234 => ("gr_voices", 0, 1, 0, Track),
    /// 加算合成（`@16`）：倍音の数（1〜32）・音量の傾き（dB/オクターブ）・基本の減衰の長さ（0.1 秒単位）・
    /// 高い倍音ほど速く消える度合い（50 が 1/n）・倍音のずれ（非調和性）・ハンマーの打つ位置（弦の長さの %）・
    /// 二段減衰の余韻の割合・音域ごとの減衰の変化（100 で 1 オクターブ上がるごとに半分の長さ）。
    ADD_N: u8 = 235 => ("add_n", 1, 32, 16, Track),
    ADD_TILT: u8 = 236 => ("add_tilt", 0, 24, 6, Track),
    ADD_DECAY: u8 = 237 => ("add_decay", 1, 255, 40, Track),
    ADD_DTILT: u8 = 238 => ("add_dtilt", 0, 100, 50, Track),
    ADD_INH: u8 = 239 => ("add_inh", 0, 100, 8, Track),
    ADD_HAMMER: u8 = 240 => ("add_hammer", 0, 50, 12, Track),
    ADD_AFTER: u8 = 241 => ("add_after", 0, 100, 0, Track),
    ADD_KEY: u8 = 242 => ("add_key", 0, 100, 0, Track),
    /// 加算合成（`@16`）の基音の持ち上げ（dB）。傾きで高い倍音を落としても、基音だけは強いまま残す。
    ADD_FUND: u8 = 243 => ("add_fund", 0, 24, 0, Track),
    ADD_THUMP: u8 = 244 => ("add_thump", 0, 100, 0, Track),
    ADD_THUMP_HZ: u8 = 245 => ("add_thump_hz", 20, 400, 80, Track),
    ADD_EVEN: u8 = 246 => ("add_even", 0, 24, 0, Track),
    ADD_VEL: u8 = 247 => ("add_vel", 0, 100, 0, Track),
    ADD_THUMP_VAR: u8 = 248 => ("add_thump_var", 0, 100, 0, Track),
    ADD_CLICK: u8 = 249 => ("add_click", 0, 100, 0, Track),
    ADD_BODY: u8 = 250 => ("add_body", 0, 100, 0, Track),
    ADD_BEAT: u8 = 251 => ("add_beat", 0, 100, 0, Track),
    ADD_STRIKE: u8 = 252 => ("add_strike", 0, 100, 0, Track),
    ADD_LEV: u8 = 253 => ("add_lev", 0, 100, 50, Track),
    REV_LOW: u8 = 254 => ("rev_low", 0, 100, 0, Synth),
    PEDAL: u8 = 255 => ("pedal", 0, 1, 0, Track),
    // 256 番以降（2 ページ目）
    // 256 番以降は 2 ページ目（`Synth::set_param_hi`）。番号は `u16`
    POLY_NORM: u16 = 256 => ("poly_norm", 0, 100, 100, Track),
    RESO: u16 = 257 => ("reso", 0, 100, 0, Track),
    RESO_DECAY: u16 = 258 => ("reso_decay", 0, 100, 50, Synth),
    ADD_TILT_KEY: u16 = 259 => ("add_tilt_key", 0, 100, 50, Track),
    ADD_INH_KEY: u16 = 260 => ("add_inh_key", 0, 100, 50, Track),
    /// モジュレーションのスロット 1〜4（`mod1_*`〜`mod4_*`）。ソース（0 = なし）・行き先（`lfo_dest` と同じ表）・
    /// 深さ（100 が 0、0 で -100%、200 で +100%）の 3 つ組。
    MOD1_SRC: u16 = 261 => ("mod1_src", 0, MOD_SRC_MAX, 0, Track),
    MOD1_DST: u16 = 262 => ("mod1_dst", 0, LFO_DEST_MAX, 0, Track),
    MOD1_AMT: u16 = 263 => ("mod1_amt", 0, 200, 100, Track),
    MOD2_SRC: u16 = 264 => ("mod2_src", 0, MOD_SRC_MAX, 0, Track),
    MOD2_DST: u16 = 265 => ("mod2_dst", 0, LFO_DEST_MAX, 0, Track),
    MOD2_AMT: u16 = 266 => ("mod2_amt", 0, 200, 100, Track),
    MOD3_SRC: u16 = 267 => ("mod3_src", 0, MOD_SRC_MAX, 0, Track),
    MOD3_DST: u16 = 268 => ("mod3_dst", 0, LFO_DEST_MAX, 0, Track),
    MOD3_AMT: u16 = 269 => ("mod3_amt", 0, 200, 100, Track),
    MOD4_SRC: u16 = 270 => ("mod4_src", 0, MOD_SRC_MAX, 0, Track),
    MOD4_DST: u16 = 271 => ("mod4_dst", 0, LFO_DEST_MAX, 0, Track),
    MOD4_AMT: u16 = 272 => ("mod4_amt", 0, 200, 100, Track),
    /// フィルターのエンベロープの立ち上がり（10ms 単位、0 で即座）・保持（%）・余韻（10ms 単位、
    /// 0 で離しても `fdecay` のまま減衰を続ける）。どれも 0 なら以前と同じ形（新しい音で開き、`fdecay` で閉じる）。
    FATTACK: u16 = 273 => ("fattack", 0, 255, 0, Track),
    FSUSTAIN: u16 = 274 => ("fsustain", 0, 100, 0, Track),
    FRELEASE: u16 = 275 => ("frelease", 0, 255, 0, Track),
    /// 汎用のエンベロープ 1・2（`menv1_*`・`menv2_*`）の立ち上がり・減衰・保持・余韻。行き先は持たず、
    /// モジュレーションのスロットのソース 9・10 として使う。
    MENV1_ATTACK: u16 = 276 => ("menv1_attack", 0, 255, 0, Track),
    MENV1_DECAY: u16 = 277 => ("menv1_decay", 1, 255, 30, Track),
    MENV1_SUSTAIN: u16 = 278 => ("menv1_sustain", 0, 100, 0, Track),
    MENV1_RELEASE: u16 = 279 => ("menv1_release", 1, 255, 10, Track),
    MENV2_ATTACK: u16 = 280 => ("menv2_attack", 0, 255, 0, Track),
    MENV2_DECAY: u16 = 281 => ("menv2_decay", 1, 255, 30, Track),
    MENV2_SUSTAIN: u16 = 282 => ("menv2_sustain", 0, 100, 0, Track),
    MENV2_RELEASE: u16 = 283 => ("menv2_release", 1, 255, 10, Track),
    /// 2 つ目の発振器の拡張。ハードシンク（`sync` 1 で有効、`sync_pitch` は同期したときの高さの上げ幅・半音）、
    /// リングモジュレーション（`ring`、%）、ユニゾン（`osc2_voices`・`osc2_det`）、ノイズの層（`noise`・`noise_tone`）。
    /// どれも既定値では今までと同じ音。
    SYNC: u16 = 284 => ("sync", 0, 1, 0, Track),
    SYNC_PITCH: u16 = 285 => ("sync_pitch", 0, 48, 0, Track),
    RING: u16 = 286 => ("ring", 0, 100, 0, Track),
    OSC2_VOICES: u16 = 287 => ("osc2_voices", 1, 7, 1, Track),
    OSC2_DET: u16 = 288 => ("osc2_det", 0, 100, 30, Track),
    NOISE_AMT: u16 = 289 => ("noise", 0, 100, 0, Track),
    NOISE_TONE: u16 = 290 => ("noise_tone", 0, 100, 100, Track),
    /// ディレイの拡張。`dly_mode`（0 = ピンポン、1 = 左右が独立、2 = テープ）、右の間隔 `dly_steps_r`（0 = 左と同じ）、
    /// 拍の割り方 `dly_feel`（0 = そのまま、1 = 付点、2 = 3 連）、テープの揺れ `dly_wow` と帰還の歪み `dly_sat`。
    /// すべて既定値では今までと同じ音。
    DLY_MODE: u16 = 291 => ("dly_mode", 0, 2, 0, Synth),
    DLY_STEPS_R: u16 = 292 => ("dly_steps_r", 0, 16, 0, Synth),
    DLY_FEEL: u16 = 293 => ("dly_feel", 0, 2, 0, Synth),
    DLY_WOW: u16 = 294 => ("dly_wow", 0, 100, 0, Synth),
    DLY_SAT: u16 = 295 => ("dly_sat", 0, 100, 0, Synth),
    /// リバーブの種類。`rev_type`（0 = ルーム、1 = プレート、2 = ゲート、3 = リバース、4 = ホール）と、
    /// ゲートの長さ・リバースの区間を決める `rev_len`（10ms 単位）。どちらも既定値では今までと同じ音。
    REV_TYPE: u16 = 296 => ("rev_type", 0, 6, 0, Synth),
    REV_LEN: u16 = 297 => ("rev_len", 1, 100, 30, Synth),
    /// フィルターの拡張。`fmode`（0 = 状態変数、1 = ラダー）、入力の歪み `fdrive`、2 つ目のフィルター
    /// （`f2` 0 = なし・1 = 直列・2 = 並列、`f2_type`、`f2_cut` = 1 つ目との差で 64 が同じ）。
    /// どれも既定値では今までと同じ音。
    FMODE: u16 = 298 => ("fmode", 0, 1, 0, Track),
    FDRIVE: u16 = 299 => ("fdrive", 0, 100, 0, Track),
    F2: u16 = 300 => ("f2", 0, 2, 0, Track),
    F2_TYPE: u16 = 301 => ("f2_type", 0, 3, 0, Track),
    F2_CUT: u16 = 302 => ("f2_cut", 0, 127, 64, Track),
    /// ステップ変調（スロットのソース 11）と多段エンベロープ（ソース 12）。
    /// `step_n`・`step_rate`・`step_glide` と `stp1`〜`stp16`（連番）、`mseg_l1`〜`l4`・`mseg_t1`〜`t4`（連番）・`mseg_loop`。
    STEP_N: u16 = 303 => ("step_n", 1, 16, 8, Track),
    STEP_RATE: u16 = 304 => ("step_rate", 1, 16, 1, Track),
    STEP_GLIDE: u16 = 305 => ("step_glide", 0, 100, 0, Track),
    STP1: u16 = 306 => ("stp1", 0, 100, 0, Track),
    = 307 => ("stp2", 0, 100, 0, Track),
    = 308 => ("stp3", 0, 100, 0, Track),
    = 309 => ("stp4", 0, 100, 0, Track),
    = 310 => ("stp5", 0, 100, 0, Track),
    = 311 => ("stp6", 0, 100, 0, Track),
    = 312 => ("stp7", 0, 100, 0, Track),
    = 313 => ("stp8", 0, 100, 0, Track),
    = 314 => ("stp9", 0, 100, 0, Track),
    = 315 => ("stp10", 0, 100, 0, Track),
    = 316 => ("stp11", 0, 100, 0, Track),
    = 317 => ("stp12", 0, 100, 0, Track),
    = 318 => ("stp13", 0, 100, 0, Track),
    = 319 => ("stp14", 0, 100, 0, Track),
    = 320 => ("stp15", 0, 100, 0, Track),
    = 321 => ("stp16", 0, 100, 0, Track),
    MSEG_L1: u16 = 322 => ("mseg_l1", 0, 100, 100, Track),
    = 323 => ("mseg_l2", 0, 100, 60, Track),
    = 324 => ("mseg_l3", 0, 100, 60, Track),
    = 325 => ("mseg_l4", 0, 100, 0, Track),
    MSEG_T1: u16 = 326 => ("mseg_t1", 0, 255, 10, Track),
    = 327 => ("mseg_t2", 0, 255, 10, Track),
    = 328 => ("mseg_t3", 0, 255, 10, Track),
    = 329 => ("mseg_t4", 0, 255, 10, Track),
    MSEG_LOOP: u16 = 330 => ("mseg_loop", 0, 1, 0, Track),
    /// ノイズゲート・ディエッサー・エキサイター・ステレオイメージャー・周波数シフター（トラックのエフェクト）。
    /// どれも 0 や 100 など「何もしない」値が既定で、並ぶ位置（`ord_*`）は 0〜9。
    GATE_TH: u16 = 331 => ("gate_th", 0, 100, 0, Track),
    GATE_REL: u16 = 332 => ("gate_rel", 1, 100, 20, Track),
    ORD_GATE: u16 = 333 => ("ord_gate", 0, 9, 0, Track),
    DEESS: u16 = 334 => ("deess", 0, 100, 0, Track),
    DEESS_FREQ: u16 = 335 => ("deess_freq", 0, 127, 100, Track),
    DEESS_TH: u16 = 336 => ("deess_th", 1, 100, 30, Track),
    ORD_DEESS: u16 = 337 => ("ord_deess", 0, 9, 5, Track),
    EXC: u16 = 338 => ("exc", 0, 100, 0, Track),
    EXC_FREQ: u16 = 339 => ("exc_freq", 0, 127, 90, Track),
    ORD_EXC: u16 = 340 => ("ord_exc", 0, 9, 6, Track),
    IMG: u16 = 341 => ("img", 0, 200, 100, Track),
    IMG_MONO: u16 = 342 => ("img_mono", 0, 127, 0, Track),
    ORD_IMG: u16 = 343 => ("ord_img", 0, 9, 9, Track),
    FSHIFT: u16 = 344 => ("fshift", 0, 200, 100, Track),
    FSHIFT_MIX: u16 = 345 => ("fshift_mix", 0, 100, 50, Track),
    ORD_FSHIFT: u16 = 346 => ("ord_fshift", 0, 9, 7, Track),
    /// スタッター（`fx::stutter`）：繰り返す音長の分母（0 で何もしない）・鳴らす割合・並ぶ位置。
    STUT: u16 = 347 => ("stut", 0, 96, 0, Track),
    STUT_GATE: u16 = 348 => ("stut_gate", 1, 100, 100, Track),
    ORD_STUT: u16 = 349 => ("ord_stut", 0, 9, 9, Track),
    /// サンプラーの終了位置（%、100 で最後まで）。`smp_start` と合わせて録音の一区間（スライス）だけを鳴らす。
    SMP_END: u16 = 350 => ("smp_end", 0, 100, 100, Track),
    GATE_HOLD: u16 = 351 => ("gate_hold", 0, 100, 0, Track),
    STEP_KEY: u16 = 352 => ("step_key", 0, 1, 0, Track),
    FSHIFT_FB: u16 = 353 => ("fshift_fb", 0, 95, 0, Track),
    STUT_DOT: u16 = 354 => ("stut_dot", 0, 2, 0, Track),
    /// ハイパス `hpf` を鳴らした音の高さに追従させる割合（%）。0 で固定。
    HPF_KEY: u16 = 355 => ("hpf_key", 0, 100, 0, Track),
    /// スーパーソウの中央の声と端の声の音量のバランス（50 で従来の表のまま）。
    UNI_BLEND: u16 = 356 => ("uni_blend", 0, 100, 50, Track),
    /// スーパーソウのデチューン配分の曲線（50 で従来のまま）。
    UNI_CURVE: u16 = 357 => ("uni_curve", 0, 100, 50, Track),
    /// スーパーソウの声ごとの音程のゆっくりした揺れ（`fm_drift` と同じ作り）。
    UNI_DRIFT: u16 = 358 => ("uni_drift", 0, 100, 0, Track),
    /// 発音ごとの位相の決め方（0 = 固定表、1 = 発音ごとにランダム、2 = free-run）。
    PHASE_MODE: u16 = 359 => ("phase_mode", 0, 2, 0, Track),
    /// 層：このトラックが層なら親のトラックの番号 + 1（翻訳が書く。0 は層でない）。
    LAY_OF: u16 = 360 => ("lay_of", 0, 255, 0, Track),
    /// 層の音量・左右・音程（半音・セント）・鳴らす鍵盤と強さの範囲・範囲の端のなめらかさ・鳴り始めの遅れ。
    LAY_LEVEL: u16 = 361 => ("lay_level", 0, 100, 100, Track),
    LAY_PAN: u16 = 362 => ("lay_pan", 0, 100, 50, Track),
    LAY_SEMI: u16 = 363 => ("lay_semi", 0, 96, 48, Track),
    LAY_CENT: u16 = 364 => ("lay_cent", 0, 100, 50, Track),
    LAY_KEY_LO: u16 = 365 => ("lay_key_lo", 0, 127, 0, Track),
    LAY_KEY_HI: u16 = 366 => ("lay_key_hi", 0, 127, 127, Track),
    LAY_VEL_LO: u16 = 367 => ("lay_vel_lo", 0, 15, 0, Track),
    LAY_VEL_HI: u16 = 368 => ("lay_vel_hi", 0, 15, 15, Track),
    LAY_FADE: u16 = 369 => ("lay_fade", 0, 100, 0, Track),
    LAY_DELAY: u16 = 370 => ("lay_delay", 0, 255, 0, Track),
    /// ポリフォニックと和音の同時発音数（8〜32）。
    POLY_VOICES: u16 = 371 => ("poly_voices", 8, 32, 16, Track),
    /// マクロのつまみ（`macro1`〜`macro3`）と、つまみごとの行き先・量 3 組（`mc1_dst1`・`mc1_amt1` …、連番）。
    MACRO1: u16 = 372 => ("macro1", 0, 100, 0, Track),
    = 373 => ("macro2", 0, 100, 0, Track),
    = 374 => ("macro3", 0, 100, 0, Track),
    MC1_DST1: u16 = 375 => ("mc1_dst1", 0, LFO_DEST_MAX, 0, Track),
    = 376 => ("mc1_amt1", 0, 200, 100, Track),
    = 377 => ("mc1_dst2", 0, LFO_DEST_MAX, 0, Track),
    = 378 => ("mc1_amt2", 0, 200, 100, Track),
    = 379 => ("mc1_dst3", 0, LFO_DEST_MAX, 0, Track),
    = 380 => ("mc1_amt3", 0, 200, 100, Track),
    = 381 => ("mc2_dst1", 0, LFO_DEST_MAX, 0, Track),
    = 382 => ("mc2_amt1", 0, 200, 100, Track),
    = 383 => ("mc2_dst2", 0, LFO_DEST_MAX, 0, Track),
    = 384 => ("mc2_amt2", 0, 200, 100, Track),
    = 385 => ("mc2_dst3", 0, LFO_DEST_MAX, 0, Track),
    = 386 => ("mc2_amt3", 0, 200, 100, Track),
    = 387 => ("mc3_dst1", 0, LFO_DEST_MAX, 0, Track),
    = 388 => ("mc3_amt1", 0, 200, 100, Track),
    = 389 => ("mc3_dst2", 0, LFO_DEST_MAX, 0, Track),
    = 390 => ("mc3_amt2", 0, 200, 100, Track),
    = 391 => ("mc3_dst3", 0, LFO_DEST_MAX, 0, Track),
    = 392 => ("mc3_amt3", 0, 200, 100, Track),
    /// 取り込んだ表のスロット（`%wt=9` のとき。`#wavetable` のスロット 0〜7）。
    WT_SLOT: u16 = 393 => ("wt_slot", 0, 7, 0, Track),
    /// 物理モデルの弦（`@17`）：低域の減衰の時間・高域の減衰の速さ・弾く硬さ・弾く位置。
    STR_DECAY: u16 = 394 => ("str_decay", 0, 255, 140, Track),
    STR_DAMP: u16 = 395 => ("str_damp", 0, 100, 50, Track),
    STR_HARD: u16 = 396 => ("str_hard", 0, 100, 60, Track),
    STR_POS: u16 = 397 => ("str_pos", 0, 100, 20, Track),
    /// ティンパニ（`@19`）：撥の硬さ・打つ位置（縁からの距離）・(0,1) モードの「ドン」の量・手で止める度合い。
    TIMP_MALLET: u16 = 398 => ("timp_mallet", 0, 100, 50, Track),
    TIMP_POS: u16 = 399 => ("timp_pos", 0, 100, 25, Track),
    TIMP_THUMP: u16 = 400 => ("timp_thump", 0, 100, 50, Track),
    TIMP_DAMP: u16 = 401 => ("timp_damp", 0, 100, 0, Track),
    /// 金管の奏法（`brass.rs`）：ブラッシーの量・効き方の曲がり（0.1 乗単位）・明るさの遅れ。
    BRASS: u16 = 402 => ("brass", 0, 100, 0, Track),
    BRASS_CURVE: u16 = 403 => ("brass_curve", 10, 40, 25, Track),
    BRASS_LAG: u16 = 404 => ("brass_lag", 0, 100, 30, Track),
    /// 離した後の音程（半音、24 = なし。下がフォール、上がドゥイット）・かける時間（10ms 単位）・
    /// 最後ほど速くする度合い・落ちながら絞る量。
    FALL: u16 = 405 => ("fall", 0, 48, 24, Track),
    FALL_TIME: u16 = 406 => ("fall_time", 1, 255, 20, Track),
    FALL_CURVE: u16 = 407 => ("fall_curve", 0, 100, 60, Track),
    FALL_FADE: u16 = 408 => ("fall_fade", 0, 100, 50, Track),
    /// 金管のミュート（0 = なし、1 = ストレート、2 = カップ、3 = ハーモン、4 = プランジャー）・開き・効き具合。
    BMUTE: u16 = 409 => ("bmute", 0, 4, 0, Track),
    BMUTE_OPEN: u16 = 410 => ("bmute_open", 0, 100, 50, Track),
    BMUTE_AMT: u16 = 411 => ("bmute_amt", 0, 100, 100, Track),
    /// フラッター（舌の震え）の量と速さ（Hz）、グロウル（うなり）の量。
    FLUTTER: u16 = 412 => ("flutter", 0, 100, 0, Track),
    FLUTTER_RATE: u16 = 413 => ("flutter_rate", 10, 40, 28, Track),
    GROWL: u16 = 414 => ("growl", 0, 100, 0, Track),
    /// アンサンブル（`ensemble.rs`）：奏者の数（1 = なし）・出だしのずれの最大（ms）・音程の癖（セント）・
    /// 音ごとの音程の揺れ（セント）・ビブラートの違い・明るさの違い・左右の広がり。
    ENS: u16 = 415 => ("ens", 1, 8, 1, Track),
    ENS_TIME: u16 = 416 => ("ens_time", 0, 60, 12, Track),
    ENS_PITCH: u16 = 417 => ("ens_pitch", 0, 30, 6, Track),
    ENS_JITTER: u16 = 418 => ("ens_jitter", 0, 20, 3, Track),
    ENS_VIB: u16 = 419 => ("ens_vib", 0, 100, 40, Track),
    ENS_TONE: u16 = 420 => ("ens_tone", 0, 100, 20, Track),
    ENS_SPREAD: u16 = 421 => ("ens_spread", 0, 100, 50, Track),
    /// 物理モデルの弦（`@17`）の質感：弾き方・強さで変わる硬さ・非調和性・2 つの振動面のずれ・音域による減衰。
    STR_EXC: u16 = 422 => ("str_exc", 0, 2, 0, Track),
    STR_VEL: u16 = 423 => ("str_vel", 0, 100, 30, Track),
    STR_INH: u16 = 424 => ("str_inh", 0, 100, 0, Track),
    STR_BEAT: u16 = 425 => ("str_beat", 0, 100, 20, Track),
    STR_KEY: u16 = 426 => ("str_key", 0, 100, 0, Track),
    /// 胴の共鳴（`body`）の種類：0 ヴァイオリン系・1 アコースティックギター・2 響板。
    BODY_TYPE: u16 = 427 => ("body_type", 0, 2, 0, Track),
    /// つないだ音（`&`）で高さが変わるときに滑らせる時間（ミリ秒、0 = 段差のまま。`pitch.rs` の `LegatoGlide`）。
    GLIDE: u16 = 428 => ("glide", 0, 500, 0, Track),
    /// つないだ音の移り目で弓を緩める深さ（dB、0 = なし。音量と明るさが一瞬下がる）。
    GLIDE_DIP: u16 = 429 => ("glide_dip", 0, 24, 0, Track),
    /// 弓で弾く弦楽器の音作り（`violin.rs`）：弓の位置（弦の長さの %、0 = なし）・弓の圧の揺らぎ・
    /// 細かい胴の共鳴・共鳴弦の量。
    BOW_POS: u16 = 430 => ("bow_pos", 0, 25, 0, Track),
    BOW_DRIFT: u16 = 431 => ("bow_drift", 0, 100, 0, Track),
    VBODY: u16 = 432 => ("vbody", 0, 100, 0, Track),
    SYMP: u16 = 433 => ("symp", 0, 100, 0, Track),
    /// ノイズで鳴らす管（`@18`）：作り（0 共鳴の束・1 管とジェット）・息のノイズ・鋭さ・奇数の倍音だけ・
    /// ジェットの長さ・吹く強さ。
    TUBE_MODE: u16 = 434 => ("tube_mode", 0, 1, 1, Track),
    TUBE_BREATH: u16 = 435 => ("tube_breath", 0, 100, 40, Track),
    TUBE_Q: u16 = 436 => ("tube_q", 0, 100, 60, Track),
    TUBE_ODD: u16 = 437 => ("tube_odd", 0, 1, 0, Track),
    TUBE_JET: u16 = 438 => ("tube_jet", 0, 100, 30, Track),
    TUBE_BLOW: u16 = 439 => ("tube_blow", 0, 100, 60, Track),
    /// 共鳴の束（`tube_mode` 0）だけ：共鳴を通さない空気の音の量。管とジェット（1）だけ：管の出口の
    /// 反射の暗さ。`tube_breath`・`tube_jet`・`tube_blow`・`tube_dark` は管とジェットだけ、
    /// `tube_q`・`tube_odd`・`tube_air` は共鳴の束だけが読む。
    TUBE_AIR: u16 = 440 => ("tube_air", 0, 100, 30, Track),
    TUBE_DARK: u16 = 441 => ("tube_dark", 0, 100, 60, Track),
    /// エンベロープの段ごとの曲がり具合（0〜100、50 = 今までの形）。音量（`acurve`・`dcurve`・`rcurve`）・
    /// フィルター（`facurve`・`fdcurve`・`frcurve`）・汎用の 1・2（`menv*_acurve` など）。立ち上がりは
    /// 50 より小さいと上に凸（すぐ立つ）、大きいと下に凸（ゆっくり始まる）。減衰・余韻は小さいと直線に近く、
    /// 大きいと強く曲がる。時間のパラメータの長さは変えない（`shape/curve.rs`）。
    ACURVE: u16 = 442 => ("acurve", 0, 100, 50, Track),
    DCURVE: u16 = 443 => ("dcurve", 0, 100, 50, Track),
    RCURVE: u16 = 444 => ("rcurve", 0, 100, 50, Track),
    FACURVE: u16 = 445 => ("facurve", 0, 100, 50, Track),
    FDCURVE: u16 = 446 => ("fdcurve", 0, 100, 50, Track),
    FRCURVE: u16 = 447 => ("frcurve", 0, 100, 50, Track),
    MENV1_ACURVE: u16 = 448 => ("menv1_acurve", 0, 100, 50, Track),
    MENV1_DCURVE: u16 = 449 => ("menv1_dcurve", 0, 100, 50, Track),
    MENV1_RCURVE: u16 = 450 => ("menv1_rcurve", 0, 100, 50, Track),
    MENV2_ACURVE: u16 = 451 => ("menv2_acurve", 0, 100, 50, Track),
    MENV2_DCURVE: u16 = 452 => ("menv2_dcurve", 0, 100, 50, Track),
    MENV2_RCURVE: u16 = 453 => ("menv2_rcurve", 0, 100, 50, Track),
    /// グラニュラーのフィードバック（粒の音を録る側へ戻す量、%。発散しないよう 95 まで）と、
    /// 粒の高さをスケールに丸める（0 = 丸めない、1 = 半音、2 = 長音階、3 = 短音階、4 = 五音音階）。
    GR_FB: u16 = 454 => ("gr_fb", 0, 95, 0, Track),
    GR_QUANT: u16 = 455 => ("gr_quant", 0, 4, 0, Track),
    /// サチュレーション（`sat`）とウェーブフォルダー（`fold`）を 2 倍のレートで計算するか
    /// （1 = する。高い音を強く歪ませたときの折り返しのざらつきを減らす。遅れが約 15 サンプル増える）。
    SAT_OS: u16 = 456 => ("sat_os", 0, 1, 0, Synth),
    FOLD_OS: u16 = 457 => ("fold_os", 0, 1, 0, Track),
    /// コンプの比（10 で 1:1、40 で 4:1、200 で 20:1。0 は `comp` から決める）・ニーの幅（dB。0 は
    /// 角のある形）・メイクアップ（抑えた分を何 % 持ち上げるか。50 が今までと同じ）。
    COMP_RATIO: u16 = 458 => ("comp_ratio", 0, 200, 0, Track),
    COMP_KNEE: u16 = 459 => ("comp_knee", 0, 24, 0, Track),
    COMP_MAKEUP: u16 = 460 => ("comp_makeup", 0, 100, 50, Track),
    /// LFO 1・2 の始める位置（1 周を 100 とした割合）と、1 回だけの形（1 = 頭から 1 周して止まり、
    /// 終わりの値を保つ。エンベロープのように使う）。
    LFO_PHASE: u16 = 461 => ("lfo_phase", 0, 99, 0, Track),
    LFO2_PHASE: u16 = 462 => ("lfo2_phase", 0, 99, 0, Track),
    LFO_ONCE: u16 = 463 => ("lfo_once", 0, 1, 0, Track),
    LFO2_ONCE: u16 = 464 => ("lfo2_once", 0, 1, 0, Track),
    /// フィルターの前の歪み（`fdrive`）とテープの飽和（`tape_sat`）を 2 倍のレートで計算するか
    /// （1 = する。折り返しを減らす。遅れが約 15 サンプル増え、`fdrive_os` は音ごとに少し重くなる）。
    FDRIVE_OS: u16 = 465 => ("fdrive_os", 0, 1, 0, Track),
    TAPE_OS: u16 = 466 => ("tape_os", 0, 1, 0, Track),
    /// ドラムのチョークの番号（0 = 使わない）。同じ番号のトラックのドラムは、どれかが叩かれると
    /// ほかの鳴っているものが約 10ms で止まる（オープンハットをクローズで止める）。
    CHOKE: u16 = 467 => ("choke", 0, 8, 0, Track),
    /// コンプを通した音と通す前の音の混ぜ具合（%）。100 = コンプの音だけ（今までと同じ）、0 = 原音だけ。
    /// 強くつぶした音を原音に混ぜる並列コンプ（ニューヨーク・コンプ）に使う。
    COMP_MIX: u16 = 468 => ("comp_mix", 0, 100, 100, Track),
    /// トラックの入口の音量（%。100 = 変えない、50 で約 -6dB、200 で約 +6dB）。トラックのエフェクトの前に掛け、
    /// バスで受けた音にも効く（ミキサーのインプットトリム）。バスに集めた音が大きすぎるとき、送り先に 1 つ書いて下げる。
    TRIM: u16 = 469 => ("trim", 0, 200, 100, Track),
    /// トラックの出口の音量（%。100 = 変えない）。トラックのエフェクトの後、パン・サイドチェイン・バス・センドの前に掛ける
    /// （ミキサーのフェーダー）。バスへ送る量・トラックどうしの釣り合い・バスのトラックの出す大きさを決める。
    FADER: u16 = 470 => ("fader", 0, 200, 100, Track),
    /// リバーブ・ディレイ・コーラスへの送りを、`fader` の前の音から取る（1）か後の音から取る（0、既定）か。
    /// 1 にすると、`fader` を下げてもリバーブの量は変わらない（ミキサーのプリフェーダーの送り）。パンとサイドチェインは
    /// どちらでも掛けた後。
    SEND_PRE: u16 = 471 => ("send_pre", 0, 1, 0, Track),
    /// 続けて打つ音の鳴り始めを、音ごとに少し遅らせる量（%、`poly` 1 のとき。100 で最大 10ms）。
    /// 同じ間隔で同じ音を打ち続ける（ロール・連打）と、新しく打った音と鳴っている音の基音が毎回同じずれで
    /// 重なって打ち消し合い、上の倍音ばかりが残る。人が叩くと打つ時刻が数 ms ずつばらつくので、そうならない。
    /// `humanize`（和音の 2 音目から先の遅れ）と違い、1 音目を含む和音全体を同じだけ遅らせる。
    HUM_TIME: u16 = 472 => ("hum_time", 0, 100, 0, Track),
    /// 同じ鍵盤をもう一度打ったとき、まだ鳴っている同じ鍵盤の音を使い回す（1）か、ほかの音と同じく
    /// 空いている音から選ぶ（0、既定。`poly` 1 のとき）。物理モデルの弦（`@17`）では、鳴っている弦をもう一度
    /// 打つのと同じになる（振動に重ねて打つ）。ロール・連打で同時発音数（`poly_voices`）を使い切らなくなり、
    /// 古い音が途中で止まらない。ハンマーダルシマー・ピアノなど、1 つの鍵盤に 1 本の弦がある楽器の動き。
    POLY_RESTRIKE: u16 = 473 => ("poly_restrike", 0, 1, 0, Track),
    /// リードで鳴らす管と自由リード（`@26`、`source/reed.rs`）：作り（0 管とリード・1 自由リード）・管の形
    /// （0 円錐・1 円筒。管とリードだけ）・吹く圧・リードの硬さ・流れの乱れの音・圧と高さの揺らぎ・
    /// 管の損失やリードの部屋の暗さ。
    REED_MODE: u16 = 474 => ("reed_mode", 0, 1, 0, Track),
    REED_BORE: u16 = 475 => ("reed_bore", 0, 1, 0, Track),
    REED_PRESS: u16 = 476 => ("reed_press", 0, 100, 60, Track),
    REED_STIFF: u16 = 477 => ("reed_stiff", 0, 100, 50, Track),
    REED_BREATH: u16 = 478 => ("reed_breath", 0, 100, 10, Track),
    REED_WOBBLE: u16 = 479 => ("reed_wobble", 0, 100, 20, Track),
    REED_DARK: u16 = 480 => ("reed_dark", 0, 100, 50, Track),
    // 強弱（`v`）で明るさを変える量。音の作り方によらず同じ意味（中身は `shape/softness.rs`）
    VEL_TONE: u16 = 481 => ("vel_tone", 0, 100, 0, Track),
    /// 強弱（`v`）で音量を変える幅（%。100 = 1 段 1.5dB）。`v12` の音量は変えない（中身は `shared.rs` の `vel_gain`）。
    VEL_AMP: u16 = 482 => ("vel_amp", 0, 200, 100, Track),
    /// 音色全体の明るさ（100 でそのまま）。作り方ごとの値（フィルター・FM の深さ・倍音の傾き・弦の硬さ）を知らなくても、
    /// どの音色でも同じ向きに同じだけ変わる（中身は `shape/filter.rs` の `BrightShelf`）。
    TONE_BRIGHT: u16 = 483 => ("tone_bright", 0, 200, 100, Track),
    /// 鳴らした音が消えるまでの長さ（%。100 でそのまま、200 で 2 倍）。減衰と余韻の時間に掛ける。作り方ごとの
    /// 減衰（`decay`・`add_decay`・`str_decay`）のどれでも同じ意味（`shared.rs` の `tone_len`）。
    TONE_LEN: u16 = 484 => ("tone_len", 10, 400, 100, Track),
}

/// 部品がパラメータを読む口。読むだけで、配列の添字としては触れない。
///
/// 何のためにあるか：部品に 442 個の配列全体を渡すと、どの部品がどのパラメータを使うのかがコードを全部
/// 読まないと分からない。部品は読む番号を宣言し（値の組を作るなら [`PartParams`]、口を通して直に読むなら
/// [`ReadsParams`]）、この口を通して読む。開発のビルド（`debug_assertions`）では、宣言していない番号を読むと
/// パニックして知らせる（宣言の漏れに気づける）。本番のビルドでは調べず、配列を読むのと同じ速さ・同じ値になる。
#[derive(Clone, Copy)]
pub(in crate::synth::va::engine) struct ParamView<'a> {
    params: &'a [u32; param::COUNT],
    /// 読んでよい番号のビットの表（[`mask_of`]）。開発のビルドだけで持つ。
    #[cfg(debug_assertions)]
    mask: &'static [u64; MASK_WORDS],
}

// 読む宣言（`USES`・ビットの表・番号の変換）の本体はトラックのミキサー（`crate::mixer::param`）にあり、
// 音源の部品とエフェクトが同じ仕組みを使う。番号の広さはミキサーの `ID_SPACE` で、`va` の番号の数がそれを超えないことを確かめる。
#[cfg(debug_assertions)]
use crate::mixer::param::MASK_WORDS;
pub(crate) use crate::mixer::param::{id16, id8, ReadsParams};
const _: () = assert!(param::COUNT <= crate::mixer::param::ID_SPACE);

impl<'a> ParamView<'a> {
    /// 部品 `T` が宣言した番号だけを読める口を作る。
    #[inline(always)]
    pub(in crate::synth::va::engine) fn of<T: ReadsParams>(
        params: &'a [u32; param::COUNT],
    ) -> Self {
        ParamView {
            params,
            #[cfg(debug_assertions)]
            mask: const { &T::MASK },
        }
    }

    /// 同じ配列を、別の部品 `T` の口として読む（部品の中から、別の部品の読み方を呼ぶとき）。
    #[inline(always)]
    pub(in crate::synth::va::engine) fn view<T: ReadsParams>(self) -> ParamView<'a> {
        ParamView::of::<T>(self.params)
    }

    /// 同じ配列から、別の部品 `P` の値の組を読む。
    #[inline(always)]
    pub(in crate::synth::va::engine) fn part<P: PartParams>(self) -> P {
        P::read(self.view::<P>())
    }

    /// 番号 `i`（1 ページ目の `u8` も 2 ページ目の `u16` もそのまま渡せる）の値（`f32`）。
    #[inline(always)]
    pub(in crate::synth::va::engine) fn get(self, i: impl Into<usize>) -> f32 {
        self.raw(i) as f32
    }

    /// 0〜100 で書く番号 `i` の値を 0〜1 に（100 より大きい値は 1）。割合・深さのパラメータを読む部品が共有する。
    #[inline(always)]
    pub(in crate::synth::va::engine) fn unit(self, i: impl Into<usize>) -> f32 {
        self.raw(i).min(100) as f32 / 100.0
    }

    /// 番号 `i` の生の値（`%名前=値` で書いた整数）。
    #[inline(always)]
    pub(in crate::synth::va::engine) fn raw(self, i: impl Into<usize>) -> u32 {
        let i = i.into();
        #[cfg(debug_assertions)]
        assert!(
            self.mask[i / 64] & (1 << (i % 64)) != 0,
            "部品が宣言していないパラメータ `{}` を読んだ（部品の `USES` に足す）",
            PARAMS[i].name
        );
        self.params[i]
    }
}

/// 部品が読むパラメータの組。部品は配列全体ではなく、この型を受け取る。
///
/// 約束：
/// - `USES`（[`ReadsParams`]）に、`read` で読む番号を全部書く（重ねない）。開発のビルドでは [`ParamView`] が確かめる。
/// - `read` は値を読んで目盛りに直すだけで、状態を持たない・確保しない。読む間隔（サンプルごと・発音ごと）は
///   呼ぶ側が決め、整理の前と同じにする（時間で動かすパラメータ `%名前=値,音長` の音を変えないため）。
/// - 目盛りに直す式は、整理の前の式と同じ順に書く（浮動小数点の結果をビット単位で同じにする）。
pub(in crate::synth::va::engine) trait PartParams:
    ReadsParams + Sized
{
    /// パラメータを読んで組にする。
    fn read(p: ParamView<'_>) -> Self;
}

/// パラメータの配列から、部品 `P` の組を読む。
#[inline(always)]
pub(in crate::synth::va::engine) fn read_part<P: PartParams>(params: &[u32; param::COUNT]) -> P {
    P::read(ParamView::of::<P>(params))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// トラックのミキサーの番号（`crate::mixer::param`）は、`va` の番号と同じ番号・同じ名前（ミキサーの番号は `va` の番号を
    /// 正本にしている。ずれると、エフェクトが別のパラメータを読む）。
    #[test]
    fn mixer_params_match_va() {
        assert!(!crate::mixer::param::INFO.is_empty());
        for p in crate::mixer::param::INFO {
            let v = &PARAMS[p.id];
            assert_eq!(
                (v.name, v.min, v.max, v.default, v.scope == Scope::Synth),
                (p.name, p.min, p.max, p.default, p.synth),
                "番号 {}",
                p.id
            );
        }
    }

    /// 部品ごとの `USES`（部品を足したらここにも足す）。
    const PARTS: &[(&str, &[usize])] = &[
        ("UnisonParams", UnisonParams::USES),
        ("FmUnisonParams", FmUnisonParams::USES),
        ("FmPairParams", FmPairParams::USES),
        ("TableParams", TableParams::USES),
        ("FallParams", FallParams::USES),
        ("BrassUse", BrassUse::USES),
        ("BowUse", BowUse::USES),
        ("VoiceFilter", VoiceFilter::USES),
        ("AmpEnv", AmpEnv::USES),
        ("FilterEnv", FilterEnv::USES),
        ("GeneralEnv", GeneralEnv::USES),
        ("Osc2Layer", Osc2Layer::USES),
        ("NoiseLayer", NoiseLayer::USES),
        ("StringBank", StringBank::USES),
        ("TubeBank", TubeBank::USES),
        ("ReedBank", ReedBank::USES),
        ("Timpani", Timpani::USES),
        ("PulseWidth", PulseWidth::USES),
        ("BrassParams", BrassParams::USES),
        ("ModMatrix", ModMatrix::USES),
        ("SeqMods", SeqMods::USES),
        ("Additive", Additive::USES),
        ("Fmx", Fmx::USES),
        ("Ensemble", ensemble::Ensemble::USES),
        ("TrackFlow", TrackFlow::USES),
    ];

    /// 部品の口を通さずに、値を書くときにだけ使うパラメータ（読むのではなく、書いた値で状態を変える。
    /// `VaSynth::write_param`）。使われないパラメータを見つけるテストのためだけに数える。
    const WRITE_ONLY: &[usize] = &[id8(param::PEDAL)];

    /// どのパラメータも、どこかの部品（エンジンの部品・エフェクト・センド・チェーン）が読むと宣言している。
    /// 新しいパラメータを足して、どの部品の `USES` にも足し忘れたときに気づく（読むと宣言しないと、
    /// 開発のビルドで読んだときにパニックするので、ここで漏れが分かれば使っていないパラメータ）。
    #[test]
    fn every_parameter_is_read_by_some_part() {
        use crate::mixer::fx;
        let mut seen = [false; param::COUNT];
        let fx_lists: &[(&str, &[usize])] = fx::FX_USES;
        let others: &[(&str, &[usize])] = &[
            ("SendReads", <fx::send::SendReads as ReadsParams>::USES),
            ("FxChainReads", <fx::FxChainReads as ReadsParams>::USES),
            (
                "TrackMixerReads",
                <crate::mixer::TrackMixerReads as ReadsParams>::USES,
            ),
            ("WRITE_ONLY", WRITE_ONLY),
        ];
        for (_, uses) in PARTS.iter().chain(fx_lists).chain(others) {
            for &i in *uses {
                seen[i] = true;
            }
        }
        let missing: Vec<&str> = (0..param::COUNT)
            .filter(|&i| !seen[i])
            .map(|i| PARAMS[i].name)
            .collect();
        assert!(
            missing.is_empty(),
            "どの部品も読まないパラメータ: {missing:?}"
        );
    }

    #[test]
    fn uses_are_known_and_not_repeated() {
        for (name, uses) in PARTS {
            for (k, &i) in uses.iter().enumerate() {
                assert!(i < param::COUNT, "{name}: {i}");
                assert!(
                    !uses[..k].contains(&i),
                    "{name}: {} が 2 回",
                    PARAMS[i].name
                );
            }
        }
    }

    #[test]
    fn names_are_unique() {
        for (i, a) in PARAMS.iter().enumerate() {
            assert!(
                PARAMS[..i].iter().all(|b| b.name != a.name),
                "{} が 2 回",
                a.name
            );
        }
    }

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "宣言していないパラメータ")]
    fn reading_an_undeclared_parameter_panics() {
        struct Bad;
        impl ReadsParams for Bad {
            const USES: &'static [usize] = &[id8(param::CUTOFF)];
        }

        impl PartParams for Bad {
            fn read(p: ParamView<'_>) -> Self {
                let _ = p.get(param::RES);
                Bad
            }
        }
        let params = PARAMS.map(|p| p.default);
        let _: Bad = read_part(&params);
    }
}
