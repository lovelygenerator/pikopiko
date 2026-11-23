//! `va` のプリセットを全部、種類ごとの試聴フレーズで鳴らして測り、表にする（音色をまとめて調整するとき用）。
//! `cargo run -p pikopiko --example va_tone_report --features va [-- 書き出すフォルダ]`
//!
//! フォルダを渡すと、プリセットごとの試聴の WAV（`<名前>.wav`）も書き出す。
//! プリセットの種類から測る種類を決める：ギター・弦楽器・声は `lead`、ドラムは名前で
//! `kick`・`snare`（クラップを含む）・`hat`（ライドを含む）・`crash`・`tom` に分ける（`synth::tones::preset_category`）。
//! 最後の列は、同じ種類のほかのプリセットと音色集の音色のうち最も近いもの（似すぎなら `!`）。
use pikopiko::report::tone;
use pikopiko::synth::tones as library;
use pikopiko::synth::va::{presets::PRESETS, VA};

const SR: u32 = 48_000;

fn main() {
    let dir = std::env::args().nth(1);
    println!("| 名前 | 種類 | loud | peak | attack | sustain | tail | low | high | harm | mono_loss | width | gain_db | 外れた項目 | 最も近い |");
    println!(
        "| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |"
    );
    for p in PRESETS {
        let c = library::preset_category(p);
        let mut r = match tone::audition(c, "va", p.body, SR) {
            Ok(r) => r,
            Err(d) => {
                println!("| {} | {} | 誤り: {d:?} |", p.name, c.name());
                continue;
            }
        };
        // 自分（距離 0）を除いた最も近い相手
        library::compare(&mut r, &VA, SR, 2);
        let near = r
            .similar
            .iter()
            .find(|s| s.name != p.name)
            .map_or(String::new(), |s| {
                format!(
                    "{} {:.3}{}",
                    s.name,
                    s.distance,
                    if s.too_close { " !" } else { "" }
                )
            });
        let m = &r.metrics;
        let out: Vec<&str> = r.deviations.iter().map(|d| d.metric.name()).collect();
        println!(
            "| {} | {} | {:.1} | {:.1} | {} | {:.2} | {:.2} | {:.2} | {:.2} | {} | {:.1} | {:.2} | {:+.1} | {} | {} |",
            p.name,
            c.name(),
            m.loud_db,
            m.peak_db,
            m.attack_ms,
            m.sustain,
            m.tail_s,
            m.low,
            m.high,
            m.harm.map_or("-".into(), |h| format!("{h:.2}")),
            m.mono_loss_db,
            m.width,
            r.gain_db.unwrap_or(0.0),
            out.join(" "),
            near
        );
        if let Some(dir) = &dir {
            let wav = pikopiko::export::wav::encode_pcm16(&r.samples, SR);
            std::fs::write(format!("{dir}/{}.wav", p.name), wav).expect("WAV を書き出せない");
        }
    }
}
