//! 取扱説明書 docs/guide/07-sfx.md の「効果音音源 sfx（レトロ系）」の例が動き、表が音源と一致することを確かめる。
#![cfg(feature = "sfx")]

use std::sync::Arc;

use pikopiko::synth::sfx::{generate, mutate, render_mono, Category, SfxParams};

fn chapter() -> &'static str {
    let guide = include_str!("../../../../docs/guide/07-sfx.md");
    let i = guide.find("## 効果音音源 sfx（レトロ系）").unwrap();
    let rest = &guide[i..];
    let end = rest[3..].find("\n## ").map_or(rest.len(), |e| e + 3);
    &rest[..end]
}

#[test]
fn section22_1_library() {
    let src = "#synth sfx\nA @0 o4 c4 @1 %freq=96 c4 @2 o3 c2";
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty());
    let song = Arc::new(song.unwrap());
    let mut player = pikopiko::synth::player(song.clone(), 48_000);
    let mut buf = vec![[0.0f32; 2]; 512];
    player.render(&mut buf);
    let pcm = pikopiko::synth::render(&song, 48_000, 0);
    assert!(!pcm.is_empty());

    let p = generate(Category::Laser, 42);
    let q = mutate(&p, 7, 30);
    let mut buf = [0i16; 48_000];
    let n = render_mono(&q, 48_000, &mut buf);
    assert!(n > 0);
    let text = q.to_text();
    assert_eq!(SfxParams::parse(&text).unwrap(), q);
}

#[test]
fn section22_examples_compile() {
    for src in [
        "#synth sfx\nA @0 o4 c4\nB @1 %freq=96 %flange=20 r4 c4\nC @2 o3 r2 c2",
        "#synth sfx\n$laser_heavy = @1 %wave=1 %freq=92 %slide=58 %min_freq=30 %sustain=20 %decay=30 %flange=25 %flange_sweep=70\nA $laser_heavy %vol=40 o4 c4 d4 e4",
    ] {
        let (song, diags) = pikopiko::synth::compile(src);
        assert!(diags.is_empty(), "{diags:?}");
        assert!(song.is_some());
    }
    // 例のマクロはプリセットと同じ
    let p = pikopiko::synth::sfx::presets::find("laser_heavy").unwrap();
    assert!(chapter().contains(&p.macro_line()));
}

#[test]
fn section22_tables_match_the_synth() {
    let ch = chapter();
    for t in pikopiko::synth::sfx::SFX.tones {
        assert!(ch.contains(&format!("| `@{}` |", t.id)), "@{}", t.id);
    }
    // 合成エンジンのパラメータは表に 1 行ずつある。トラックのミキサーのパラメータは va の章の表に任せ、
    // `master` だけ既定が違うので表に載せる。
    let spec = &pikopiko::synth::sfx::SFX;
    let own = spec.params.iter().take(pikopiko::synth::sfx::id::COUNT);
    let master = spec.params.iter().filter(|p| p.name == "master");
    for p in own.chain(master) {
        assert!(
            ch.contains(&format!("| `{}` | {}〜{} |", p.name, p.min, p.max)),
            "{}",
            p.name
        );
    }
    for p in pikopiko::synth::sfx::presets::PRESETS {
        assert!(ch.contains(&format!("`{}`", p.name)), "{}", p.name);
    }
}
