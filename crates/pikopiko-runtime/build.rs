//! `locales/*.ftl`（エラーの文）を静的な表にする（`text::table::CATALOGS`）。
fn main() {
    pikopiko_textgen::generate("locales", "text.rs");
}
