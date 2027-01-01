//! 任意の入力でパニックしないことを確かめる（cargo-fuzz の代わりの簡易版。決定的な乱数を使う）。

use std::sync::Arc;

use pikopiko::{compile_with_diagnostics, parse, Player};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        // xorshift64*
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
}

const ALPHABET: &[&str] = &[
    "A ",
    "B ",
    "\n",
    "\nA ",
    "c",
    "d",
    "e",
    "f",
    "g",
    "a",
    "b",
    "r",
    "o",
    "l",
    "t",
    "v",
    "q",
    "@",
    "+",
    "-",
    "#",
    ".",
    "&",
    "^",
    ">",
    "<",
    "[",
    "]",
    "|",
    "$",
    "$m",
    "$m = ",
    "$f(x) = ",
    "$f(",
    "$x",
    "${x}",
    "(",
    ")",
    ",",
    "'",
    "]:3",
    "]:+2",
    "=",
    " ",
    "0",
    "1",
    "2",
    "4",
    "8",
    "16",
    "3",
    "255",
    "999",
    "99999999999",
    ";",
    "C",
    "Z",
    "あ",
    "\t",
    "\r\n",
    "%env=1",
    "%env_shape=",
    "%noise=9",
    "%",
    "%x=4294967296",
    "\n#synth ay",
    "@2",
];

const HEADERS: &[&str] = &[
    "",
    "#synth ay\n",
    "#dialect classic\n",
    "#synth ym2149 pan=abc\n#dialect classic-reversed\n",
    "#synth ay clock=100000\n",
];

#[test]
fn random_inputs_do_not_panic() {
    let mut rng = Rng(0x1234_5678_9abc_def0);
    for _ in 0..3000 {
        let n = (rng.next() % 40) as usize;
        let mut s = String::from(HEADERS[(rng.next() % HEADERS.len() as u64) as usize]);
        s.push_str("A ");
        for _ in 0..n {
            s.push_str(ALPHABET[(rng.next() % ALPHABET.len() as u64) as usize]);
        }
        let _ = parse(&s);
        if let (Some(song), _) = compile_with_diagnostics(&s) {
            let mut p = Player::new(Arc::new(song), 8000);
            let mut buf = [[0.0f32; 2]; 64];
            for _ in 0..4 {
                p.render(&mut buf);
            }
            assert!(buf.iter().all(|f| f[0].is_finite() && f[0].abs() <= 1.0));
        }
    }
}

#[test]
fn random_bytes_do_not_panic() {
    let mut rng = Rng(42);
    for _ in 0..2000 {
        let n = (rng.next() % 64) as usize;
        let bytes: Vec<u8> = (0..n).map(|_| rng.next() as u8).collect();
        let s = String::from_utf8_lossy(&bytes);
        let _ = compile_with_diagnostics(&s);
    }
}
