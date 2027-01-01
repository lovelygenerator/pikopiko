//! `va` の音色集の品質：どの音色も、使う音域・強弱・和音の中で安定して鳴る。
//!
//! 音量の検査（`library.rs`）は試聴フレーズの 1 つの高さ・強さだけを測るので、「中央では良いが、
//! オクターブを変えると音量が跳ねる」「弱く弾いても音量が変わらない」「離しても鳴りやまない」音色を
//! 見つけられない。曲の中で音色を差し替えたときに困るのはこの 3 つなので、音色を足すたびに全部の音色で確かめる。
//! 続けて弾いたときのつなぎ目の段差（ブチッというノイズ）と、和音をまとめて歪ませた濁りも、1 音ずつ聴いたのでは
//! 気づかないので、ここで見る。
//!
//! 書いた高さで鳴ることも確かめる：1 オクターブ下の成分が強すぎる音色は、同じ `o` で書いた旋律が低く聞こえ、
//! 吹く管（`@18`）は高さによって別の音へ裏返り、粒に切るエフェクトは和音の一部の音を落とすことがある。
#![cfg(feature = "va")]

use pikopiko::synth::tones::{self as library, LibraryTone};
use pikopiko::synth::va::VA;

use super::util::{check_library, pitched, power_near};

/// 音量を比べるときのレート。高い音の倍音と管の共鳴は低いレートで弱まるので、試聴の検査と同じにする。
const RATE: u32 = 48_000;
/// 鳴りやむかを見るときのレート。長く鳴らすので、時間を半分にするために下げる。
const TAIL_RATE: u32 = 24_000;
/// 使う音域の中の、オクターブごとの音量の差の上限（dB）。フォルマントのある声やミュートの管のように、
/// 高さで倍音の当たり方が変わる楽器でも収まる値。
const MAX_SPREAD_DB: f64 = 9.0;
/// `v12`（`v` を書かないときの強さ）と `v6` の音量の差の範囲（dB）。1 段 1.5dB なら 9dB。歪みやコンプで縮む音色、
/// 弱い音でフィルターが閉じて広がる音色は `vel_amp` で合わせ、同じ `v` で書いた旋律を差し替えても強弱が同じに聞こえるようにする。
const VELOCITY_DB: std::ops::RangeInclusive<f64> = 7.5..=10.5;
/// 離してから 6 秒後に残っていてよい音量（dBFS）。
const MAX_TAIL_DB: f64 = -50.0;

/// 続けて弾いた音の頭で波形が跳ぶ量の上限：ほかの場所でいちばん大きい変化の何倍までか（[`seam`]）。
const MAX_SEAM: f32 = 5.0;
/// 段差として聞こえない小ささ（[`seam`] の比べる相手に足す下駄）。
const SEAM_FLOOR: f32 = 0.02;
/// オルガンとエレピの和音で、1 音ずつの音にない成分（音どうしの歪みの濁り）の割合の上限（dB）。歪ませたロックオルガン
/// でもこの下に収める。
const MAX_MUD_DB: f64 = -17.0;

/// 書いた高さの 1 オクターブ下の成分が、書いた高さの倍音（1〜3 倍）でいちばん強いものより大きくてよい量（dB）。
/// ベースのサブや、1 オクターブ下を重ねたパッドはこの下に収める。
const MAX_SUB_OCTAVE_DB: f64 = 3.5;
/// 1 オクターブ下が強くてよい音色。16 フィートの管（書いた高さの 1 オクターブ下）を一緒に鳴らすオルガン。
const SIXTEEN_FOOT: &[&str] = &["jazz_organ", "rock_organ", "gospel_organ", "pipe_organ"];
/// 吹く管の音色で、書いた高さの倍音が音の全体に占める割合の下限。残りは息の雑音。
const MIN_PITCHED: f64 = 0.2;
/// 和音の 1 音ずつが、単音で鳴らしたときより小さくなってよい量（dB）。3 音の和音は音量をそろえるために約 5dB 下がる。
const MAX_CHORD_LOSS_DB: f64 = 14.0;

/// 種類ごとの、確かめる音域（オクターブ）。音の高さを持たないドラムと効果音は 1 か所だけ。
fn octaves(kind: &str) -> std::ops::RangeInclusive<u8> {
    match kind {
        "bass" => 1..=3,
        "guitar" | "perc" => 2..=4,
        "strings" | "brass" => 2..=5,
        "pad" | "chord" | "keys" => 2..=6,
        "kick" | "snare" | "hat" | "crash" | "tom" => 1..=1,
        "fx" => 4..=4,
        _ => 3..=6,
    }
}

/// オクターブ `o` の c から `semi` 半音上の周波数（Hz）。
fn note_hz(o: u8, semi: i32) -> f64 {
    440.0 * 2f64.powf(f64::from(i32::from(o) * 12 + semi - 57) / 12.0)
}

/// 音色 `t` で `phrase` を鳴らした音。
fn play(t: &LibraryTone, phrase: &str, rate: u32) -> Vec<[f32; 2]> {
    let src = format!(
        "#synth va\n{}\nA t120 ${} {phrase}\n",
        t.include_line(),
        t.name
    );
    let (song, diags) = pikopiko::synth::compile(&src);
    let song = song.unwrap_or_else(|| panic!("{}: {diags:?}", t.name));
    pikopiko::synth::render(&song, rate, 0)
}

/// いちばん大きい 400 ミリ秒の実効値（dBFS）。
fn loudest_db(pcm: &[[f32; 2]], rate: u32) -> f64 {
    let window = rate as usize * 2 / 5;
    let power = |part: &[[f32; 2]]| -> f64 {
        let sum: f64 = part.iter().flatten().map(|x| f64::from(*x).powi(2)).sum();
        sum / 2.0 / window as f64
    };
    let best = (0..pcm.len())
        .step_by(window / 4)
        .map(|i| power(&pcm[i..pcm.len().min(i + window)]))
        .fold(1e-12, f64::max);
    10.0 * best.log10()
}

/// 旋律と和音を休みなく続けて弾き、音の頭の数サンプルの跳びが、ほかの場所のいちばん大きい変化の何倍かを返す。
///
/// 跳びは 3 階差分の大きさで測る（なめらかな波形ではごく小さく、1 サンプルで値か傾きが折れると大きい）。
/// アタックの鋭い音・のこぎり波の角は、頭のほかの場所にも同じ大きさで現れるので数えない。
fn seam(t: &LibraryTone, octave: u8) -> f32 {
    let step = RATE as usize / 4;
    let phrase = format!("v15 o{octave} l8 c g e b 'c e g b' 'd f a >c<' 'e g b >d<' 'c e g >c<'");
    let pcm = play(t, &phrase, RATE);
    let (mut edge, mut rest) = (0.0f32, 0.0f32);
    for i in 0..step * 8 - 4 {
        let jump = (0..2)
            .map(|c| (pcm[i + 3][c] - 3.0 * pcm[i + 2][c] + 3.0 * pcm[i + 1][c] - pcm[i][c]).abs())
            .fold(0.0, f32::max);
        // 先頭は無音から鳴らすので比べない
        match (i + 8) % step {
            _ if i < 64 => {}
            0..=11 => edge = edge.max(jump),
            _ => rest = rest.max(jump),
        }
    }
    edge / (rest + SEAM_FLOOR)
}

/// 和音の音のうち、同じ音を 1 つずつ鳴らした音のどれにもない成分の割合（dB）。
///
/// 和音をまとめて歪ませると、音どうしの和と差の高さの音が生まれ、低い所に集まって濁る。1 音ごとの歪みでは倍音しか
/// 増えないので出ない。40〜1,000Hz を 2Hz おきに見て、揺れ・うなりで広がる分（前後 12Hz）は数えない。
fn mud_db(t: &LibraryTone) -> f64 {
    let spectrum = |phrase: &str| -> Vec<f64> {
        let pcm = play(t, phrase, TAIL_RATE);
        let part = &pcm[TAIL_RATE as usize / 4..TAIL_RATE as usize * 5 / 4];
        (20..500)
            .map(|k| {
                let w = 2.0 * std::f64::consts::TAU * f64::from(k) / f64::from(TAIL_RATE);
                let (mut s1, mut s2) = (0.0, 0.0);
                for (i, f) in part.iter().enumerate() {
                    let window =
                        0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / part.len() as f64).cos();
                    let s0 = f64::from(f[0] + f[1]) * window + 2.0 * w.cos() * s1 - s2;
                    (s2, s1) = (s1, s0);
                }
                s1 * s1 + s2 * s2 - 2.0 * w.cos() * s1 * s2
            })
            .collect()
    };
    let chord = spectrum("o4 'c e g > c'1");
    let mut alone = vec![0.0; chord.len()];
    for note in ["c", "e", "g", "> c"] {
        for (a, x) in alone.iter_mut().zip(spectrum(&format!("o4 {note}1"))) {
            *a += x;
        }
    }
    let mud: f64 = (0..chord.len())
        .filter(|&i| {
            let near = &alone[i.saturating_sub(6)..alone.len().min(i + 7)];
            chord[i] > 4.0 * near.iter().sum::<f64>()
        })
        .map(|i| chord[i])
        .sum();
    10.0 * (mud / chord.iter().sum::<f64>()).max(1e-9).log10()
}

/// 書いた高さ `hz` の 1 オクターブ下の成分が、書いた高さの倍音（1〜3 倍）でいちばん強いものより何 dB 大きいか。
fn sub_octave_db(pcm: &[[f32; 2]], hz: f64) -> f64 {
    // 見るのは 3 倍音（4kHz 以下）までなので、2 サンプルずつまとめて計算を半分にする
    let held: Vec<[f32; 2]> = pcm[RATE as usize / 20..RATE as usize * 3 / 10]
        .chunks_exact(2)
        .map(|f| [f[0][0] + f[1][0], f[0][1] + f[1][1]])
        .collect();
    let at = |ratio: f64| power_near(&held, RATE / 2, hz * ratio);
    let own = at(1.0).max(at(2.0)).max(at(3.0));
    10.0 * (at(0.5) / own.max(1e-15)).log10()
}

/// 音色 1 つを確かめ、約束から外れたところを文にして返す。
fn problems(t: &LibraryTone) -> Vec<String> {
    let mut out = Vec::new();
    let range = octaves(t.kind);
    let middle = *range.start() + (range.end() - range.start()) / 2;
    let mut levels = Vec::new();
    for o in range {
        let pcm = play(t, &format!("v15 o{o} c2"), RATE);
        if pcm.iter().flatten().any(|x| !x.is_finite()) {
            out.push(format!("o{o} で数でない値が出る"));
        }
        levels.push(loudest_db(&pcm, RATE));
        if pitched(t.kind) && !SIXTEEN_FOOT.contains(&t.name) {
            let sub = sub_octave_db(&pcm, note_hz(o, 0));
            if sub > MAX_SUB_OCTAVE_DB {
                out.push(format!("o{o} で 1 オクターブ下が強すぎる（{sub:.1} dB）"));
            }
        }
    }
    let max = levels.iter().copied().fold(f64::MIN, f64::max);
    let min = levels.iter().copied().fold(f64::MAX, f64::min);
    if max - min > MAX_SPREAD_DB {
        out.push(format!("オクターブで音量が変わりすぎる（{levels:.1?} dB）"));
    }
    // 全体のリミッターに当たると差が縮んで見えるので、曲の中で重ねるときのようにフェーダーで下げて測る
    let [loud, usual, soft] = [15, 12, 6].map(|v| {
        let phrase = format!("%fader=40 v{v} o{middle} c2");
        loudest_db(&play(t, &phrase, RATE), RATE)
    });
    if !VELOCITY_DB.contains(&(usual - soft)) {
        out.push(format!(
            "v12 と v6 の差が範囲の外（{:.1} dB、範囲 {VELOCITY_DB:?}。%vel_amp で合わせる）",
            usual - soft
        ));
    }
    // 歪みで頭打ちの音色は `v15` でほとんど大きくならないが、`v12` より小さくはならない
    if loud < usual {
        out.push(format!("v15 が v12 より小さい（{:.1} dB）", usual - loud));
    }
    if pitched(t.kind) {
        let ratio = seam(t, middle);
        if ratio > MAX_SEAM {
            out.push(format!("続けて弾いたつなぎ目に段差がある（{ratio:.1} 倍）"));
        }
    }
    let long = play(t, &format!("v15 o{middle} c4 r1 r1 r1"), TAIL_RATE);
    let tail = loudest_db(&long[long.len() - TAIL_RATE as usize / 2..], TAIL_RATE);
    if tail > MAX_TAIL_DB {
        out.push(format!("離した後に鳴りやまない（{tail:.1} dB）"));
    }
    out
}

#[test]
fn library_tones_are_stable_over_register_and_velocity() {
    check_library(problems);
}

/// 吹く管（`@18`）は、息と管の共鳴で高さが決まるので、条件が合わないと別の倍音へ裏返るか、雑音だけになる。
/// 使う音域の低い音・中ほど・高い音のどれでも、書いた高さの倍音が聞こえることを確かめる。
#[test]
fn blown_tubes_speak_at_every_written_note() {
    check_library(|t| {
        if !t.body.starts_with("@18") {
            return Vec::new();
        }
        let mut out = Vec::new();
        for o in octaves(t.kind) {
            for (name, semi) in [("c", 0), ("e", 4), ("g+", 8)] {
                let pcm = play(t, &format!("%rev=0 o{o} {name}4"), RATE);
                let held = &pcm[RATE as usize / 5..RATE as usize * 9 / 20];
                // 聞こえない低い揺れは数えない（40Hz のハイパス）。窓（ハン）を掛けた区間のパワーの和は、
                // 窓の 2 乗の平均（3/8）× 0.5 に当たる
                let mut all = 0.0;
                for c in 0..2 {
                    let mut low = 0.0;
                    for f in held {
                        low += (f64::from(f[c]) - low) * 0.0052;
                        all += (f64::from(f[c]) - low).powi(2);
                    }
                }
                let all = all / held.len() as f64 * 3.0 / 8.0;
                let own: f64 = (1..=16)
                    .map(|h| power_near(held, RATE, note_hz(o, semi) * f64::from(h)))
                    .sum::<f64>()
                    * 2.0;
                if own < MIN_PITCHED * all {
                    out.push(format!("o{o} {name} の高さが出ない（{:.2}）", own / all));
                }
            }
        }
        out
    });
}

/// 和音の 3 つの音が全部残る。粒に切って高さをそろえるエフェクトや共鳴は、かかり具合を強くしすぎると
/// 1 つの音だけを残してほかを消すので、1 音ずつの音と比べる。
#[test]
fn every_note_of_a_chord_is_heard() {
    check_library(|t| {
        // 単音で弾く楽器（ベース・管）と、コードの粒を自分で散らす音色は対象にしない
        let chordal = matches!(t.kind, "chord" | "keys" | "pad" | "bell" | "guitar");
        if !chordal || t.body.contains("%gr_chord=") {
            return Vec::new();
        }
        let held = |phrase: &str| {
            let pcm = play(t, &format!("%rev=0 %dly=0 %cho=0 {phrase}"), TAIL_RATE);
            let rate = TAIL_RATE as usize;
            pcm[rate / 20..rate * 9 / 10].to_vec()
        };
        let chord = held("o4 'c f+ a+'2");
        let mut out = Vec::new();
        for (name, semi) in [("c", 0), ("f+", 6), ("a+", 10)] {
            // 弦を押さえて止める奏法では基音がすぐ消えるので、2 倍音も数える
            let hz = note_hz(4, semi);
            let at = |pcm: &[[f32; 2]]| {
                power_near(pcm, TAIL_RATE, hz) + power_near(pcm, TAIL_RATE, hz * 2.0)
            };
            let loss = 10.0 * (at(&held(&format!("o4 {name}2"))) / at(&chord).max(1e-15)).log10();
            if loss > MAX_CHORD_LOSS_DB {
                out.push(format!("和音の {name} が消える（{loss:.1} dB 小さい）"));
            }
        }
        out
    });
}

#[test]
fn organ_and_electric_piano_chords_stay_clear() {
    let mut bad = Vec::new();
    for t in library::tones(&VA) {
        if matches!(t.instrument, Some("organ" | "electric_piano")) {
            let mud = mud_db(&t);
            if mud > MAX_MUD_DB {
                bad.push(format!("{}：{mud:.1} dB", t.name));
            }
        }
    }
    assert!(bad.is_empty(), "和音が濁る：{bad:?}");
}

#[test]
fn every_instrument_has_variations_and_a_name() {
    // 楽器の名前で選び比べられるように、どの楽器にも 2 つ以上の音色と、日英の表示名がある
    let tones = library::tones(&VA);
    for i in library::instruments(&VA) {
        let n = tones.iter().filter(|t| t.instrument == Some(i)).count();
        assert!(n >= 2, "{i}: {n} 音色");
        for lang in ["ja", "en"] {
            let label = VA.instrument_label(i, lang);
            assert!(!label.is_empty(), "{i} {lang}");
            let found = library::by_instrument(&VA, label);
            assert!(found.iter().all(|t| t.instrument == Some(i)), "{label}");
            assert_eq!(found.len(), n, "{label}");
        }
    }
    assert!(tones.iter().all(|t| t.instrument.is_some()));
    assert!(library::by_instrument(&VA, "").is_empty());
    assert!(library::by_instrument(&VA, "nothing").is_empty());
}

/// 強弱で明るさの変わる値を付けない音色（[`every_tone_answers_to_dynamics`]）。もとの楽器に強弱がない（鍵盤を
/// 強く押しても同じ音が鳴るオルガン・チェンバロ、機械で弾くオルゴール、息の強さの決まったバグパイプ）、
/// または倍音のほとんどないサイン波と、強弱が音量だけの昔のゲーム機の音をまねた音色。
const FLAT_BY_NATURE: &[&str] = &[
    "jazz_organ",
    "rock_organ",
    "gospel_organ",
    "click_organ",
    "combo_organ",
    "pipe_organ",
    "flute_organ",
    "reed_organ",
    "organ_stab",
    "organ_bass",
    "wt_organ_lead",
    "harpsichord",
    "grand_harpsichord",
    "lute_harpsichord",
    "music_box",
    "old_music_box",
    "uilleann_pipes",
    "bagpipe",
    "pipe_drone",
    "theremin",
    "sine_lead",
    "sine_pad",
    "kawaii_pluck_sine",
    "sub_bass",
    "slide_808",
    "dist_808",
    "dub_bass",
    "superpulse_chip",
    "pulse_12_lead",
    "pulse_50_lead",
    "crush_lead",
    "arcade_fm_lead",
    "chip_pluck",
    "chip_chord",
    "soft_chip_chord",
    "chip_bell",
    "wm_lofi_bass",
    "triangle_bass",
    "pulse_chip_bass",
];

/// 音の高さを持つ音色は、`v` が音量だけでなく明るさにも効く。効かない音色が混ざると、同じ書き方の曲で音色を
/// 差し替えたときに強弱の表情が消える。効かせる値（`vel_tone`、または作り方ごとの `vel_cutoff`・`add_vel`、吹く強さで倍音が増える `brass`）を
/// 書いているかだけを見る（値が実際に効くことは `velocity.rs` が作り方ごとに確かめる）。
#[test]
fn every_tone_answers_to_dynamics() {
    let mut bad = Vec::new();
    for t in library::tones(&VA) {
        if !pitched(t.kind) {
            continue;
        }
        let answers = ["%vel_tone=", "%vel_cutoff=", "%add_vel=", "%brass="]
            .iter()
            .any(|p| t.body.contains(p));
        if answers == FLAT_BY_NATURE.contains(&t.name) {
            bad.push(t.name);
        }
    }
    assert!(
        bad.is_empty(),
        "強弱が明るさに効かない（または例外の一覧に残っている）：{bad:?}"
    );
}
