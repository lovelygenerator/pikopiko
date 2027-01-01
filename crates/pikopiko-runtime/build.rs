//! ビルドの前に作るもの：
//!
//! - `locales/*.ftl`（エラーの文）を静的な表にする（`text::table::CATALOGS`）。
//! - 機能の組み合わせに付けた名前（cfg）を出す。

/// 機能の組み合わせの名前と、その名前が立つ機能（どれか 1 つでも入っていれば立つ）。
///
/// 何のためにあるか：同じ機能の並びを `#[cfg(any(…))]` として何か所にも手で書くと、音源を足したときに一部だけ
/// 直し忘れて並びがずれる。並びをここ 1 か所に置き、コードでは名前（`#[cfg(mixing_chip)]`）で書く。
const FEATURE_CFGS: &[(&str, &[&str])] = &[
    // チャンネルを混ぜるチップの音源（`synth::common` の `mix`・`spread` を使う）。ブザーは 1 音に切り替えるので入らない
    (
        "mixing_chip",
        &["ay", "sn76489", "apu2a03", "scc", "dmg", "fm4", "pcm"],
    ),
];

/// [`FEATURE_CFGS`] の名前を、知っている cfg として届け（`rustc-check-cfg`）、立つものを立てる（`rustc-cfg`）。
fn feature_cfgs() {
    for (name, features) in FEATURE_CFGS {
        println!("cargo:rustc-check-cfg=cfg({name})");
        let on = features.iter().any(|f| {
            let var = format!("CARGO_FEATURE_{}", f.to_uppercase().replace('-', "_"));
            std::env::var_os(var).is_some()
        });
        if on {
            println!("cargo:rustc-cfg={name}");
        }
    }
}

fn main() {
    pikopiko_textgen::generate("locales", "text.rs");
    feature_cfgs();
}
