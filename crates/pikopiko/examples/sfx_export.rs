//! カテゴリのプリセット・`presets` のマクロ・ランダム生成した音を、WAV に書き出す（聴いて確かめる用）。
//!
//! `cargo run -p pikopiko --example sfx_export --features sfx -- 出力先のフォルダ [シード]`
//!
//! 書き出すもの：`cat_<カテゴリ>.wav`（`@n` のまま）、`preset_<名前>.wav`、
//! `gen_<カテゴリ>_<シード>.wav`（ランダム生成）。ランダム生成のパラメータは標準出力に
//! `@n %名前=値 …` の形で出すので、気に入ったものは MML にそのまま貼れる。

use std::path::PathBuf;

use pikopiko::synth::sfx::{generate, render_vec, Category};

const SR: u32 = 44_100;

fn write(dir: &std::path::Path, name: &str, mono: &[i16]) {
    let stereo: Vec<[f32; 2]> = mono
        .iter()
        .map(|&s| {
            let f = s as f32 / 32768.0;
            [f, f]
        })
        .collect();
    let path = dir.join(format!("{name}.wav"));
    std::fs::write(&path, pikopiko::export::wav::encode_pcm16(&stereo, SR)).unwrap();
}

fn main() {
    let mut args = std::env::args().skip(1);
    let dir = PathBuf::from(args.next().unwrap_or_else(|| "sfx-wav".into()));
    let seed: u64 = args.next().and_then(|s| s.parse().ok()).unwrap_or(1);
    std::fs::create_dir_all(&dir).unwrap();
    for c in Category::ALL {
        write(
            &dir,
            &format!("cat_{}", c.name()),
            &render_vec(&c.preset(), SR),
        );
        for s in seed..seed + 3 {
            let p = generate(c, s);
            println!("gen_{}_{s}: {}", c.name(), p.to_text());
            write(&dir, &format!("gen_{}_{s}", c.name()), &render_vec(&p, SR));
        }
    }
    for p in pikopiko::synth::sfx::presets::PRESETS {
        let src = format!("#synth sfx\n{}\nA v15 ${} o4 c4", p.macro_line(), p.name);
        let (song, diags) = pikopiko::synth::compile(&src);
        assert!(diags.is_empty(), "{diags:?}");
        let pcm = pikopiko::synth::render(&song.unwrap(), SR, 0);
        let mono: Vec<i16> = pcm.iter().map(|f| (f[0] * 32768.0) as i16).collect();
        write(&dir, &format!("preset_{}", p.name), &mono);
    }
    eprintln!("wrote {}", dir.display());
}
