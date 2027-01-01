//! 歌い手の値（[`VoiceParams`]）と、そのテキストの形（`key=value` を空白で並べる）。

use super::VoiceError;

/// 歌い手の値。どれも人の声として一般的な範囲に収める（範囲は [`PARAMS`]）。
///
/// テキストでは `pitch=350 tract=1.36 oq=0.85` のように書く（[`VoiceParams::parse`]）。書かない値は既定。
/// 既定は成人男性の普通の声（ド＝C4 を 130Hz で歌う）。
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct VoiceParams {
    /// `pitch`：音素の列のノート番号 60（C4）を何 Hz で歌うか。男声 130・女声 260 前後。列全体をこの分だけ移調する。
    pub pitch: f32,
    /// `tract`：声道の長さの違い（フォルマント全体の倍率）。1.0 で成人男性の平均、1.15〜1.25 で女性、それより上は子ども。
    pub tract: f32,
    /// `oq`：声帯が開いている割合。小さいほど閉じる瞬間が鋭くはっきりした声、大きいほど柔らかい声。
    pub open_q: f32,
    /// `breath`：声帯の音に混ぜる息のノイズの大きさ。
    pub breath: f32,
    /// `bright`：声道の後の 1 次の高域の持ち上げの係数（0 で持ち上げない）。
    pub bright: f32,
    /// `jitter`：周期ごとの音程の揺れ（割合。人の声は 0.5〜1% 程度）。
    pub jitter: f32,
    /// `shimmer`：周期ごとの音量の揺れ（割合。人の声は数%）。
    pub shimmer: f32,
    /// `vib`：ビブラートの深さ（セント）。
    pub vib_cents: f32,
    /// `vrate`：ビブラートの速さ（Hz）。
    pub vib_rate: f32,
    /// `vdelay`：音の頭からビブラートが始まるまでの秒。
    pub vib_delay: f32,
    /// `cons`：子音のノイズ（破裂・摩擦）の大きさの倍率。
    pub cons: f32,
    /// `smooth`：抑揚のなめらかさ（0〜1）。0 は音節ごとの段（前と同じ動き）。1 で音程を 2 次の追従
    /// （行き過ぎて戻る）で動かし、つながる音節（母音・有声の子音で始まる音節）の区切りで音量を落とさない。
    pub smooth: f32,
    /// `drift`：ゆっくりした音程の揺らぎ（セント）。0.5〜3Hz 程度のゆるいずれと、ビブラートの速さ・深さの揺れ。
    pub drift: f32,
    /// `presence`：明瞭さの帯域（3kHz 付近、`tract` に合わせて動く）の持ち上げ（dB）。張りのある明るい声に。
    pub presence: f32,
    /// `swell`：音節の中の音量の山（0〜1）。母音の入りを柔らかく膨らませ、終わりに向けて少し落とし、
    /// 高い音ほど少し強くする。0 は平らな音量（前と同じ）。
    pub swell: f32,
    /// `ring`：歌い手の響き（シンガーズ・フォルマント）の持ち上げ（dB）。第 3〜第 5 フォルマントが寄り集まって
    /// できる 4kHz 付近（2900Hz × `tract`）の狭い山。伸ばす歌声の通る響きを作る。
    pub ring: f32,
    /// `air`：高域の空気感（0〜30）。0〜10 で第 6・第 7 フォルマントを声道に足し（10 で全部）、10 を超えた分は
    /// 5kHz より上の棚（dB）。声道を縦につないだフィルターは第 5 フォルマントより上が実際の声より急に落ちるので、
    /// その分を補う（棚だけでは戻らず、上のフォルマントを足す形で戻った）。
    pub air: f32,
    /// `high`：高い音域の補正（0〜1）。声の高さ f0 に合わせて口の共鳴（フォルマント）の帯域幅を広げ
    /// （1 で 0.5·f0 以上）、第 1 フォルマントを f0 の少し上（1.15 倍）に保つ。高い声では倍音の間隔が共鳴の
    /// 山より広く、倍音が山に重なる母音だけが大きくなる（`sweet` を `o5` で歌うと「お」が大きい）。実際の歌い手も
    /// 高い音では口を開いて第 1 フォルマントを声の高さに合わせる。0 は補正しない（前と同じ音）。
    pub high: f32,
}

pikopiko_runtime::with_setters!(impl VoiceParams {
    with_pitch => pitch: f32,
    with_tract => tract: f32,
    with_open_q => open_q: f32,
    with_breath => breath: f32,
    with_bright => bright: f32,
    with_jitter => jitter: f32,
    with_shimmer => shimmer: f32,
    with_vib_cents => vib_cents: f32,
    with_vib_rate => vib_rate: f32,
    with_vib_delay => vib_delay: f32,
    with_cons => cons: f32,
    with_smooth => smooth: f32,
    with_drift => drift: f32,
    with_presence => presence: f32,
    with_swell => swell: f32,
    with_ring => ring: f32,
    with_air => air: f32,
    with_high => high: f32,
});

/// 値 1 つの説明（テキストの名前・範囲・既定）。エディタなどの使う側がつまみを並べるのに使う。
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct ParamInfo {
    /// テキストでの名前（`pitch` など）。
    pub key: &'static str,
    /// 使える範囲（両端を含む）。
    pub min: f32,
    pub max: f32,
    /// 既定。
    pub default: f32,
}

const fn info(key: &'static str, min: f32, max: f32, default: f32) -> ParamInfo {
    ParamInfo {
        key,
        min,
        max,
        default,
    }
}

/// すべての値の説明。テキストに書き出す順もこの順。
///
/// `bright` の既定 0.9 は、女声（`tract=1.2`）の 2〜5kHz が全体の約 -18.5dB（普通の声に近い明るさ）になる値。
/// `oq` の上限 0.9 は、声帯が閉じている時間が残る限り（Rosenberg のパルスの開く時間と閉じる時間の和が 1 周期未満）。
pub const PARAMS: &[ParamInfo] = &[
    info("pitch", 60.0, 1000.0, 130.0),
    info("tract", 0.6, 1.8, 1.0),
    info("oq", 0.3, 0.9, 0.5),
    info("breath", 0.0, 0.2, 0.012),
    info("bright", 0.0, 0.95, 0.9),
    info("jitter", 0.0, 0.05, 0.007),
    info("shimmer", 0.0, 0.2, 0.04),
    info("vib", 0.0, 200.0, 35.0),
    info("vrate", 0.0, 12.0, 5.5),
    info("vdelay", 0.0, 2.0, 0.18),
    info("cons", 0.0, 3.0, 1.0),
    info("smooth", 0.0, 1.0, 0.0),
    info("drift", 0.0, 30.0, 0.0),
    info("presence", 0.0, 12.0, 0.0),
    info("swell", 0.0, 1.0, 0.0),
    info("ring", 0.0, 24.0, 0.0),
    info("air", 0.0, 30.0, 0.0),
    info("high", 0.0, 1.0, 0.0),
];

impl Default for VoiceParams {
    fn default() -> Self {
        let mut p = VoiceParams {
            pitch: 0.0,
            tract: 0.0,
            open_q: 0.0,
            breath: 0.0,
            bright: 0.0,
            jitter: 0.0,
            shimmer: 0.0,
            vib_cents: 0.0,
            vib_rate: 0.0,
            vib_delay: 0.0,
            cons: 0.0,
            smooth: 0.0,
            drift: 0.0,
            presence: 0.0,
            swell: 0.0,
            ring: 0.0,
            air: 0.0,
            high: 0.0,
        };
        for i in PARAMS {
            *p.slot(i.key).expect("PARAMS の名前はすべて項目に対応する") = i.default;
        }
        p
    }
}

impl VoiceParams {
    /// 名前に対応する項目。テキストの読み書きと [`VoiceParams::get`]・[`VoiceParams::set`] が共有する。
    fn slot(&mut self, key: &str) -> Option<&mut f32> {
        Some(match key {
            "pitch" => &mut self.pitch,
            "tract" => &mut self.tract,
            "oq" => &mut self.open_q,
            "breath" => &mut self.breath,
            "bright" => &mut self.bright,
            "jitter" => &mut self.jitter,
            "shimmer" => &mut self.shimmer,
            "vib" => &mut self.vib_cents,
            "vrate" => &mut self.vib_rate,
            "vdelay" => &mut self.vib_delay,
            "cons" => &mut self.cons,
            "smooth" => &mut self.smooth,
            "drift" => &mut self.drift,
            "presence" => &mut self.presence,
            "swell" => &mut self.swell,
            "ring" => &mut self.ring,
            "air" => &mut self.air,
            "high" => &mut self.high,
            _ => return None,
        })
    }

    /// 名前（`pitch` など）で値を読む。知らない名前は `None`。
    pub fn get(&self, key: &str) -> Option<f32> {
        let mut c = *self;
        c.slot(key).map(|v| *v)
    }

    /// 名前で値を書く。知らない名前・範囲の外は誤り（値は変えない）。
    pub fn set(&mut self, key: &str, value: f32) -> Result<(), VoiceError> {
        let i = PARAMS
            .iter()
            .find(|i| i.key == key)
            .ok_or_else(|| VoiceError::UnknownKey(key.to_string()))?;
        if !(value.is_finite() && (i.min..=i.max).contains(&value)) {
            return Err(VoiceError::OutOfRange(i.key));
        }
        *self.slot(key).expect("PARAMS の名前はすべて項目に対応する") = value;
        Ok(())
    }

    /// テキスト（`key=value` を空白か `,` で区切って並べたもの）を読む。書かない値は既定。
    /// 同じ名前を 2 回書いたときは後のほう。
    pub fn parse(text: &str) -> Result<Self, VoiceError> {
        let mut p = VoiceParams::default();
        for token in text
            .split(|c: char| c.is_whitespace() || c == ',')
            .filter(|t| !t.is_empty())
        {
            let (k, v) = token
                .split_once('=')
                .ok_or_else(|| VoiceError::BadValue(token.to_string()))?;
            let v: f32 = v
                .parse()
                .map_err(|_| VoiceError::BadValue(token.to_string()))?;
            p.set(k, v)?;
        }
        Ok(p)
    }

    /// テキストに書く。すべての値を [`PARAMS`] の順に書き、[`VoiceParams::parse`] で同じ値に戻る
    /// （小数は意味のある桁だけ。読み直して 1e-4 の相対誤差の内）。
    pub fn to_text(&self) -> String {
        PARAMS
            .iter()
            .map(|i| {
                let v = self.get(i.key).unwrap_or(i.default);
                format!("{}={}", i.key, short(v))
            })
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// すべての値が範囲の内か確かめる（項目を直接書き換えたとき用）。
    pub fn validate(&self) -> Result<(), VoiceError> {
        for i in PARAMS {
            let v = self.get(i.key).unwrap_or(f32::NAN);
            if !(v.is_finite() && (i.min..=i.max).contains(&v)) {
                return Err(VoiceError::OutOfRange(i.key));
            }
        }
        Ok(())
    }
}

/// 有効数字 5 桁ほどで、末尾の 0 を落とした文字列。
fn short(v: f32) -> String {
    let s = format!("{v:.4}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-" {
        "0".into()
    } else {
        s.into()
    }
}

/// 組み込みの声（名前とテキスト）。エディタなどの使う側が、最初に鳴らす声や選べる見本として使う。
///
/// - `plain`：既定（成人男性の普通の声）。
/// - `sweet`：甘く柔らかな女の子の声。高め（ド＝350Hz）・短い声道・柔らかい声帯・多めの息・控えめの明るさ・
///   浅くゆっくりのビブラート・小さい揺れ・弱めの子音。試聴で選んだ値。
/// - `genki`：元気な掛け声の女の子の声。とても高い（ド＝500Hz）・短い声道・張りのある声帯（息が少ない）・
///   明るさと明瞭さの持ち上げ・なめらかな抑揚。掛け声の録音を測って、一般的な値の範囲で近づけた。
pub const PRESETS: &[(&str, &str)] = &[
    ("plain", ""),
    (
        "sweet",
        "pitch=350 tract=1.36 oq=0.85 breath=0.07 bright=0.7 jitter=0.004 shimmer=0.025 \
         vib=22 vrate=5 vdelay=0.28 cons=0.6",
    ),
    (
        "genki",
        "pitch=500 tract=1.6 oq=0.4 breath=0.01 bright=0.95 jitter=0.006 shimmer=0.045 \
         vib=10 vrate=6 vdelay=0.3 cons=1.1 smooth=1 drift=8 presence=6",
    ),
];

impl VoiceParams {
    /// 組み込みの声（[`PRESETS`]）を名前で引く。知らない名前は `None`。
    pub fn preset(name: &str) -> Option<Self> {
        PRESETS
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, t)| VoiceParams::parse(t).expect("組み込みの声は読める"))
    }
}
