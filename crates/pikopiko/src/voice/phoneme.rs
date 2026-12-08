//! 音素の列（[`Syllable`]）と、その読み方・試聴用の組み込みの歌。

use super::VoiceError;

/// 音節の頭の子音。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Consonant {
    /// 子音なし（母音だけ）。
    None,
    /// k（閉鎖 → 破裂 → 気息）。
    K,
    /// g（短い閉鎖と弱い破裂）。
    G,
    /// t（閉鎖 → 高い破裂 → 気息）。
    T,
    /// r（日本語のはじき音）。
    R,
    /// n（鼻音）。
    N,
    /// m（鼻音。n より第 2 フォルマントが低い）。
    M,
    /// s（高い摩擦）。
    S,
    /// h（低めの摩擦）。
    H,
    /// y（「い」の口の形から母音へ滑る接近音）。
    Y,
    /// w（「う」の口の形から母音へ滑る接近音）。
    W,
}

/// 母音。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Vowel {
    A,
    I,
    U,
    E,
    O,
}

impl Vowel {
    /// 表の位置（あ・い・う・え・お の順）。
    pub(super) fn index(self) -> usize {
        self as usize
    }
}

/// 音節：子音・母音・音の高さ（MIDI のノート番号、小数も可）・長さ（秒）。
///
/// 項目は今後も増えうるので `#[non_exhaustive]` にしてある。使う側は [`Syllable::new`] で作るか、
/// テキスト（[`parse_syllables`]）から読む。
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct Syllable {
    pub consonant: Consonant,
    pub vowel: Vowel,
    /// ノート番号（60 = C4）。歌うときに [`super::VoiceParams::pitch`] の分だけ移調する。
    pub note: f32,
    /// 音節の終わりの高さ（ノート番号）。`Some` なら音節の中で `note` からなめらかに動かす（`ku:59>62:0.24`）。
    pub end_note: Option<f32>,
    /// 長さ（秒、0 より大きい）。
    pub seconds: f32,
}

impl Syllable {
    /// 音節を作る（音節の中で高さは動かない）。値の範囲は確かめない（範囲の外は歌うときの音がおかしくなるだけ）。
    pub fn new(consonant: Consonant, vowel: Vowel, note: f32, seconds: f32) -> Self {
        Syllable {
            consonant,
            vowel,
            note,
            end_note: None,
            seconds,
        }
    }

    /// 音節の終わりの高さ（ノート番号）を決める。音節の中で `note` からこの高さへなめらかに動く。
    pub fn gliding_to(mut self, end_note: f32) -> Self {
        self.end_note = Some(end_note);
        self
    }
}

/// 音素の列を読む。「子音＋母音:ノート番号:秒」（`ka:60:0.5`、母音だけなら `e:62:0.5`）を空白か `,` で区切る。
/// 子音は k g t r n m s h y w、母音は a i u e o。音節の中で高さを動かすときは `ku:59>62:0.24`（始め>終わり）。
pub fn parse_syllables(text: &str) -> Result<Vec<Syllable>, VoiceError> {
    let syls = text
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|t| !t.is_empty())
        .map(parse_one)
        .collect::<Result<Vec<_>, _>>()?;
    if syls.is_empty() {
        return Err(VoiceError::Empty);
    }
    Ok(syls)
}

fn parse_one(token: &str) -> Result<Syllable, VoiceError> {
    let bad = || VoiceError::BadSyllable(token.to_string());
    let mut it = token.split(':');
    let (ph, note, secs) = (it.next(), it.next(), it.next());
    if it.next().is_some() {
        return Err(bad());
    }
    let (ph, note, secs) = (
        ph.ok_or_else(bad)?,
        note.ok_or_else(bad)?,
        secs.ok_or_else(bad)?,
    );
    let (note, end_note) = match note.split_once('>') {
        Some((a, b)) => (a, Some(b.parse::<f32>().map_err(|_| bad())?)),
        None => (note, None),
    };
    let note: f32 = note.parse().map_err(|_| bad())?;
    if let Some(e) = end_note {
        if !(e.is_finite() && (0.0..=127.0).contains(&e)) {
            return Err(bad());
        }
    }
    let seconds: f32 = secs.parse().map_err(|_| bad())?;
    if !(note.is_finite() && (0.0..=127.0).contains(&note)) || !(seconds > 0.0 && seconds <= 60.0) {
        return Err(bad());
    }
    let mut chars = ph.chars();
    let vowel = match chars.next_back().ok_or_else(bad)? {
        'a' => Vowel::A,
        'i' => Vowel::I,
        'u' => Vowel::U,
        'e' => Vowel::E,
        'o' => Vowel::O,
        _ => return Err(bad()),
    };
    let consonant = match chars.as_str() {
        "" => Consonant::None,
        "k" => Consonant::K,
        "g" => Consonant::G,
        "t" => Consonant::T,
        "r" => Consonant::R,
        "n" => Consonant::N,
        "m" => Consonant::M,
        "s" => Consonant::S,
        "h" => Consonant::H,
        "y" => Consonant::Y,
        "w" => Consonant::W,
        _ => return Err(bad()),
    };
    Ok(Syllable {
        consonant,
        vowel,
        note,
        end_note,
        seconds,
    })
}

/// 試聴用の組み込みの歌（名前と音素の列）。どれも 5 秒以下。
///
/// - `kaeru`：かえるのうたが（ド レ ミ ファ ミ レ ド）。子音 k・r・n・t・g と母音の移り変わりを聴く。
/// - `rara`：コーラス向けの「ら」の連なり。
/// - `aa`：伸ばす「あー」→「おー」。ビブラートと母音の滑らかさを聴く。
/// - `vowels`：あ・い・う・え・お を順に（抑揚つき）。
pub const PHRASES: &[(&str, &str)] = &[
    (
        "kaeru",
        "ka:60:0.5 e:62:0.5 ru:64:0.5 no:65:0.5 u:64:0.5 ta:62:0.5 ga:60:1.0",
    ),
    (
        "rara",
        "ra:64:0.25 ra:64:0.25 ra:67:0.25 ra:64:0.25 ra:62:0.25 ra:60:0.25 ra:62:0.25 ra:64:0.25 \
         ra:69:0.25 ra:67:0.25 ra:64:0.25 ra:62:0.25 ra:64:0.25 ra:62:0.25 ra:60:0.5",
    ),
    ("aa", "a:64:2.0 o:64:2.0"),
    (
        "vowels",
        "a:60:0.35 i:62.84:0.35 u:59.18:0.35 e:56.84:0.35 o:61.48:0.35 \
         a:62.32:0.35 i:57.67:0.35 u:57.96:0.35 e:62.49:0.35 o:61.19:0.35 \
         a:56.71:0.35 i:59.53:0.35",
    ),
];

/// 組み込みの歌を名前で引く。知らない名前は `None`。
pub fn phrase(name: &str) -> Option<Vec<Syllable>> {
    PHRASES
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, t)| parse_syllables(t).expect("組み込みの歌は読める"))
}
