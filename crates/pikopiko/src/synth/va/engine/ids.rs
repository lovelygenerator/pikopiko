//! `va` の音色の番号（`@n`）とパラメータの番号。
//!
//! 番号は MML のパラメータの並び（`%名前`）と、`Channel::params` の添字、イベント列の中身が
//! 共有する約束なので、**新しいものは必ず末尾に足し、既存の番号は変えない**（ほかの部品は
//! `engine::param`・`engine::tone` として使う。出し直しは `engine/mod.rs`）。

/// 音色の番号(`@n`)。
pub mod tone {
    pub const SAW: u8 = 0;
    pub const SUPERSAW: u8 = 1;
    pub const SQUARE: u8 = 2;
    pub const SINE: u8 = 3;
    pub const NOISE: u8 = 4;
    pub const KICK: u8 = 5;
    pub const CLAP: u8 = 6;
    pub const HAT: u8 = 7;
    pub const SNARE: u8 = 8;
    pub const TOM: u8 = 9;
    pub const CYMBAL: u8 = 10;
    pub const KICK808: u8 = 11;
    /// 2 オペレーターの FM（ベル・オルゴール・マレットなど）。
    pub const FM: u8 = 12;
    /// ウェーブテーブル（表の種類 `wt`、表の中の位置 `wt_pos`、位相のゆがみ `wt_warp`。
    /// `voices`・`detune`・`width` でスーパーソウと同じく重ねられる）。
    pub const WAVETABLE: u8 = 13;
    /// サンプラー：登録した録音を音符の高さで鳴らす（[`super::super::VaSynth::set_sample`]）。
    pub const SAMPLER: u8 = 14;
    /// 多オペレーターの FM（2〜3 本、アルゴリズムで接続。オペレーターごとに比・深さ・減衰を持つ）。
    pub const FMX: u8 = 15;
    /// 加算合成（サイン波を最大 32 本、倍音の次数・音量の傾き・減衰の傾き・非調和性などの曲線で決める。ピアノなど）。
    pub const ADD: u8 = 16;
}

/// パラメータの番号(`VA.params` の添字と同じ順)。
pub mod param {
    pub const CUTOFF: u8 = 0;
    pub const RES: u8 = 1;
    pub const FENV: u8 = 2;
    pub const FDECAY: u8 = 3;
    pub const ATTACK: u8 = 4;
    pub const DECAY: u8 = 5;
    pub const SUSTAIN: u8 = 6;
    pub const RELEASE: u8 = 7;
    pub const DETUNE: u8 = 8;
    pub const WIDTH: u8 = 9;
    pub const PAN: u8 = 10;
    pub const GAIN: u8 = 11;
    pub const DUCK: u8 = 12;
    pub const REV: u8 = 13;
    pub const DLY: u8 = 14;
    pub const DRIVE: u8 = 15;
    pub const SUB: u8 = 16;
    pub const FTYPE: u8 = 17;
    pub const FSLOPE: u8 = 18;
    pub const HPF: u8 = 19;
    pub const PW: u8 = 20;
    pub const LFO_WAVE: u8 = 21;
    pub const LFO_RATE: u8 = 22;
    pub const LFO_SYNC: u8 = 23;
    pub const LFO_DEPTH: u8 = 24;
    pub const LFO_DEST: u8 = 25;
    pub const LFO_KEY: u8 = 26;
    pub const VOICES: u8 = 27;
    pub const OSC2: u8 = 28;
    pub const OSC2_OCT: u8 = 29;
    pub const OSC2_FINE: u8 = 30;
    pub const OSC2_MIX: u8 = 31;
    pub const CHO: u8 = 32;
    /// ここから下は音源全体のパラメータ。
    pub const DUCK_RELEASE: u8 = 33;
    pub const DLY_STEPS: u8 = 34;
    pub const DLY_FB: u8 = 35;
    pub const REV_SIZE: u8 = 36;
    pub const MASTER: u8 = 37;
    pub const BASS_BOOST: u8 = 38;
    pub const SAT: u8 = 39;
    pub const CHO_RATE: u8 = 40;
    pub const CHO_DEPTH: u8 = 41;
    pub const REV_PRE: u8 = 42;
    pub const REV_DAMP: u8 = 43;
    pub const DLY_TONE: u8 = 44;
    pub const DLY_LOWCUT: u8 = 45;
    pub const DUCK_ATTACK: u8 = 46;
    /// ここから下は後から足したもの。トラック単位と音源全体が混ざる（番号を変えないため、
    /// どちらかは `PARAMS` の `scope` で決める）。
    pub const SHIMMER: u8 = 47;
    pub const PHASER: u8 = 48;
    pub const PH_RATE: u8 = 49;
    pub const PH_FB: u8 = 50;
    pub const FLANGER: u8 = 51;
    pub const FL_RATE: u8 = 52;
    pub const FL_FB: u8 = 53;
    pub const CRUSH_BITS: u8 = 54;
    pub const CRUSH_RATE: u8 = 55;
    pub const COMP: u8 = 56;
    pub const COMP_ATTACK: u8 = 57;
    pub const COMP_RELEASE: u8 = 58;
    pub const EQ_FREQ: u8 = 59;
    pub const EQ_GAIN: u8 = 60;
    pub const EQ_Q: u8 = 61;
    /// 2 つ目の LFO（`lfo_*` と同じ意味）。
    pub const LFO2_WAVE: u8 = 62;
    pub const LFO2_RATE: u8 = 63;
    pub const LFO2_SYNC: u8 = 64;
    pub const LFO2_DEPTH: u8 = 65;
    pub const LFO2_DEST: u8 = 66;
    pub const LFO2_KEY: u8 = 67;
    /// 音程のエンベロープ（出だしの高さのずれと、戻る速さ）。
    pub const PENV: u8 = 68;
    pub const PDECAY: u8 = 69;
    /// FM（`@12`）：変調の周波数の比・深さ・出だしで足す深さとその減り方・変調の帰還。
    pub const FM_RATIO: u8 = 70;
    pub const FM_INDEX: u8 = 71;
    pub const FM_ENV: u8 = 72;
    pub const FM_DECAY: u8 = 73;
    pub const FM_FB: u8 = 74;
    /// フォルマント（母音）のフィルター：かかり具合・母音・高さのずらし。
    pub const FORMANT: u8 = 75;
    pub const VOWEL: u8 = 76;
    pub const FORMANT_SHIFT: u8 = 77;
    /// 弦楽器の胴の共鳴：かかり具合と、共鳴の高さのずらし（楽器の大きさ）。
    pub const BODY: u8 = 78;
    pub const BODY_SHIFT: u8 = 79;
    /// 弓のノイズ：鳴っている間のこすれる音と、弾き始めのざらつき。
    pub const BOW: u8 = 80;
    pub const SCRATCH: u8 = 81;
    /// LFO を新しい音の頭から少しずつ深くする時間（1 つ目・2 つ目）。
    pub const LFO_FADE: u8 = 82;
    pub const LFO2_FADE: u8 = 83;
    /// ポリフォニック（和音の音ごとに音量のエンベロープ・フィルターを持つ）と、音ごとのばらつき。
    pub const POLY: u8 = 84;
    pub const HUMANIZE: u8 = 85;
    /// 強弱でフィルターの開きを変える量（`v` が小さいほど閉じる。`v15` では変えない）。
    pub const VEL_CUTOFF: u8 = 86;
    /// EQ の 1 バンド目の種類（0 = なし、1 = 山型、2 = 低音シェルフ、3 = 高音シェルフ、
    /// 4 = ローパス、5 = ハイパス、6 = ノッチ）と、歪み（`tdrive`）の前に置くか（1 = 前）。
    /// 1 バンド目の周波数・量・Q は `eq_freq`・`eq_gain`・`eq_q`。種類が 0 でも `eq_gain` が 24 以外なら
    /// 山型として働く（2 バンドに広げる前の曲と同じ音）。
    pub const EQ_TYPE: u8 = 87;
    pub const EQ_PRE: u8 = 88;
    /// EQ の 2〜4 バンド目（種類・周波数・量・Q・歪みの前か）。単位は 1 バンド目と同じ。
    pub const EQ2_TYPE: u8 = 89;
    pub const EQ2_FREQ: u8 = 90;
    pub const EQ2_GAIN: u8 = 91;
    pub const EQ2_Q: u8 = 92;
    pub const EQ2_PRE: u8 = 93;
    pub const EQ3_TYPE: u8 = 94;
    pub const EQ3_FREQ: u8 = 95;
    pub const EQ3_GAIN: u8 = 96;
    pub const EQ3_Q: u8 = 97;
    pub const EQ3_PRE: u8 = 98;
    pub const EQ4_TYPE: u8 = 99;
    pub const EQ4_FREQ: u8 = 100;
    pub const EQ4_GAIN: u8 = 101;
    pub const EQ4_Q: u8 = 102;
    pub const EQ4_PRE: u8 = 103;
    /// トラック単位の歪み（0 = なし。和音や重なった音が混ざってから歪む）と、その種類。
    /// 種類は 0 = 柔らかい（`tanh`）、1 = 硬い、2 = 真空管風（非対称）、3 = ファズ。
    pub const TDRIVE: u8 = 104;
    pub const TDRIVE_TYPE: u8 = 105;
    /// 1 音ずつの歪み（`drive`）の種類（`tdrive_type` と同じ値）。
    pub const DRIVE_TYPE: u8 = 106;
    /// トラック単位の歪みを 2 倍のレートで計算して、折り返しノイズを減らすか（1 = する）。
    pub const TDRIVE_OS: u8 = 107;
    /// トラックのエフェクトの順番（小さいほど先。同じ値なら既定の順）。既定値は今の順
    /// （歪み 1 → ビットクラッシャー 2 → EQ の後のバンド 3 → コンプ 4 → フェイザー 5 →
    /// フランジャー 6）。EQ の歪みの前のバンドは、いつも歪みの直前に付いて動く。
    pub const ORD_TDRIVE: u8 = 108;
    pub const ORD_CRUSH: u8 = 109;
    pub const ORD_EQ: u8 = 110;
    pub const ORD_COMP: u8 = 111;
    pub const ORD_PHASER: u8 = 112;
    pub const ORD_FLANGER: u8 = 113;
    /// 表情（0〜100、既定 100 = 変えない）。音量・フィルターの開き・弓のノイズを 1 つで動かす
    /// （弓の圧力と速さ、息の強さ）。`v` と違い、音符をまたいで `%expr=値,音長` でなめらかに動かす。
    pub const EXPR: u8 = 114;
    /// グラニュラー（トラックごとのインサート）のかかり具合（0 = なし、100 = 粒の音だけ）。
    pub const GRAIN: u8 = 115;
    /// グラニュラーの形（どれもトラック単位。意味と単位は `fx::granular` と取扱説明書）：
    /// 粒の長さ・出す速さ・拍に合わせる・読む位置とばらつき・高さとばらつき・逆再生・左右・凍結・
    /// 音の高さに合わせる・並ぶ位置・重なる数で出す・コード（種類・音域・選び方）・粒の音量の形
    /// （立ち上がり・消え際・曲がり具合）・タイミングと音量のばらつき・位相合わせ。
    pub const GR_SIZE: u8 = 116;
    pub const GR_DENSITY: u8 = 117;
    pub const GR_SYNC: u8 = 118;
    pub const GR_POS: u8 = 119;
    pub const GR_SPREAD: u8 = 120;
    pub const GR_PITCH: u8 = 121;
    pub const GR_JITTER: u8 = 122;
    pub const GR_REV: u8 = 123;
    pub const GR_WIDTH: u8 = 124;
    pub const GR_FREEZE: u8 = 125;
    pub const GR_TRACK: u8 = 126;
    pub const ORD_GRAIN: u8 = 127;
    pub const GR_COUNT: u8 = 128;
    pub const GR_CHORD: u8 = 129;
    pub const GR_CRANGE: u8 = 130;
    pub const GR_STRUM: u8 = 131;
    pub const GR_ATK: u8 = 132;
    pub const GR_DCY: u8 = 133;
    pub const GR_CURVE: u8 = 134;
    pub const GR_TJIT: u8 = 135;
    pub const GR_LJIT: u8 = 136;
    pub const GR_ALIGN: u8 = 137;
    /// ハーモナイザー（トラックごとのインサート。意味と単位は `fx::harmonizer` と取扱説明書）：
    /// 重ねる量（0 = なし）・ずらし方（0 = 半音の固定、1 = スケール追従）・1 声目と 2 声目のずれ
    /// （24 が 0）・スケールの主音と種類・声のデチューン（セント）・左右の広がり・並ぶ位置。
    pub const HARM: u8 = 138;
    pub const HARM_MODE: u8 = 139;
    pub const HARM_INT: u8 = 140;
    pub const HARM_INT2: u8 = 141;
    pub const HARM_KEY: u8 = 142;
    pub const HARM_SCALE: u8 = 143;
    pub const HARM_DET: u8 = 144;
    pub const HARM_WIDTH: u8 = 145;
    pub const ORD_HARM: u8 = 146;
    /// マルチバンドコンプ（意味と単位は `fx::mbc` と取扱説明書）。トラック用：強さ（0 = なし）・
    /// 下の分け目（Hz）・上の分け目（Hz）・動きの速さ・並ぶ位置。マスター用（音源全体）：強さ・
    /// 下の分け目・上の分け目。
    pub const MBC: u8 = 147;
    pub const MBC_LOW: u8 = 148;
    pub const MBC_HIGH: u8 = 149;
    pub const MBC_SPEED: u8 = 150;
    pub const ORD_MBC: u8 = 151;
    pub const MST_MBC: u8 = 152;
    pub const MST_MBC_LOW: u8 = 153;
    pub const MST_MBC_HIGH: u8 = 154;
    /// ウェーブテーブル（音色 `@13`）：表の種類（0〜7）・表の中の位置（0〜100）・位相のゆがみ（0〜100）。
    pub const WT: u8 = 155;
    pub const WT_POS: u8 = 156;
    pub const WT_WARP: u8 = 157;
    /// FM のユニゾン：声の数（1〜4）・声のずらし（0〜100）・ゆっくりした音程の揺れ（0〜100）。
    pub const FM_UNI: u8 = 158;
    pub const FM_DET: u8 = 159;
    pub const FM_DRIFT: u8 = 160;
    /// 出力の送り先のトラック（0 = 全体へ直接、1〜32 = そのトラックのエフェクトを通してから全体へ）。
    pub const BUS: u8 = 161;
    /// サンプラー（`@14`）：録音のスロット（0〜7）・繰り返し（0 / 1）・開始位置（0〜100%）。
    pub const SMP: u8 = 162;
    pub const SMP_LOOP: u8 = 163;
    pub const SMP_START: u8 = 164;
    /// 逆再生リバーブ（`#synth va rrev_lead=…` で先読みを入れた曲だけで効く。`fx` ではなく `rrev`）：
    /// 量（0 = なし）・膨らみの長さ（ミリ秒）。
    pub const RREV: u8 = 165;
    pub const RREV_LEN: u8 = 166;
    /// 多オペレーター FM（`@15`）：オペレーターの本数（2〜6）・つなぎ方（アルゴリズム）の番号・帰還（0〜100）。
    pub const FMX_OPS: u8 = 167;
    pub const FMX_ALGO: u8 = 168;
    pub const FMX_FB: u8 = 169;
    /// オペレーターごとのパラメータの先頭の番号と、1 本あたりの数。`fmx1_ratio` が 170、`fmx2_ratio` が 175…。
    pub const FMX_OP_BASE: u8 = 170;
    pub const FMX_OP_PARAMS: u8 = 5;
    /// オペレーター 1 本分の中の並び：周波数の比（×100）・音量または変調の深さ・出だしで足す量・その減衰の速さ・音程のずれ。
    /// テープ風の揺れと飽和（`fx::tape`）：全体の量（0 = なし）・ワウ・フラッター・飽和・高域の丸めの倍率
    /// （100 が標準）・並ぶ位置。テープストップ（`fx::tstop`）：止まり具合・並ぶ位置。
    /// マスターのクラックル（`fx::crackle`）：粒の多さ・粒の大きさ・大きい粒の割合。
    pub const TAPE: u8 = 200;
    pub const TAPE_WOW: u8 = 201;
    pub const TAPE_FLUTTER: u8 = 202;
    pub const TAPE_SAT: u8 = 203;
    pub const TAPE_TONE: u8 = 204;
    pub const ORD_TAPE: u8 = 205;
    pub const TSTOP: u8 = 206;
    pub const ORD_TSTOP: u8 = 207;
    pub const MST_CRK: u8 = 208;
    pub const MST_CRK_LVL: u8 = 209;
    pub const MST_CRK_BIG: u8 = 210;
    /// ロータリー（`fx::rotary`）：混ぜ具合・回転の速さ（0 遅い〜100 速い）・ホーンとドラムの割合・並ぶ位置。
    pub const ROT: u8 = 211;
    pub const ROT_SPEED: u8 = 212;
    pub const ROT_HORN: u8 = 213;
    pub const ORD_ROT: u8 = 214;
    /// トランジェントシェイパー（`fx::transient`）：アタック・サステイン（どちらも 100 で何もしない）・並ぶ位置。
    pub const TS_ATK: u8 = 215;
    pub const TS_SUS: u8 = 216;
    pub const ORD_TS: u8 = 217;
    /// ウェーブフォルダー（`fx::fold`）：折り返しの強さ・非対称・並ぶ位置。
    pub const FOLD: u8 = 218;
    pub const FOLD_SYM: u8 = 219;
    pub const ORD_FOLD: u8 = 220;
    /// コムフィルター（`fx::comb`）：混ぜ具合・帰還・帰還を逆相に・音の高さに合わせる・固定の周波数・並ぶ位置。
    pub const COMB: u8 = 221;
    pub const COMB_FB: u8 = 222;
    pub const COMB_NEG: u8 = 223;
    pub const COMB_TRACK: u8 = 224;
    pub const COMB_HZ: u8 = 225;
    pub const ORD_COMB: u8 = 226;
    pub const FMX_RATIO: u8 = 0;
    pub const FMX_LEVEL: u8 = 1;
    pub const FMX_ENV: u8 = 2;
    pub const FMX_DECAY: u8 = 3;
    pub const FMX_DET: u8 = 4;
    /// 0〜32 はトラック単位のパラメータ（最初からある分）。
    pub const TRACK_COUNT: usize = 33;
    /// パラメータの総数。
    pub const MUTE: u8 = 227;
    pub const MUTE_VEL: u8 = 228;
    pub const NHARM: u8 = 229;
    pub const NHARM_MIX: u8 = 230;
    pub const FBK: u8 = 231;
    pub const FBK_TIME: u8 = 232;
    pub const GR_SRC: u8 = 233;
    pub const GR_VOICES: u8 = 234;
    /// 加算合成（`@16`）：倍音の数（1〜32）・音量の傾き（dB/オクターブ）・基本の減衰の長さ（0.1 秒単位）・
    /// 高い倍音ほど速く消える度合い（50 が 1/n）・倍音のずれ（非調和性）・ハンマーの打つ位置（弦の長さの %）・
    /// 二段減衰の余韻の割合・音域ごとの減衰の変化（100 で 1 オクターブ上がるごとに半分の長さ）。
    pub const ADD_N: u8 = 235;
    pub const ADD_TILT: u8 = 236;
    pub const ADD_DECAY: u8 = 237;
    pub const ADD_DTILT: u8 = 238;
    pub const ADD_INH: u8 = 239;
    pub const ADD_HAMMER: u8 = 240;
    pub const ADD_AFTER: u8 = 241;
    pub const ADD_KEY: u8 = 242;
    /// 加算合成（`@16`）の基音の持ち上げ（dB）。傾きで高い倍音を落としても、基音だけは強いまま残す。
    pub const ADD_FUND: u8 = 243;
    pub const ADD_THUMP: u8 = 244;
    pub const ADD_THUMP_HZ: u8 = 245;
    pub const ADD_EVEN: u8 = 246;
    pub const ADD_VEL: u8 = 247;
    pub const ADD_THUMP_VAR: u8 = 248;
    pub const ADD_CLICK: u8 = 249;
    pub const ADD_BODY: u8 = 250;
    pub const ADD_BEAT: u8 = 251;
    pub const ADD_STRIKE: u8 = 252;
    pub const ADD_LEV: u8 = 253;
    pub const REV_LOW: u8 = 254;
    pub const PEDAL: u8 = 255;
    // 256 番以降は 2 ページ目（`Synth::set_param_hi`）。番号は `u16`
    pub const POLY_NORM: u16 = 256;
    pub const RESO: u16 = 257;
    pub const RESO_DECAY: u16 = 258;
    pub const ADD_TILT_KEY: u16 = 259;
    pub const ADD_INH_KEY: u16 = 260;
    /// モジュレーションのスロット 1〜4（`mod1_*`〜`mod4_*`）。ソース（0 = なし）・行き先（`lfo_dest` と同じ表）・
    /// 深さ（100 が 0、0 で -100%、200 で +100%）の 3 つ組。
    pub const MOD1_SRC: u16 = 261;
    pub const MOD1_DST: u16 = 262;
    pub const MOD1_AMT: u16 = 263;
    pub const MOD2_SRC: u16 = 264;
    pub const MOD2_DST: u16 = 265;
    pub const MOD2_AMT: u16 = 266;
    pub const MOD3_SRC: u16 = 267;
    pub const MOD3_DST: u16 = 268;
    pub const MOD3_AMT: u16 = 269;
    pub const MOD4_SRC: u16 = 270;
    pub const MOD4_DST: u16 = 271;
    pub const MOD4_AMT: u16 = 272;
    /// フィルターのエンベロープの立ち上がり（10ms 単位、0 で即座）・保持（%）・余韻（10ms 単位、
    /// 0 で離しても `fdecay` のまま減衰を続ける）。どれも 0 なら以前と同じ形（新しい音で開き、`fdecay` で閉じる）。
    pub const FATTACK: u16 = 273;
    pub const FSUSTAIN: u16 = 274;
    pub const FRELEASE: u16 = 275;
    /// 汎用のエンベロープ 1・2（`menv1_*`・`menv2_*`）の立ち上がり・減衰・保持・余韻。行き先は持たず、
    /// モジュレーションのスロットのソース 9・10 として使う。
    pub const MENV1_ATTACK: u16 = 276;
    pub const MENV1_DECAY: u16 = 277;
    pub const MENV1_SUSTAIN: u16 = 278;
    pub const MENV1_RELEASE: u16 = 279;
    pub const MENV2_ATTACK: u16 = 280;
    pub const MENV2_DECAY: u16 = 281;
    pub const MENV2_SUSTAIN: u16 = 282;
    pub const MENV2_RELEASE: u16 = 283;
    /// 2 つ目の発振器の拡張。ハードシンク（`sync` 1 で有効、`sync_pitch` は同期したときの高さの上げ幅・半音）、
    /// リングモジュレーション（`ring`、%）、ユニゾン（`osc2_voices`・`osc2_det`）、ノイズの層（`noise`・`noise_tone`）。
    /// どれも既定値では今までと同じ音。
    pub const SYNC: u16 = 284;
    pub const SYNC_PITCH: u16 = 285;
    pub const RING: u16 = 286;
    pub const OSC2_VOICES: u16 = 287;
    pub const OSC2_DET: u16 = 288;
    pub const NOISE_AMT: u16 = 289;
    pub const NOISE_TONE: u16 = 290;
    /// ディレイの拡張。`dly_mode`（0 = ピンポン、1 = 左右が独立、2 = テープ）、右の間隔 `dly_steps_r`（0 = 左と同じ）、
    /// 拍の割り方 `dly_feel`（0 = そのまま、1 = 付点、2 = 3 連）、テープの揺れ `dly_wow` と帰還の歪み `dly_sat`。
    /// すべて既定値では今までと同じ音。
    pub const DLY_MODE: u16 = 291;
    pub const DLY_STEPS_R: u16 = 292;
    pub const DLY_FEEL: u16 = 293;
    pub const DLY_WOW: u16 = 294;
    pub const DLY_SAT: u16 = 295;
    /// リバーブの種類。`rev_type`（0 = ルーム、1 = プレート、2 = ゲート、3 = リバース、4 = ホール）と、
    /// ゲートの長さ・リバースの区間を決める `rev_len`（10ms 単位）。どちらも既定値では今までと同じ音。
    pub const REV_TYPE: u16 = 296;
    pub const REV_LEN: u16 = 297;
    /// フィルターの拡張。`fmode`（0 = 状態変数、1 = ラダー）、入力の歪み `fdrive`、2 つ目のフィルター
    /// （`f2` 0 = なし・1 = 直列・2 = 並列、`f2_type`、`f2_cut` = 1 つ目との差で 64 が同じ）。
    /// どれも既定値では今までと同じ音。
    pub const FMODE: u16 = 298;
    pub const FDRIVE: u16 = 299;
    pub const F2: u16 = 300;
    pub const F2_TYPE: u16 = 301;
    pub const F2_CUT: u16 = 302;
    /// ステップ変調（スロットのソース 11）と多段エンベロープ（ソース 12）。
    /// `step_n`・`step_rate`・`step_glide` と `stp1`〜`stp16`（連番）、`mseg_l1`〜`l4`・`mseg_t1`〜`t4`（連番）・`mseg_loop`。
    pub const STEP_N: u16 = 303;
    pub const STEP_RATE: u16 = 304;
    pub const STEP_GLIDE: u16 = 305;
    pub const STP1: u16 = 306;
    pub const MSEG_L1: u16 = 322;
    pub const MSEG_T1: u16 = 326;
    pub const MSEG_LOOP: u16 = 330;
    /// ノイズゲート・ディエッサー・エキサイター・ステレオイメージャー・周波数シフター（トラックのエフェクト）。
    /// どれも 0 や 100 など「何もしない」値が既定で、並ぶ位置（`ord_*`）は 0〜9。
    pub const GATE_TH: u16 = 331;
    pub const GATE_REL: u16 = 332;
    pub const ORD_GATE: u16 = 333;
    pub const DEESS: u16 = 334;
    pub const DEESS_FREQ: u16 = 335;
    pub const DEESS_TH: u16 = 336;
    pub const ORD_DEESS: u16 = 337;
    pub const EXC: u16 = 338;
    pub const EXC_FREQ: u16 = 339;
    pub const ORD_EXC: u16 = 340;
    pub const IMG: u16 = 341;
    pub const IMG_MONO: u16 = 342;
    pub const ORD_IMG: u16 = 343;
    pub const FSHIFT: u16 = 344;
    pub const FSHIFT_MIX: u16 = 345;
    pub const ORD_FSHIFT: u16 = 346;
    /// スタッター（`fx::stutter`）：繰り返す音長の分母（0 で何もしない）・鳴らす割合・並ぶ位置。
    pub const STUT: u16 = 347;
    pub const STUT_GATE: u16 = 348;
    pub const ORD_STUT: u16 = 349;
    /// サンプラーの終了位置（%、100 で最後まで）。`smp_start` と合わせて録音の一区間（スライス）だけを鳴らす。
    pub const SMP_END: u16 = 350;
    pub const GATE_HOLD: u16 = 351;
    pub const STEP_KEY: u16 = 352;
    pub const FSHIFT_FB: u16 = 353;
    pub const STUT_DOT: u16 = 354;
    pub const COUNT: usize = 355;
}
