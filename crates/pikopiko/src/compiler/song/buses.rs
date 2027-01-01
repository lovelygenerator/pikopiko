//! 曲の中のバス（`#bus 名前 %値…`・`%bus=名前`）を、音源のトラックにする。
//!
//! ## 何のためにあるか
//!
//! 複数のトラックの音をまとめてエフェクト（コンプ・EQ など）に通したいとき、今までは休符だけのトラックを作って
//! `%bus=6` と番号で送っていた。`#bus drums %comp=60` で名前のあるバスを定義し、`%bus=drums` で送れるようにする。
//! バスは曲の終わりに足す「隠れたトラック」（名前は `#drums`）で、音を鳴らさず、曲の頭にバスの値を書くだけ。
//! トラックのミキサーは、番号のバスと同じに、送り先のトラックのエフェクトを通してから全体へ出す。
//!
//! ## 守っている約束
//!
//! - バスに書けるのはトラックのミキサーの値だけ（音源の音色の値は書けない。音を鳴らさないので意味がない）。
//!   名前の前の `mix.` は書いても書かなくてもよい。
//! - バスからバスへも送れる（`%bus=名前`）。送り先は送り元より後ろのトラックでなければならないので、送る向きに
//!   並べる。循環は E0423。
//! - 送られないバスは足さない（W0121。チャンネルを使わない）。
//! - トラックのミキサーを使わない音源（`basic`・`ay` などのチップ）では、`#bus` を W0120 で知らせて読み飛ばす。
//! - 値は曲の頭で決まる。途中で変えたいときは、今までの番号のバス（休符だけのトラック）を使う。
//! - 曲の出口（`#out 名前 %値…`）もバスと同じ隠れたトラックにする。違いは、使う側（ゲーム全体のミキサー）が
//!   つないだときに、出口のトラックの音が曲の全体の仕上げ（マスターのエフェクト・リミッター）を通らずに外へ出ること
//!   （つながなければバスと同じ音）。出口からほかのバスへは送れない（E0424。曲の外へ出る音なので）。
//!   出口は 1 曲に [`MAX_OUTS`] 個まで（E0424）。

use super::*;

/// `%bus=名前` を展開のあいだ表す値（`BUS_REF + バスの定義の添字`）。曲を組み立てるときに、バスの隠れた
/// トラックの番号（1 から数える）に置き換える。番号のバス（0〜32）とは重ならない。
pub(super) const BUS_REF: u32 = 0x4000_0000;

/// バスを書けるトラックの数の上限（トラックのミキサーの `bus` の送り先・鳴らすトラックのビットと同じ 32）。
const MAX_BUS_TRACKS: usize = 32;

/// バスの値の行き先。
#[derive(Clone, Copy)]
enum BusValue {
    /// 数の値。
    Num(u32),
    /// ほかのバスへ送る（バスの定義の添字）。
    Bus(usize),
}

/// 確かめ終えたバスの定義（音源のパラメータの番号に直したもの）。
pub(super) struct BusPlan {
    /// トラックから送る `bus` のパラメータの番号（音源ごと。範囲つきの曲では音源によって番号が違う。
    /// `%bus=名前` の値は [`BUS_REF`] 以上なので、ほかのパラメータの値とは取り違えない）。
    pub(super) send_ids: Vec<u16>,
    /// 送る向きに並べたバスの定義の添字（送り先が後ろ）。
    order: Vec<usize>,
    /// バスごとの値（音源のパラメータの番号と値）。
    params: Vec<Vec<(u16, BusValue)>>,
}

/// `name` がトラックのミキサーの値の名前か（ミキサーを組み込まないビルドでは、どれも違う）。
pub(super) fn is_mixer_name(name: &str) -> bool {
    crate::synth::is_mixer_param(name)
}

/// ミキサーの値 `name` の、音源のパラメータの番号。音源が同じ名前を自分でも持つとき（チップの音源の `pan`）は、
/// 一覧の後ろに `mix.名前` で並べたミキサーのほうを選ぶ。
pub(super) fn mixer_param_index(spec: &SynthSpec, name: &str) -> Option<usize> {
    spec.mixer_param_index(name)
}

/// 音源がトラックのミキサーを使うか（ミキサーの値 `fader` を持つ）。
pub(super) fn uses_mixer(spec: &SynthSpec) -> bool {
    is_mixer_name("fader") && spec.param_index("fader").is_some()
}

/// `#bus` の定義を確かめ、送る向きに並べる。音源がミキサーを使わなければ（定義があれば W0120 を知らせて）
/// `None`。`report` が偽（ショットの中身の展開）なら診断を出さない（本文の展開で 1 回だけ出す）。
pub(super) fn plan(
    ast: &Ast,
    spec: &SynthSpec,
    report: bool,
    diags: &mut Vec<Diagnostic>,
) -> Option<BusPlan> {
    if ast.buses.is_empty() {
        return None;
    }
    let bus_id = spec.param_index("bus").filter(|_| uses_mixer(spec));
    let Some(bus_id) = bus_id else {
        if report {
            let first = &ast.buses[0];
            let key = if first.out {
                msg!("W0120-out", synth = spec.name)
            } else {
                msg!("W0120-bus", synth = spec.name)
            };
            diags.push(Diagnostic::warning(codes::NO_MIXER, first.span, key));
        }
        return None;
    };
    let mut ok = true;
    // 出口の数（使う側が 1 曲の出口を決まった数の枠で扱うため）
    if let Some(over) = ast.buses.iter().filter(|b| b.out).nth(MAX_OUTS) {
        ok = false;
        if report {
            diags.push(Diagnostic::error(
                codes::BAD_OUT,
                over.span,
                msg!("E0424-many", name = over.name.clone(), max = MAX_OUTS),
            ));
        }
    }
    let mut params: Vec<Vec<(u16, BusValue)>> = Vec::with_capacity(ast.buses.len());
    for def in &ast.buses {
        let mut list = Vec::new();
        for p in &def.params {
            // `%out=名前` は出口へ送る `%bus=名前`（送り先が `#out` であることを確かめる）
            let out_send = p.name == "out";
            let name = if out_send {
                "bus"
            } else {
                p.name.strip_prefix("mix.").unwrap_or(&p.name)
            };
            let idx = is_mixer_name(name)
                .then(|| mixer_param_index(spec, name))
                .flatten();
            let Some(idx) = idx else {
                ok = false;
                if report {
                    diags.push(Diagnostic::error(
                        codes::UNKNOWN_PARAM,
                        p.span,
                        msg!("E0504-bus", name = p.name.clone()),
                    ));
                }
                continue;
            };
            if def.out && name == "bus" {
                // 出口の音は曲の外へ出るので、ほかのバスへは送らない
                ok = false;
                if report {
                    diags.push(Diagnostic::error(
                        codes::BAD_OUT,
                        p.span,
                        msg!("E0424-send", name = def.name.clone()),
                    ));
                }
                continue;
            }
            if out_send {
                match out_target(ast, p.word.as_deref(), p.value, p.span) {
                    Ok(k) => list.push((idx as u16, BusValue::Bus(k))),
                    Err(d) => {
                        ok = false;
                        if report {
                            diags.push(*d);
                        }
                    }
                }
                continue;
            }
            let value = match &p.word {
                Some(w) if name == "bus" => match ast.buses.iter().position(|b| &b.name == w) {
                    Some(k) => BusValue::Bus(k),
                    None => {
                        ok = false;
                        if report {
                            diags.push(undefined_bus(ast, w, p.span));
                        }
                        continue;
                    }
                },
                Some(_) => {
                    ok = false;
                    if report {
                        diags.push(Diagnostic::error(
                            codes::BAD_PARAM_SYNTAX,
                            p.span,
                            msg!("E0219-word", name = p.name.clone()),
                        ));
                    }
                    continue;
                }
                None => {
                    let info = &spec.params[idx];
                    if p.value < info.min || p.value > info.max {
                        ok = false;
                        if report {
                            diags.push(
                                Diagnostic::error(
                                    codes::OUT_OF_RANGE,
                                    p.span,
                                    msg!(
                                        "E0301-param",
                                        name = info.name,
                                        value = p.value,
                                        min = info.min,
                                        max = info.max
                                    ),
                                )
                                .with_suggestion(format!(
                                    "%{}={}",
                                    info.name,
                                    p.value.clamp(info.min, info.max)
                                )),
                            );
                        }
                        continue;
                    }
                    BusValue::Num(p.value)
                }
            };
            list.push((idx as u16, value));
        }
        params.push(list);
    }
    // 送る向きに並べる（送り先が後ろ）。送り先は 1 つなので、たどって深さを決める
    let target = |k: usize| -> Option<usize> {
        params[k].iter().rev().find_map(|(id, v)| match v {
            BusValue::Bus(t) if *id == bus_id as u16 => Some(*t),
            _ => None,
        })
    };
    let n = ast.buses.len();
    let mut depth = vec![0usize; n];
    for (k, d) in depth.iter_mut().enumerate() {
        // 自分から送り先をたどった長さ。n を超えたら循環
        let mut cur = k;
        let mut steps = 0;
        while let Some(t) = target(cur) {
            steps += 1;
            if steps > n {
                ok = false;
                if report {
                    diags.push(Diagnostic::error(
                        codes::BUS_CYCLE,
                        ast.buses[k].span,
                        msg!("E0423-cycle", name = ast.buses[k].name.clone()),
                    ));
                }
                break;
            }
            cur = t;
        }
        *d = steps;
    }
    if !ok {
        return None;
    }
    // 送り先までの段が多いものほど前（送り先は必ず送り元より段が少ない）。同じ段は書いた順
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by_key(|&k| (std::cmp::Reverse(depth[k]), k));
    Some(BusPlan {
        send_ids: vec![bus_id as u16],
        order,
        params,
    })
}

/// 定義していないバスを選んだ（E0422）。綴りの近いバスを案内する。
/// `%out=名前` の送り先（`ast.buses` の添字）。名前がない・定義がない・`#bus` の名前なら診断。
pub(super) fn out_target(
    ast: &Ast,
    word: Option<&str>,
    value: u32,
    span: Span,
) -> Result<usize, Box<Diagnostic>> {
    let outs: Vec<&str> = ast
        .buses
        .iter()
        .filter(|b| b.out)
        .map(|b| b.name.as_str())
        .collect();
    let not_out = |name: String| {
        let mut d = Diagnostic::error(codes::BAD_OUT, span, msg!("E0424-not-out", name = name));
        if let Some(n) = outs.first() {
            d = d.with_suggestion(format!("%out={n}"));
        }
        d
    };
    let Some(w) = word else {
        return Err(Box::new(not_out(value.to_string())));
    };
    match ast.buses.iter().position(|b| b.name == w) {
        Some(k) if ast.buses[k].out => Ok(k),
        Some(_) => Err(Box::new(not_out(w.to_string()))),
        None => {
            let mut d = Diagnostic::error(
                codes::UNDEFINED_BUS,
                span,
                msg!("E0422-undefined", name = w),
            );
            if let Some(n) = crate::nearest(w, &outs) {
                d = d.with_suggestion(format!("%out={n}"));
            }
            Err(Box::new(d))
        }
    }
}

pub(super) fn undefined_bus(ast: &Ast, word: &str, span: Span) -> Diagnostic {
    let names: Vec<&str> = ast.buses.iter().map(|b| b.name.as_str()).collect();
    let mut d = Diagnostic::error(
        codes::UNDEFINED_BUS,
        span,
        msg!("E0422-undefined", name = word),
    );
    if let Some(n) = crate::nearest(word, &names) {
        d = d.with_suggestion(format!("%bus={n}"));
    }
    d
}

impl BusPlan {
    /// トラックから送られるバスと、そこから送られるバス（足すバス）。
    pub(super) fn used(&self, events: &[Event]) -> Vec<bool> {
        let mut used = vec![false; self.params.len()];
        for e in events {
            if let EventKind::Param { id, value } = e.kind {
                if self.send_ids.contains(&id) && value >= BUS_REF {
                    if let Some(u) = used.get_mut((value - BUS_REF) as usize) {
                        *u = true;
                    }
                }
            }
        }
        // 送る向きの順に、使うバスの送り先も使う
        for &k in &self.order {
            if !used[k] {
                continue;
            }
            for (_, v) in &self.params[k] {
                if let BusValue::Bus(t) = v {
                    used[*t] = true;
                }
            }
        }
        used
    }
}

/// 使うバスの数を足してもトラックのミキサーが送れる数に収まるかを確かめる（`tracks` は層を含む今のトラックの数）。
/// 範囲つきの曲（`ranged`）は曲全体のミキサーで送るので、上限は送れるトラックの数（音源のチャンネルの数によらない）。
pub(super) fn check_room(
    plan: &BusPlan,
    used: &[bool],
    tracks: usize,
    spec: &SynthSpec,
    ranged: bool,
    span: Span,
    diags: &mut Vec<Diagnostic>,
) {
    let buses = used.iter().filter(|&&u| u).count();
    // チップの音源は、バスの隠れたトラックを音源のチャンネルの数を超えて足せる（ミキサーのトラックとしてだけ使う）
    #[cfg(track_mixer)]
    let max = if ranged || crate::synth::chipmix::takes_bus_tracks(spec) {
        MAX_BUS_TRACKS
    } else {
        spec.max_tracks.min(MAX_BUS_TRACKS)
    };
    #[cfg(not(track_mixer))]
    let max = if ranged {
        MAX_BUS_TRACKS
    } else {
        spec.max_tracks.min(MAX_BUS_TRACKS)
    };
    if buses > 0 && tracks + buses > max {
        diags.push(Diagnostic::error(
            codes::TOO_MANY_TRACKS,
            span,
            msg!(
                "E0503-bus",
                synth = spec.name,
                max = max,
                tracks = tracks,
                buses = buses
            ),
        ));
    }
    let _ = plan;
}

/// 使うバスを隠れたトラック（名前は `#バスの名前`）として曲の終わりに足し、`%bus=名前` をそのトラックの
/// 番号に置き換える。送られないバスは W0121（`report` が真のときだけ）。使う出口（`#out`）は、書いた順に
/// 名前と隠れたトラックの番号を `outs` に入れる（[`Song::outs`]）。
pub(super) fn apply(
    plan: &BusPlan,
    ast: &Ast,
    events: &mut Vec<Event>,
    names: &mut Vec<String>,
    outs: &mut Vec<SongOut>,
    report: bool,
    diags: &mut Vec<Diagnostic>,
) {
    let used = plan.used(events);
    // バスの定義の添字 → 隠れたトラックの番号（0 から）
    let mut track_of = vec![None; plan.params.len()];
    for &k in &plan.order {
        if used[k] {
            track_of[k] = Some(names.len());
            names.push(format!("#{}", ast.buses[k].name));
        } else if report {
            diags.push(Diagnostic::warning(
                codes::UNUSED_BUS,
                ast.buses[k].span,
                msg!("W0121-unused", name = ast.buses[k].name.clone()),
            ));
        }
    }
    for (k, def) in ast.buses.iter().enumerate() {
        if let (true, Some(t)) = (def.out, track_of[k]) {
            outs.push(SongOut {
                name: def.name.clone(),
                track: t as u8,
            });
        }
    }
    let to_value = |k: usize| track_of[k].map_or(0, |t| t as u32 + 1);
    for e in events.iter_mut() {
        if let EventKind::Param { id, value } = &mut e.kind {
            if plan.send_ids.contains(id) && *value >= BUS_REF {
                *value = to_value((*value - BUS_REF) as usize);
            }
        }
    }
    for &k in &plan.order {
        let Some(t) = track_of[k] else {
            continue;
        };
        for &(id, v) in &plan.params[k] {
            let value = match v {
                BusValue::Num(n) => n,
                BusValue::Bus(b) => to_value(b),
            };
            events.push(Event {
                tick: 0,
                track: t as u8,
                kind: EventKind::Param { id, value },
                span: ast.buses[k].span,
            });
        }
    }
    events.sort_by_key(|e| (e.tick, rank(&e.kind)));
}
