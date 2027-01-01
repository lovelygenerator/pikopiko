//! 効果音のパラメータ（sfxr 系）と、カテゴリのプリセット、テキストとの相互変換。
//!
//! パラメータはすべて整数で、MML の `%名前=値` と同じ名前・同じ値を使う。
//! 符号つきの量（掃引など）は 100 を 0 とした 0〜200 で表す。

use core::fmt;

/// パラメータの説明。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct ParamDef {
    /// `%` の後ろに書く名前。
    pub name: &'static str,
    pub min: u16,
    pub max: u16,
}

/// パラメータの番号（[`PARAMS`] の添字。MML の `%` パラメータの番号と同じ）。
pub mod id {
    pub const WAVE: usize = 0;
    pub const FREQ: usize = 1;
    pub const SLIDE: usize = 2;
    pub const DSLIDE: usize = 3;
    pub const MIN_FREQ: usize = 4;
    pub const VIB_DEPTH: usize = 5;
    pub const VIB_SPEED: usize = 6;
    pub const ARP: usize = 7;
    pub const ARP_TIME: usize = 8;
    pub const ATTACK: usize = 9;
    pub const SUSTAIN: usize = 10;
    pub const PUNCH: usize = 11;
    pub const DECAY: usize = 12;
    pub const DUTY: usize = 13;
    pub const DUTY_SWEEP: usize = 14;
    pub const REPEAT: usize = 15;
    pub const LPF: usize = 16;
    pub const LPF_SWEEP: usize = 17;
    pub const LPF_RES: usize = 18;
    pub const HPF: usize = 19;
    pub const HPF_SWEEP: usize = 20;
    pub const FLANGE: usize = 21;
    pub const FLANGE_SWEEP: usize = 22;
    pub const VOL: usize = 23;
    pub const PAN: usize = 24;
    /// `%alias`：1 で、発振器を 4 倍の細かさで計算して平均するのをやめ、前の音（サンプルの時点で
    /// 拾うだけ。高い音で折り返しのざらつきが出る）にする。
    pub const ALIAS: usize = 25;
    /// パラメータの数。
    pub const COUNT: usize = 26;
}

/// 波形（`%wave` の値）。
pub mod wave {
    pub const SQUARE: u16 = 0;
    pub const SAW: u16 = 1;
    pub const SINE: u16 = 2;
    pub const NOISE: u16 = 3;
    pub const TRIANGLE: u16 = 4;
}

/// 符号つきの量の 0 の位置（`slide` など、0〜200 の真ん中）。
pub const CENTER: u16 = 100;

const fn d(name: &'static str, min: u16, max: u16) -> ParamDef {
    ParamDef { name, min, max }
}

/// すべてのパラメータ（[`id`] の順）。
pub const PARAMS: [ParamDef; id::COUNT] = [
    d("wave", 0, 4),
    d("freq", 0, 127),
    d("slide", 0, 200),
    d("dslide", 0, 200),
    d("min_freq", 0, 127),
    d("vib_depth", 0, 100),
    d("vib_speed", 0, 100),
    d("arp", 0, 96),
    d("arp_time", 0, 255),
    d("attack", 0, 300),
    d("sustain", 0, 300),
    d("punch", 0, 100),
    d("decay", 1, 300),
    d("duty", 1, 99),
    d("duty_sweep", 0, 200),
    d("repeat", 0, 255),
    d("lpf", 0, 100),
    d("lpf_sweep", 0, 200),
    d("lpf_res", 0, 100),
    d("hpf", 0, 100),
    d("hpf_sweep", 0, 200),
    d("flange", 0, 100),
    d("flange_sweep", 0, 200),
    d("vol", 0, 100),
    d("pan", 0, 16),
    d("alias", 0, 1),
];

/// 名前でパラメータの番号を探す。
pub fn param_index(name: &str) -> Option<usize> {
    PARAMS.iter().position(|p| p.name == name)
}

/// 効果音のカテゴリ。MML の音色番号 `@n` と同じ順。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Category {
    /// コイン・アイテムを取る音。
    Coin = 0,
    /// レーザー・弾を撃つ音。
    Laser = 1,
    /// 爆発。
    Explosion = 2,
    /// パワーアップ。
    Powerup = 3,
    /// ダメージ・当たった音。
    Hit = 4,
    /// ジャンプ。
    Jump = 5,
    /// 選択音（メニューのカーソルなど）。
    Select = 6,
    /// 素の音（矩形波を短く鳴らすだけ。自分で作るときの出発点）。
    Tone = 7,
}

impl Category {
    /// すべてのカテゴリ（音色番号の順）。
    pub const ALL: [Category; 8] = [
        Category::Coin,
        Category::Laser,
        Category::Explosion,
        Category::Powerup,
        Category::Hit,
        Category::Jump,
        Category::Select,
        Category::Tone,
    ];

    /// 音色番号 `@n` から。
    pub fn from_index(n: u8) -> Option<Category> {
        Self::ALL.get(n as usize).copied()
    }

    /// 英語の名前（`coin` など）。
    pub fn name(self) -> &'static str {
        match self {
            Category::Coin => "coin",
            Category::Laser => "laser",
            Category::Explosion => "explosion",
            Category::Powerup => "powerup",
            Category::Hit => "hit",
            Category::Jump => "jump",
            Category::Select => "select",
            Category::Tone => "tone",
        }
    }

    /// 名前から。
    pub fn from_name(name: &str) -> Option<Category> {
        Self::ALL.iter().copied().find(|c| c.name() == name)
    }

    /// このカテゴリのプリセット（MML で `@n` を書いたときの値）。
    pub const fn preset(self) -> SfxParams {
        PRESETS[self as usize]
    }
}

/// 効果音のパラメータ 1 組。値は [`PARAMS`] の範囲に収まっている。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SfxParams {
    values: [u16; id::COUNT],
}

/// プリセットを並びで書くための関数（[`id`] の順）。
const fn preset(v: [u16; id::COUNT]) -> SfxParams {
    SfxParams { values: v }
}

// 並び：wave freq slide dslide min_freq vib_depth vib_speed arp arp_time
//       attack sustain punch decay duty duty_sweep repeat
//       lpf lpf_sweep lpf_res hpf hpf_sweep flange flange_sweep vol pan alias
const PRESETS: [SfxParams; 8] = [
    // コイン：短い矩形波が 4 度上に跳ぶ
    preset([
        0, 84, 100, 100, 0, 0, 0, 53, 6, 0, 4, 45, 26, 50, 100, 0, 100, 100, 0, 0, 100, 0, 100, 50,
        8, 0,
    ]),
    // レーザー：高い音から急に下がる、細い矩形波
    preset([
        0, 100, 52, 100, 40, 0, 0, 48, 0, 0, 12, 20, 18, 30, 120, 0, 100, 100, 0, 20, 100, 0, 100,
        45, 8, 0,
    ]),
    // 爆発：低いノイズがゆっくり下がり、長く残る
    preset([
        3, 50, 80, 100, 0, 0, 0, 48, 0, 0, 20, 70, 60, 50, 100, 0, 90, 70, 10, 0, 100, 0, 100, 60,
        8, 0,
    ]),
    // パワーアップ：上がる音を短い間隔でくり返す
    preset([
        0, 64, 128, 100, 0, 10, 30, 48, 0, 0, 25, 0, 30, 40, 100, 9, 100, 100, 0, 0, 100, 0, 100,
        45, 8, 0,
    ]),
    // ダメージ：ざらついた鋸歯状波が急に下がる
    preset([
        1, 76, 40, 100, 0, 0, 0, 48, 0, 0, 3, 30, 14, 50, 100, 0, 100, 100, 0, 30, 100, 0, 100, 50,
        8, 0,
    ]),
    // ジャンプ：音が上がる矩形波
    preset([
        0, 62, 140, 100, 0, 0, 0, 48, 0, 0, 10, 0, 20, 35, 100, 0, 85, 100, 0, 20, 100, 0, 100, 45,
        8, 0,
    ]),
    // 選択音：ごく短い高い音
    preset([
        0, 88, 100, 100, 0, 0, 0, 48, 0, 0, 3, 0, 5, 50, 100, 0, 100, 100, 0, 10, 100, 0, 100, 45,
        8, 0,
    ]),
    // 素の音：方形波を 0.2 秒
    preset([
        0, 60, 100, 100, 0, 0, 0, 48, 0, 0, 15, 0, 10, 50, 100, 0, 100, 100, 0, 0, 100, 0, 100, 50,
        8, 0,
    ]),
];

impl Default for SfxParams {
    /// [`Category::Coin`] のプリセット（MML の既定の音色 `@0`）。
    fn default() -> Self {
        Category::Coin.preset()
    }
}

impl SfxParams {
    /// 番号 `i` のパラメータの値。範囲外の番号は 0。
    pub fn get(&self, i: usize) -> u16 {
        self.values.get(i).copied().unwrap_or(0)
    }

    /// 番号 `i` のパラメータを `v` にする（範囲に丸める）。範囲外の番号は何もしない。
    pub fn set(&mut self, i: usize, v: u32) {
        if let (Some(slot), Some(def)) = (self.values.get_mut(i), PARAMS.get(i)) {
            *slot = v.clamp(def.min as u32, def.max as u32) as u16;
        }
    }

    /// 値の並び（[`id`] の順、[`SfxParams::values`] と同じ形）から作る。範囲の外の値は範囲に丸める。
    /// 数が [`id::COUNT`] と違えば `None`。
    ///
    /// 何のためにあるか：つまみの画面などが値の並びだけを持っているとき、プリセットを作ってから 1 つずつ
    /// [`SfxParams::set`] せずに、[`crate::synth::sfx::mutate`] などへ渡す値にするため。
    pub fn from_values(values: &[u16]) -> Option<SfxParams> {
        if values.len() != id::COUNT {
            return None;
        }
        let mut p = SfxParams {
            values: [0; id::COUNT],
        };
        for (i, &v) in values.iter().enumerate() {
            p.set(i, u32::from(v));
        }
        Some(p)
    }

    /// 名前でパラメータを設定する。名前が無ければ `false`。
    pub fn set_by_name(&mut self, name: &str, v: u32) -> bool {
        match param_index(name) {
            Some(i) => {
                self.set(i, v);
                true
            }
            None => false,
        }
    }

    /// すべての値（`const` の文脈で使う）。
    pub const fn values_const(&self) -> [u16; id::COUNT] {
        self.values
    }

    /// すべての値（[`id`] の順）。
    pub fn values(&self) -> &[u16; id::COUNT] {
        &self.values
    }

    /// 鳴る長さの上限（サンプル数）。音量のエンベロープの長さで、`min_freq` で先に止まることがある。
    pub fn length_samples(&self, sample_rate: u32) -> u32 {
        let t =
            self.get(id::ATTACK) as u64 + self.get(id::SUSTAIN) as u64 + self.get(id::DECAY) as u64;
        (t * sample_rate as u64 / 100).max(1) as u32
    }

    /// テキスト（`@n %名前=値 …`）に書く。`base` のプリセットとの差だけを `%` で書くので、
    /// 読み戻す（[`SfxParams::parse`]）と同じ値になる。MML のトラックにそのまま貼れる。
    pub fn write_text(&self, base: Category, w: &mut impl fmt::Write) -> fmt::Result {
        write!(w, "@{}", base as u8)?;
        let b = base.preset();
        for (i, def) in PARAMS.iter().enumerate() {
            if self.values[i] != b.values[i] {
                write!(w, " %{}={}", def.name, self.values[i])?;
            }
        }
        Ok(())
    }

    /// 差が一番少ないプリセットを基準にして、テキストに書く（[`SfxParams::write_text`]）。
    pub fn write_text_auto(&self, w: &mut impl fmt::Write) -> fmt::Result {
        self.write_text(self.nearest_category(), w)
    }

    /// 値が違うパラメータの数が一番少ないカテゴリ（同じ数なら番号が小さい方）。
    pub fn nearest_category(&self) -> Category {
        let mut best = Category::Coin;
        let mut best_n = usize::MAX;
        for c in Category::ALL {
            let p = c.preset();
            let n = (0..id::COUNT)
                .filter(|&i| p.values[i] != self.values[i])
                .count();
            if n < best_n {
                best = c;
                best_n = n;
            }
        }
        best
    }

    /// テキストから読む。空白で区切った `@n`（カテゴリのプリセットから始める）と
    /// `%名前=値` を受け付ける。`@n` が無ければ `@0` から始める。後に書いたものが勝つ。
    pub fn parse(text: &str) -> Result<SfxParams, ParseError<'_>> {
        let mut p = SfxParams::default();
        for tok in text.split_whitespace() {
            if let Some(n) = tok.strip_prefix('@') {
                let c = n
                    .parse::<u8>()
                    .ok()
                    .and_then(Category::from_index)
                    .ok_or(ParseError::BadTone(tok))?;
                p = c.preset();
            } else if let Some(kv) = tok.strip_prefix('%') {
                let (k, v) = kv.split_once('=').ok_or(ParseError::BadToken(tok))?;
                let i = param_index(k).ok_or(ParseError::UnknownParam(tok))?;
                let v: u32 = v.parse().map_err(|_| ParseError::BadValue(tok))?;
                let def = PARAMS[i];
                if v < def.min as u32 || v > def.max as u32 {
                    return Err(ParseError::OutOfRange(tok));
                }
                p.values[i] = v as u16;
            } else {
                return Err(ParseError::BadToken(tok));
            }
        }
        Ok(p)
    }

    /// テキストに書いた文字列（[`SfxParams::write_text_auto`]）。
    #[cfg(feature = "alloc")]
    pub fn to_text(&self) -> alloc::string::String {
        let mut s = alloc::string::String::new();
        let _ = self.write_text_auto(&mut s);
        s
    }
}

/// [`SfxParams::parse`] の誤り。中身は問題のあった語。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ParseError<'a> {
    /// `@n` の番号がカテゴリに無い。
    BadTone(&'a str),
    /// `%名前` の名前が無い。
    UnknownParam(&'a str),
    /// 値が数でない。
    BadValue(&'a str),
    /// 値が範囲の外。
    OutOfRange(&'a str),
    /// `@` でも `%` でもない語、または `=` が無い。
    BadToken(&'a str),
}

impl crate::text::Localized for ParseError<'_> {
    fn text_key(&self) -> &'static str {
        match self {
            ParseError::BadTone(_) => "err-params-bad-tone",
            ParseError::UnknownParam(_) => "err-params-unknown-param",
            ParseError::BadValue(_) => "err-params-bad-value",
            ParseError::OutOfRange(_) => "err-params-out-of-range",
            ParseError::BadToken(_) => "err-params-bad-token",
        }
    }

    fn text_args(&self, f: &mut dyn FnMut(&'static str, crate::text::TextArg<'_>)) {
        let (ParseError::BadTone(t)
        | ParseError::UnknownParam(t)
        | ParseError::BadValue(t)
        | ParseError::OutOfRange(t)
        | ParseError::BadToken(t)) = self;
        f("word", crate::text::TextArg::Str(t));
    }

    fn catalogs(&self) -> &'static [crate::text::Catalog] {
        crate::text::table::CATALOGS
    }
}

impl core::fmt::Display for ParseError<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        crate::text::write_localized(f, self, crate::text::DEFAULT_LANG)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_are_in_range() {
        for c in Category::ALL {
            let p = c.preset();
            for (i, def) in PARAMS.iter().enumerate() {
                let v = p.get(i);
                assert!(
                    v >= def.min && v <= def.max,
                    "{} {}={v}",
                    c.name(),
                    def.name
                );
            }
        }
    }

    #[test]
    fn names_are_unique() {
        for (i, a) in PARAMS.iter().enumerate() {
            assert_eq!(param_index(a.name), Some(i));
        }
    }

    #[test]
    fn text_round_trips() {
        struct Buf([u8; 512], usize);
        impl fmt::Write for Buf {
            fn write_str(&mut self, s: &str) -> fmt::Result {
                let b = s.as_bytes();
                self.0[self.1..self.1 + b.len()].copy_from_slice(b);
                self.1 += b.len();
                Ok(())
            }
        }
        let mut p = Category::Laser.preset();
        p.set(id::FREQ, 90);
        p.set(id::FLANGE, 30);
        let mut b = Buf([0; 512], 0);
        p.write_text_auto(&mut b).unwrap();
        let s = core::str::from_utf8(&b.0[..b.1]).unwrap();
        assert_eq!(s, "@1 %freq=90 %flange=30");
        assert_eq!(SfxParams::parse(s).unwrap(), p);
    }

    #[test]
    fn parse_reports_errors() {
        assert_eq!(SfxParams::parse("@9"), Err(ParseError::BadTone("@9")));
        assert_eq!(
            SfxParams::parse("%nope=1"),
            Err(ParseError::UnknownParam("%nope=1"))
        );
        assert_eq!(
            SfxParams::parse("%freq=200"),
            Err(ParseError::OutOfRange("%freq=200"))
        );
        assert_eq!(SfxParams::parse("c4"), Err(ParseError::BadToken("c4")));
        assert_eq!(SfxParams::parse("").unwrap(), SfxParams::default());
    }
}
