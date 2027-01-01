//! `va` 音源のテストを 1 つの実行ファイルにまとめたもの。
//!
//! 何のためにあるか：`tests/` の直下のファイルは 1 つずつ別の実行ファイルになり、どれも本体のクレートと
//! 依存を丸ごとリンクする。`va` のテストは 60 本を超え、リンクの時間とディスク（最適化しないビルドで
//! 1 本あたり数十 MB）が pre-commit の時間の大きな部分を占めていた。ここでは、テストの中身は変えずに、
//! 1 つずつのファイルをこのディレクトリのモジュールにして 1 回だけリンクする。
//!
//! 約束：
//! - 新しい `va` のテストは、このディレクトリにファイルを足し、下に `mod` を 1 行足す。
//! - 同じプロセスでは成り立たないテストはここに入れず、`tests/va_<名前>.rs` に別の実行ファイルとして置く：
//!   確保を数えるアロケータ（`#[global_allocator]`、実行ファイルに 1 つしか置けない）を使う
//!   `va_realtime.rs`、プロセスで共有する表がまだ作られていないことを確かめる `va_lazy_*.rs`
//!   （ほかのテストが先に表を作ると成り立たない）。
//! - 環境変数を書き換えるテストは置かない（同じプロセスの中で並んで走るため）。
//! - ファイルの先頭の `#![cfg(feature = …)]` はそのまま効く（`sfx-hd` も要るテストなど）。
//!   クレートの外のファイルを `include_str!` で読むときは、このディレクトリから見た相対パス
//!   （`../../songs/…`）で書く。
//! - テストが共有する補助（標本化周波数 `SR`・書き出し `render`・差の最大 `max_diff`）は `util` に置き、
//!   `use super::util::…` で使う。音のハッシュは `tests/support/sound_hash.rs`（ほかの実行ファイルと共有）を
//!   `sound_hash` として読み込む。
//!
//! 1 つのモジュールだけを走らせるには `cargo test -p pikopiko --features va --test va <モジュール名>::`。
#![cfg(feature = "va")]

#[path = "../support/sound_hash.rs"]
mod sound_hash;
mod util;

mod additive;
mod block;
mod brass;
mod bus;
mod chord;
mod delay_ext;
mod determinism;
mod drive;
mod dx7;
mod effects;
mod ensemble;
mod eq;
mod expression;
mod filter_ext;
mod fm;
mod fm_unison;
mod fmx;
mod formant;
mod fshift_fb;
mod future_bass;
mod fx_c;
mod fx_more;
mod gate_hold;
mod general;
mod granular;
mod granular_src;
mod guitar;
mod harmonizer;
mod layers;
mod library;
mod mbc;
mod mod_env;
mod modmatrix;
mod modulation;
mod multi_synth;
mod named_bus;
mod osc2_ext;
mod param;
mod pedal;
mod pitch_glide;
mod poly;
mod preset_defs;
mod reed;
mod reverb_types;
mod rrev;
mod sample;
mod sampler;
mod shot;
mod silence;
mod song_out;
mod step_mseg;
mod string;
mod strings;
mod stutter;
mod superpulse;
mod supersaw_quality;
mod tape;
mod timpani;
mod tone_common;
mod tone_quality;
mod tube;
mod user_guide;
mod velocity;
mod violin;
mod wavetable;
mod wavetable_define;
mod wavetable_import;
