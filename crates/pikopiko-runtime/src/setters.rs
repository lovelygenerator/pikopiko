//! 設定の型に `with_…` を足すマクロ（クレートの中の部品。`#[doc(hidden)]` で公開の説明には出さない）。
//!
//! 何のためにあるか：使う側が作る設定の型（`CompileOptions`・`PlayOptions` など）は、項目が増えても
//! 使う側のコードが壊れないよう `#[non_exhaustive]` にしてある。`#[non_exhaustive]` の型はクレートの外で
//! 構造体リテラルも `..Default::default()` も使えないので、`Default::default()` から `with_項目(値)` で
//! つないで作れるようにする。項目ごとに同じ形の関数を手で書くと数が多い（数十）ので、ここで作る。
//!
//! 形：`with_setters!(impl 型 { with_名前 => 項目: 型, … })`（借用を持つ型は `impl<'a> 型<'a> { … }`。寿命は 1 つまで）。関数名は Rust の `macro_rules!` で
//! つなげないので、呼ぶ側で書く。作る関数は値を受け取って書き換えた値を返す（`#[must_use]`）。
//! `pikopiko-runtime` に置くのは、本体・CLI・Wasm のクレートから同じものを使うため（`no_std` でも使える）。

/// 項目ごとに `with_…` を作る。[モジュールの説明](self) を参照。
#[doc(hidden)]
#[macro_export]
macro_rules! with_setters {
    (impl<$lt:lifetime> $ty:ty { $($method:ident => $field:ident : $fty:ty),* $(,)? }) => {
        impl<$lt> $ty {
            $(
                #[doc = concat!("`", stringify!($field), "` を変えた値を返す（項目の意味は型の項目の説明を参照）。")]
                #[must_use]
                pub fn $method(mut self, value: $fty) -> Self {
                    self.$field = value;
                    self
                }
            )*
        }
    };
    (impl $ty:ty { $($method:ident => $field:ident : $fty:ty),* $(,)? }) => {
        impl $ty {
            $(
                #[doc = concat!("`", stringify!($field), "` を変えた値を返す（項目の意味は型の項目の説明を参照）。")]
                #[must_use]
                pub fn $method(mut self, value: $fty) -> Self {
                    self.$field = value;
                    self
                }
            )*
        }
    };}
