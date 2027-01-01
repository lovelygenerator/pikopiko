//! 本体 `pikopiko` のテスト（`va` 以外）を 1 つの実行ファイルにまとめたもの。
//!
//! 何のためにあるか：`tests/` の直下のファイルは 1 つずつ別の実行ファイルになり、どれも本体と依存を丸ごと
//! リンクする。1 本あたり数十 MB になり、機能の組み合わせごとに作り直すので、ディスクとリンクの時間を
//! 大きく使っていた。テストの中身は変えずに、1 つずつのファイルをこのディレクトリのモジュールにして
//! 1 回だけリンクする（`va` のテストは `tests/va/` に同じ形でまとめてある）。
//!
//! 約束：
//! - 新しいテストは、ふつうはこのディレクトリにファイルを足し、下に `mod` を 1 行足す。
//! - 同じプロセスでは成り立たないテストはここに入れず、`tests/<名前>.rs` に別の実行ファイルとして置く：
//!   確保を数えるアロケータ（`#[global_allocator]`、実行ファイルに 1 つしか置けない）を使うもの、
//!   プロセスで共有する表がまだ作られていないことを確かめるもの、別のスレッドが進むのを時間で待つもの
//!   （ほかの重いテストと並ぶと遅れて落ちうる）。
//! - 環境変数を書き換えるテストは置かない（同じプロセスの中で並んで走るため）。
//! - ファイルの先頭の `#![cfg(feature = …)]` はそのまま効く。クレートのファイルを `include_str!` で
//!   読むときは、このディレクトリから見た相対パス（`../../src/…`）で書く。
//! - モジュールの名前は依存のクレートの名前と重ねない（`serde` のテストは `serde_support`）。
//! - 音のハッシュは `tests/support/sound_hash.rs`（ほかの実行ファイルと共有）を `sound_hash` として読み込み、
//!   `crate::sound_hash::hash` で使う。
//!
//! 1 つのモジュールだけを走らせるには `cargo test -p pikopiko --all-features --test integration <モジュール名>::`。

#[path = "../support/sound_hash.rs"]
mod sound_hash;

mod analysis;
mod apu2a03_sfx;
mod arp;
mod basic_demos;
mod binary;
mod binary_transpose;
mod chip_library;
mod chip_mixer;
mod chip_tracks;
mod chord;
mod complete;
mod custom_synth_guide;
mod dialect;
mod duty;
mod duty_binary;
mod edit;
mod effects;
mod energy;
mod envelope;
mod expand;
mod format;
mod frame;
mod fuzz_smoke;
mod gate;
mod guide_en;
mod include;
mod kira_sound;
mod lang;
mod language;
mod localization;
mod loop_for_bars;
mod loop_point;
mod loop_until;
mod macro_args;
mod markers;
mod messages;
mod meta;
mod mixer;
mod mixer_errors;
mod multi_synth;
mod ornament;
mod param_ramp;
mod parser;
mod peak_warnings;
mod player;
mod player_latency;
mod report;
mod report_song;
mod robustness;
mod roll;
mod sample_directive;
mod sequencer_control;
mod serde_support;
mod sfx;
mod sfx_determinism;
mod sfx_hd;
mod sfx_hd_determinism;
mod sfx_hd_library;
mod sfx_hd_param;
mod sfx_hd_user_guide;
mod sfx_interrupt;
mod sfx_library;
mod sfx_param;
mod sfx_runtime;
mod sfx_user_guide;
mod shot;
mod spec_copy;
mod spec_examples;
mod swing;
mod synth;
mod timbre;
mod tone;
mod tone_file_comments;
mod tone_motion;
mod track_activity;
mod track_channels;
mod transpose;
mod user_guide;
mod user_library;
mod vgm;
mod vocoder;
mod voice;
mod voice_synth;
mod wave;
mod wave_synths;
