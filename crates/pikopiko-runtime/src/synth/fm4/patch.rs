//! `fm4` の音色（パッチ）：アルゴリズム・帰還と 4 つのオペレーターの値、内蔵の音色。
//!
//! 何のためにあるか：FM 音源の音色は「どのオペレーターがどれを変調するか（アルゴリズム）」と、オペレーター
//! ごとのエンベロープ・倍率・大きさで決まる。値の並びと範囲は FM 音源の一般的なもの（OPN 系）にそろえ、
//! 既存の資料・音色データ・作り方の知識をそのまま使えるようにする。
//!
//! アルゴリズム（`→` は変調、`+` は足す。最後に出るのがキャリア）：
//!
//! | 番号 | 結線 | キャリア |
//! | --- | --- | --- |
//! | 0 | 1→2→3→4 | 4 |
//! | 1 | (1+2)→3→4 | 4 |
//! | 2 | (1+(2→3))→4 | 4 |
//! | 3 | ((1→2)+3)→4 | 4 |
//! | 4 | (1→2)+(3→4) | 2・4 |
//! | 5 | 1→(2+3+4) | 2・3・4 |
//! | 6 | (1→2)+3+4 | 2・3・4 |
//! | 7 | 1+2+3+4 | 全部 |
//!
//! 帰還（FB）はオペレーター 1 だけが自分の前の 2 サンプルの出力で自分を変調する。

use super::op::{OpParams, FIELDS};

/// バイト列の先頭の値（アルゴリズム・帰還）の数。オペレーターの値はこの後に続く。
const HEAD: usize = crate::PATCH_HEAD_FIELDS.len();

/// 1 つの音色：アルゴリズム（0〜7）・帰還（0〜7、0 は帰還なし）・オペレーター 1〜4 の値。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Patch {
    pub alg: u8,
    pub fb: u8,
    pub ops: [OpParams; crate::PATCH_OPS],
}

impl Patch {
    /// 値を範囲（[`crate::PATCH_HEAD_FIELDS`]・[`crate::PATCH_OP_FIELDS`] の上限）に収める。
    pub fn clamped(self) -> Self {
        let [(_, alg_max), (_, fb_max)] = crate::PATCH_HEAD_FIELDS;
        Self {
            alg: self.alg.min(alg_max),
            fb: self.fb.min(fb_max),
            ops: self.ops.map(OpParams::clamped),
        }
    }

    /// バイト列（[`crate::PATCH_LEN`] バイト。並びは [`crate::PATCH_LEN`] を参照）から作る。短ければ `None`。
    /// 範囲の外の値は収める。
    pub fn from_bytes(b: &[u8]) -> Option<Self> {
        let b = b.get(..crate::PATCH_LEN)?;
        let (head, rest) = b.split_at(HEAD);
        let mut ops = [OpParams::ZERO; crate::PATCH_OPS];
        for (o, chunk) in ops.iter_mut().zip(rest.chunks_exact(FIELDS)) {
            let mut v = [0u8; FIELDS];
            v.copy_from_slice(chunk);
            *o = OpParams::from_array(v);
        }
        Some(
            Self {
                alg: head[0],
                fb: head[1],
                ops,
            }
            .clamped(),
        )
    }

    /// バイト列（[`Patch::from_bytes`] の逆）。
    pub fn to_bytes(&self) -> [u8; crate::PATCH_LEN] {
        let mut b = [0u8; crate::PATCH_LEN];
        b[0] = self.alg;
        b[1] = self.fb;
        for (chunk, o) in b[HEAD..].chunks_exact_mut(FIELDS).zip(self.ops) {
            chunk.copy_from_slice(&o.to_array());
        }
        b
    }

    /// オペレーター `i`（0〜3）がキャリア（音として出る）か。音量（`v`）はキャリアの大きさだけを変える。
    pub fn is_carrier(&self, i: usize) -> bool {
        carriers(self.alg) & (1 << i) != 0
    }
}

/// アルゴリズムのキャリアのビット（ビット i = オペレーター i + 1）。
pub(super) const fn carriers(alg: u8) -> u8 {
    match alg {
        0..=3 => 0b1000,
        4 => 0b1010,
        5 | 6 => 0b1110,
        _ => 0b1111,
    }
}

/// オペレーターの値を並びで書く（AR DR SR RR SL TL KS ML DT AM の順。FM 音源の音色表と同じ順）。
#[allow(clippy::too_many_arguments)]
pub(super) const fn op(
    ar: u8,
    dr: u8,
    sr: u8,
    rr: u8,
    sl: u8,
    tl: u8,
    ks: u8,
    ml: u8,
    dt: u8,
    am: u8,
) -> OpParams {
    OpParams::from_array([ar, dr, sr, rr, sl, tl, ks, ml, dt, am])
}

/// 内蔵の音色（`@0`〜`@7`）。音色の定義を書かなくても試せるように、よく使う種類を 1 つずつ置く。
/// 音色集（`@fm4/…`）の同じ名前の音色と同じ値（オペレーターの値の並びは AR DR SR RR SL TL KS ML DT AM）。
/// 種類ごとの目安（立ち上がり・伸び・余韻）は `report::tone` で測って合わせた。
pub const BUILTIN: [Patch; 8] = [
    // @0 サイン波（オペレーター 4 だけ）
    Patch {
        alg: 7,
        fb: 0,
        ops: [
            op(31, 0, 0, 15, 0, 127, 0, 1, 0, 0),
            op(31, 0, 0, 15, 0, 127, 0, 1, 0, 0),
            op(31, 0, 0, 15, 0, 127, 0, 1, 0, 0),
            op(31, 0, 0, 7, 0, 0, 0, 1, 0, 0),
        ],
    },
    // @1 エレクトリックピアノ（高い倍率の 1→2 が打鍵の硬さ、3→4 が胴。どちらも早く減衰する）
    Patch {
        alg: 4,
        fb: 0,
        ops: [
            op(31, 14, 0, 8, 15, 30, 2, 14, 0, 0),
            op(31, 11, 4, 7, 7, 0, 1, 1, 0, 0),
            op(31, 12, 0, 7, 15, 24, 1, 1, 3, 0),
            op(31, 10, 4, 7, 7, 6, 1, 1, 7, 0),
        ],
    },
    // @2 ベース（直列と帰還で倍音を作り、モジュレーターが早く下がって「ブン」と鳴る）
    Patch {
        alg: 0,
        fb: 5,
        ops: [
            op(31, 14, 0, 10, 8, 30, 1, 1, 0, 0),
            op(31, 16, 0, 10, 6, 38, 1, 1, 0, 0),
            op(31, 11, 0, 10, 4, 26, 1, 1, 0, 0),
            op(31, 8, 5, 10, 3, 0, 1, 1, 0, 0),
        ],
    },
    // @3 ブラス（キャリアの遅めのアタックでふくらみ、帰還で鋭さを出す）
    Patch {
        alg: 4,
        fb: 6,
        ops: [
            op(9, 4, 0, 7, 3, 24, 0, 1, 0, 0),
            op(13, 3, 1, 7, 1, 0, 0, 1, 0, 0),
            op(8, 4, 0, 7, 3, 28, 0, 1, 3, 0),
            op(13, 3, 1, 7, 1, 4, 0, 1, 7, 0),
        ],
    },
    // @4 ベル（整数でない倍率の比で金属的に響き、減衰する）
    Patch {
        alg: 4,
        fb: 0,
        ops: [
            op(31, 8, 4, 6, 15, 28, 1, 7, 0, 0),
            op(31, 10, 4, 6, 15, 0, 1, 2, 0, 0),
            op(31, 10, 5, 6, 15, 34, 1, 13, 3, 0),
            op(31, 10, 4, 6, 15, 8, 1, 4, 7, 0),
        ],
    },
    // @5 オルガン（4 つのキャリアを 0.5・1・2・3 倍に並べる）
    Patch {
        alg: 7,
        fb: 0,
        ops: [
            op(31, 0, 0, 6, 0, 8, 0, 0, 0, 0),
            op(31, 0, 0, 6, 0, 4, 0, 1, 0, 0),
            op(31, 0, 0, 6, 0, 8, 0, 2, 0, 0),
            op(31, 0, 0, 6, 0, 12, 0, 3, 0, 0),
        ],
    },
    // @6 ストリングス（ゆっくりのアタック、左右のデチューンで広がり）
    Patch {
        alg: 4,
        fb: 3,
        ops: [
            op(9, 0, 0, 6, 0, 30, 0, 1, 3, 0),
            op(10, 1, 0, 6, 1, 4, 0, 1, 3, 0),
            op(9, 0, 0, 6, 0, 30, 0, 1, 7, 0),
            op(10, 1, 0, 6, 1, 4, 0, 1, 7, 0),
        ],
    },
    // @7 リード（帰還でのこぎり波に近い音。帰還 7 は雑音が多く音割れのように聞こえるので 6）
    Patch {
        alg: 4,
        fb: 6,
        ops: [
            op(31, 0, 0, 6, 0, 18, 0, 1, 0, 0),
            op(31, 2, 0, 6, 1, 2, 0, 1, 0, 0),
            op(31, 0, 0, 6, 0, 26, 0, 2, 3, 0),
            op(31, 2, 0, 6, 1, 8, 0, 1, 3, 0),
        ],
    },
];
