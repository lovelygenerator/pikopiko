//! カテゴリのプリセット・`presets` のマクロ・ランダム生成した音を、WAV に書き出す（聴いて確かめる用）。
//!
//! `cargo run -p pikopiko --example sfx_hd_export --features sfx-hd -- 出力先のフォルダ [シード]`
//!
//! ランダム生成のパラメータは標準出力に `@n %名前=値 …` の形で出すので、MML にそのまま貼れる。

use std::path::PathBuf;

use pikopiko::synth::sfx_hd::{generate, render, Category};

const SR: u32 = 44_100;

fn write(dir: &std::path::Path, name: &str, pcm: &[[f32; 2]]) {
    let path = dir.join(format!("{name}.wav"));
    std::fs::write(&path, pikopiko::export::wav::encode_pcm16(pcm, SR)).unwrap();
}

fn main() {
    let mut args = std::env::args().skip(1);
    let dir = PathBuf::from(args.next().unwrap_or_else(|| "sfx-hd-wav".into()));
    let seed: u64 = args.next().and_then(|s| s.parse().ok()).unwrap_or(1);
    std::fs::create_dir_all(&dir).unwrap();
    for c in Category::ALL {
        write(&dir, &format!("cat_{}", c.name()), &render(&c.preset(), SR));
        for s in seed..seed + 3 {
            let p = generate(c, s);
            println!("gen_{}_{s}: {}", c.name(), p.to_text());
            write(&dir, &format!("gen_{}_{s}", c.name()), &render(&p, SR));
        }
    }
    for p in pikopiko::synth::sfx_hd::presets::PRESETS {
        let src = format!("#synth sfx-hd\n{}\nA v15 ${} o4 c4", p.macro_line(), p.name);
        let (song, diags) = pikopiko::synth::compile(&src);
        assert!(diags.is_empty(), "{diags:?}");
        write(
            &dir,
            &format!("preset_{}", p.name),
            &pikopiko::synth::render(&song.unwrap(), SR, 0),
        );
    }
    eprintln!("wrote {}", dir.display());
}
