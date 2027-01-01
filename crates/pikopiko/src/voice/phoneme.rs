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
    /// d（g と同じ短い閉鎖と弱い破裂を、歯茎の位置で。破裂は 4kHz 付近）。
    D,
    /// z（短い閉鎖の後、声を出したまま s のような摩擦）。
    Z,
    /// b（唇の閉鎖。第 2 フォルマントが 900Hz 付近まで下がり、1kHz 付近の弱い破裂）。
    B,
    /// p（k・t と同じ閉鎖 → 破裂 → 気息を、唇の位置で）。
    P,
    /// sh（「し」「しゃ」の摩擦。s より低く、舌の形は「い」に近い）。
    Sh,
    /// ch（「ち」「ちゃ」。閉鎖の後に sh の摩擦が続く破擦音）。
    Ch,
    /// j（「じ」「じゃ」。短い閉鎖の後、声を出したまま sh の摩擦）。
    J,
    /// ts（「つ」。閉鎖の後に s の摩擦が続く破擦音）。
    Ts,
    /// f（「ふ」の両唇の摩擦 ɸ。弱く広い帯域）。
    F,
    /// 撥音「ん」。母音の代わりに、鼻音（または鼻にかかった母音）を音節の長さだけ伸ばす。
    /// どの形になるかは次の音節で決まる（[`Nasal::before`]）。
    MoraicNasal(Nasal),
}

/// 撥音「ん」の形。日本語の「ん」は次の音の口の形に合わせて変わる（さんま・ほんだ・まんが・ほんや）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Nasal {
    /// m（唇を閉じた鼻音。ま・ば・ぱ 行の前）。
    M,
    /// n（舌先を歯茎に付けた鼻音。た・だ・な・ら・ざ 行の前）。
    N,
    /// ŋ（舌の奥を上げた鼻音。か・が 行の前）。
    Ng,
    /// 鼻にかかった母音（母音・や・わ・さ・は 行の前と、句の終わり）。前の音節の母音の口の形のまま鼻に抜く。
    Nasalized,
}

impl Nasal {
    /// 次の音節の子音 `next`（句の終わりは `None`）の前の「ん」の形。
    ///
    /// 歌詞の翻訳（`compiler::song::lyrics`）も同じ規則で「ん」の番号を決める（行で分けて書いてある）。
    /// 規則を変えるときは両方を直す。
    pub fn before(next: Option<Consonant>) -> Nasal {
        match next {
            Some(Consonant::M | Consonant::B | Consonant::P) => Nasal::M,
            Some(
                Consonant::T
                | Consonant::D
                | Consonant::N
                | Consonant::R
                | Consonant::Z
                | Consonant::Ch
                | Consonant::Ts
                | Consonant::J,
            ) => Nasal::N,
            Some(Consonant::K | Consonant::G) => Nasal::Ng,
            _ => Nasal::Nasalized,
        }
    }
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
    /// 拗音（きゃ・きゅ・きょ など）：子音の後に約 40ms、「い」の口の形を通ってから母音へ滑る。
    /// `Sh`・`Ch`・`J` はそれだけで「い」に近い舌の形なので、しゃ・ちゃ・じゃ には要らない。
    pub palatal: bool,
    /// 促音「っ」：この音節の終わり（80ms か長さの 40% の短いほう）を閉鎖にして声を止め、次の音節の子音の
    /// 閉鎖を飛ばして拍の頭で破裂させる。最後の音節なら声門で急に止める（「あっ」）。
    pub sokuon: bool,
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
            palatal: false,
            sokuon: false,
        }
    }

    /// 音節の終わりの高さ（ノート番号）を決める。音節の中で `note` からこの高さへなめらかに動く。
    pub fn gliding_to(mut self, end_note: f32) -> Self {
        self.end_note = Some(end_note);
        self
    }

    /// 拗音にするか（[`Syllable::palatal`]）。
    pub fn with_palatal(mut self, palatal: bool) -> Self {
        self.palatal = palatal;
        self
    }

    /// 促音で終わるか（[`Syllable::sokuon`]）。
    pub fn with_sokuon(mut self, sokuon: bool) -> Self {
        self.sokuon = sokuon;
        self
    }
}

/// 音素の列を読む。「子音＋母音:ノート番号:秒」（`ka:60:0.5`、母音だけなら `e:62:0.5`）を空白か `,` で区切る。
///
/// - 子音は k g t r n m s h y w d z b p sh ch j ts f、母音は a i u e o。書いたとおりの音で歌う（`si` は \[si\]、
///   `shi` は「し」の \[ɕi\]。歌詞 `#lyrics` の読み方とは違い、ここは音素をそのまま書く）。
/// - 拗音は子音の後に `y`（`kya:60:0.3`。k g n h m r b p。しゃ・ちゃ・じゃ は `sha`・`cha`・`ja`）。
/// - 撥音「ん」は `n:60:0.3`（母音を書かない）。形は次の音節の子音で決まり（[`Nasal::before`]）、
///   鼻にかかった母音のときは前の音節の母音の口の形を使う。
/// - 促音「っ」は母音の後に `q`（`gaq:60:0.3 ko:62:0.3`。[`Syllable::sokuon`]）。
/// - 音節の中で高さを動かすときは `ku:59>62:0.24`（始め>終わり）。
pub fn parse_syllables(text: &str) -> Result<Vec<Syllable>, VoiceError> {
    let mut syls = text
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|t| !t.is_empty())
        .map(parse_one)
        .collect::<Result<Vec<_>, _>>()?;
    if syls.is_empty() {
        return Err(VoiceError::Empty);
    }
    // 「ん」の形を次の音節で決め、鼻にかかった母音は前の音節の母音にする
    for i in 0..syls.len() {
        if let Consonant::MoraicNasal(_) = syls[i].consonant {
            let next = syls.get(i + 1).map(|n| n.consonant);
            syls[i].consonant = Consonant::MoraicNasal(Nasal::before(next));
            if i > 0 {
                syls[i].vowel = syls[i - 1].vowel;
            }
        }
    }
    Ok(syls)
}

/// 子音の書き方（拗音の `y` を除く）。長いものを先に並べる（`sh` を `s` より先に見る）。
const ONSETS: &[(&str, Consonant)] = &[
    ("sh", Consonant::Sh),
    ("ch", Consonant::Ch),
    ("ts", Consonant::Ts),
    ("k", Consonant::K),
    ("g", Consonant::G),
    ("t", Consonant::T),
    ("r", Consonant::R),
    ("n", Consonant::N),
    ("m", Consonant::M),
    ("s", Consonant::S),
    ("h", Consonant::H),
    ("y", Consonant::Y),
    ("w", Consonant::W),
    ("d", Consonant::D),
    ("z", Consonant::Z),
    ("b", Consonant::B),
    ("p", Consonant::P),
    ("j", Consonant::J),
    ("f", Consonant::F),
];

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
    let mut syl = Syllable {
        end_note,
        ..Syllable::new(Consonant::None, Vowel::A, note, seconds)
    };
    // 撥音（母音なし。形は後で次の音節から決める）
    if ph == "n" {
        syl.consonant = Consonant::MoraicNasal(Nasal::Nasalized);
        return Ok(syl);
    }
    let ph = match ph.strip_suffix('q') {
        Some(rest) => {
            syl.sokuon = true;
            rest
        }
        None => ph,
    };
    let mut chars = ph.chars();
    syl.vowel = match chars.next_back().ok_or_else(bad)? {
        'a' => Vowel::A,
        'i' => Vowel::I,
        'u' => Vowel::U,
        'e' => Vowel::E,
        'o' => Vowel::O,
        _ => return Err(bad()),
    };
    let onset = chars.as_str();
    if onset.is_empty() {
        return Ok(syl);
    }
    let (consonant, rest) = ONSETS
        .iter()
        .find_map(|(k, c)| onset.strip_prefix(k).map(|rest| (*c, rest)))
        .ok_or_else(bad)?;
    syl.consonant = consonant;
    match rest {
        "" => {}
        // 拗音は y の滑りを付けられる子音だけ（sh・ch・j は舌の形がもう「い」に近い）
        "y" if matches!(
            consonant,
            Consonant::K
                | Consonant::G
                | Consonant::N
                | Consonant::H
                | Consonant::M
                | Consonant::R
                | Consonant::B
                | Consonant::P
        ) =>
        {
            syl.palatal = true
        }
        _ => return Err(bad()),
    }
    Ok(syl)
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
