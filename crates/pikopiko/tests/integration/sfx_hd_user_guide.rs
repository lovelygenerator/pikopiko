//! 取扱説明書 docs/guide/07-sfx.md の「効果音音源 sfx-hd（現代系）」の例が動き、表が音源と一致することを確かめる。
#![cfg(feature = "sfx-hd")]

use pikopiko::synth::sfx_hd::{generate, mutate, render, Category, HdParams};

fn chapter() -> &'static str {
    let guide = include_str!("../../../../docs/guide/07-sfx.md");
    let i = guide.find("## 効果音音源 sfx-hd（現代系）").unwrap();
    let rest = &guide[i..];
    let end = rest[3..].find("\n## ").map_or(rest.len(), |e| e + 3);
    &rest[..end]
}

#[test]
fn section23_1_library() {
    let src = "#synth sfx-hd\nA @0 o4 c4 @2 o3 c2";
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty());
    let pcm = pikopiko::synth::render(&song.unwrap(), 48_000, 0);
    assert!(!pcm.is_empty());
    let p = mutate(&generate(Category::Blaster, 42), 7, 30);
    let stereo = render(&p, 48_000);
    assert!(!stereo.is_empty());
    let text = p.to_text();
    assert_eq!(HdParams::parse(&text).unwrap(), p);
}

#[test]
fn section23_examples_compile() {
    let ex = "#synth sfx-hd\nA @1 o4 c8 c8 c4\nB @2 o3 r2 c2\nC @0 %l1_pend=52 %drive=50 r4 c4";
    let (_, diags) = pikopiko::synth::compile(ex);
    assert!(diags.is_empty(), "{diags:?}");
    let p = pikopiko::synth::sfx_hd::presets::find("hd_explosion_big").unwrap();
    assert!(chapter().contains(&p.macro_line()));
    let (_, diags) = pikopiko::synth::compile(&format!(
        "#synth sfx-hd\n{}\nA $hd_explosion_big o3 c1",
        p.macro_line()
    ));
    assert!(diags.is_empty(), "{diags:?}");
}

#[test]
fn section23_tables_match_the_synth() {
    let ch = chapter();
    for t in pikopiko::synth::sfx_hd::SFX_HD.tones {
        assert!(ch.contains(&format!("| `@{}` |", t.id)), "@{}", t.id);
    }
    // 音源の自分のパラメータは表に 1 行ずつある。トラックのミキサーのパラメータは
    // va の章の表に任せ、`master` だけ既定が違うので表に載せる。
    let spec = &pikopiko::synth::sfx_hd::SFX_HD;
    let own = spec.params.iter().take(pikopiko::synth::sfx_hd::COUNT);
    let master = spec.params.iter().filter(|p| p.name == "master");
    for p in own.chain(master) {
        let name = match p.name.split_once('_') {
            Some((l, rest)) if l.len() == 2 && l.starts_with('l') => format!("lN_{rest}"),
            _ => p.name.to_string(),
        };
        let row = format!("| `{name}` | {}〜{} | {} |", p.min, p.max, p.default);
        assert!(ch.contains(&row), "{row}");
    }
    for p in pikopiko::synth::sfx_hd::presets::PRESETS {
        assert!(ch.contains(&format!("`{}`", p.name)), "{}", p.name);
    }
}
