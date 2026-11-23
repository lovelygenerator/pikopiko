//! すべてのプリセットのマクロの定義を出す（曲の先頭に貼る用）。
//! `cargo run -p pikopiko --example va_macros --features va`
fn main() {
    println!("{}", pikopiko::synth::va::presets::all_macro_lines());
}
