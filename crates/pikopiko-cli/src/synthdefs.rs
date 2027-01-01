//! 定義ファイル（TOML）から派生音源を作って登録する：`--synth-def`・`PIKOPIKO_SYNTHS`。
//!
//! 何のためにあるか：コア（`pikopiko::synth::derived`）は [`SynthDef`] を音源にして一覧へ入れるだけで、
//! ファイルの形式は知らない。TOML の読み込みはここ（CLI・MCP 側）に置く（音色集の `tones` と同じ分担）。
//! 派生音源は土台の音源と同じ音で、変えるのはチャンネル数・使える音色・パラメータの範囲だけ。
//!
//! ファイルの形（1 ファイルに `[[synth]]` を何個でも）：
//! ```toml
//! [[synth]]
//! name = "mygame"          # #synth mygame
//! base = "basic"           # 土台の音源（機能で入れた静的な一覧のもの）
//! channels = 4             # 省くと土台と同じ
//! tones = [0, 1, 2]        # 使える音色（@n）。省くと土台と同じ
//! [synth.description]      # 言語ごとの説明（なくてもよい）
//! ja = "…"
//! [[synth.params]]         # 書くと、書かなかったパラメータは土台の既定値に固定される
//! name = "pan"
//! min = 0                  # 省くと土台の値
//! max = 15
//! default = 8
//! ```
//!
//! 登録は音源の一覧が使われはじめる前（プログラムの最初）に行う。

use std::path::{Path, PathBuf};

use pikopiko::synth::derived::{DeriveError, ParamDef, SynthDef};

/// 定義ファイルを読めなかった・登録できなかった理由。表示の文は呼ぶ側が言語に合わせて作る。
#[derive(Debug)]
#[non_exhaustive]
pub enum SynthDefsError {
    /// ファイルを読めない（パス、入出力のエラー）。
    Read(PathBuf, std::io::Error),
    /// TOML として読めない。
    BadToml(PathBuf),
    /// 必須の項目がない・形が違う（パス、項目の名前）。
    Field(PathBuf, &'static str),
    /// 音源として登録できない（パス、名前、理由）。
    Derive(PathBuf, String, DeriveError),
}

impl SynthDefsError {
    /// 文のキーの後ろの部分と、文に入れる値（`path` など）。キーは呼ぶ側が `cli-err-synthdef-`・
    /// `mcp-err-synthdef-`・`lsp-err-synthdef-` を前に付ける。入出力のエラーの文は `io`、派生音源の誤りの文は
    /// `derive` が、呼ぶ側の言語で作る（派生音源の誤りの文は本体の文の表にあり、使う側の上書きも効く。
    /// 文は 1 か所にし、種類を足しても実行ファイルの文を足さなくてよいようにする）。
    pub fn parts(
        &self,
        io: impl Fn(&std::io::Error) -> String,
        derive: impl Fn(&DeriveError) -> String,
    ) -> (&'static str, Vec<(&'static str, String)>) {
        let p = |path: &Path| ("path", path.display().to_string());
        match self {
            Self::Read(path, e) => ("read", vec![p(path), ("error", io(e))]),
            Self::BadToml(path) => ("toml", vec![p(path)]),
            Self::Field(path, f) => ("field", vec![p(path), ("field", (*f).to_string())]),
            Self::Derive(path, name, d) => (
                "derive",
                vec![p(path), ("name", name.clone()), ("error", derive(d))],
            ),
        }
    }
}

/// 整数の項目（なければ `None`、整数でなければ誤り）。
fn opt_u32(t: &toml::Table, key: &'static str, path: &Path) -> Result<Option<u32>, SynthDefsError> {
    match t.get(key) {
        None => Ok(None),
        Some(v) => v
            .as_integer()
            .and_then(|n| u32::try_from(n).ok())
            .map(Some)
            .ok_or_else(|| SynthDefsError::Field(path.to_path_buf(), key)),
    }
}

/// 定義ファイル 1 つの `[[synth]]` を全部読む（登録はしない）。
pub fn load_file(path: &Path) -> Result<Vec<SynthDef>, SynthDefsError> {
    let text =
        std::fs::read_to_string(path).map_err(|e| SynthDefsError::Read(path.to_path_buf(), e))?;
    let table: toml::Table = text
        .parse()
        .map_err(|_| SynthDefsError::BadToml(path.to_path_buf()))?;
    let field = |f: &'static str| SynthDefsError::Field(path.to_path_buf(), f);
    let list = table
        .get("synth")
        .and_then(|v| v.as_array())
        .ok_or_else(|| field("synth"))?;
    let mut defs = Vec::new();
    for item in list {
        let t = item.as_table().ok_or_else(|| field("synth"))?;
        let str_of = |k: &'static str| {
            t.get(k)
                .and_then(|v| v.as_str())
                .map(str::to_string)
                .ok_or_else(|| field(k))
        };
        let mut def = SynthDef::default()
            .with_name(str_of("name")?)
            .with_base(str_of("base")?);
        if t.contains_key("channels") {
            def.channels =
                Some(opt_u32(t, "channels", path)?.ok_or_else(|| field("channels"))? as usize);
        }
        if let Some(v) = t.get("tones") {
            let arr = v.as_array().ok_or_else(|| field("tones"))?;
            let mut tones = Vec::new();
            for n in arr {
                let n = n
                    .as_integer()
                    .and_then(|n| u8::try_from(n).ok())
                    .ok_or_else(|| field("tones"))?;
                tones.push(n);
            }
            def.tones = Some(tones);
        }
        if let Some(v) = t.get("params") {
            let arr = v.as_array().ok_or_else(|| field("params"))?;
            let mut params = Vec::new();
            for p in arr {
                let p = p.as_table().ok_or_else(|| field("params"))?;
                params.push(
                    ParamDef::default()
                        .with_name(
                            p.get("name")
                                .and_then(|v| v.as_str())
                                .map(str::to_string)
                                .ok_or_else(|| field("params.name"))?,
                        )
                        .with_min(opt_u32(p, "min", path)?)
                        .with_max(opt_u32(p, "max", path)?)
                        .with_default(opt_u32(p, "default", path)?),
                );
            }
            def.params = Some(params);
        }
        if let Some(d) = t.get("description").and_then(|v| v.as_table()) {
            def.description = d
                .iter()
                .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string())))
                .collect();
        }
        defs.push(def);
    }
    Ok(defs)
}

/// `--synth-def` の指定と、環境変数 `PIKOPIKO_SYNTHS`（OS のパス区切り）の定義ファイルを全部読んで
/// 登録する。音源の一覧が使われはじめる前に呼ぶ。
pub fn register_all(args: &[String], env: Option<&std::ffi::OsStr>) -> Result<(), SynthDefsError> {
    let mut files: Vec<PathBuf> = args.iter().map(PathBuf::from).collect();
    if let Some(v) = env {
        files.extend(std::env::split_paths(v).filter(|p| !p.as_os_str().is_empty()));
    }
    for f in files {
        for def in load_file(&f)? {
            let name = def.name.clone();
            pikopiko::synth::derived::register(&def)
                .map_err(|e| SynthDefsError::Derive(f.clone(), name, e))?;
        }
    }
    Ok(())
}

/// Registers the definition files from `--synth-def` and `PIKOPIKO_SYNTHS`, with a localized error.
///
/// `--synth-def` の指定 `args` と環境変数 `PIKOPIKO_SYNTHS` の定義ファイルを [`register_all`] で
/// 登録する。読めなければ、`prefix`（`cli-err-synthdef-` など）に誤りのキーを続けた表示の言語の文。
/// 3 つの実行ファイルが、環境変数の読み方と文の作り方を同じにするための口。
pub fn register_from_env(
    args: &[String],
    texts: &crate::text::Texts,
    prefix: &str,
) -> Result<(), String> {
    let env = std::env::var_os("PIKOPIKO_SYNTHS");
    register_all(args, env.as_deref()).map_err(|e| {
        let (key, vals) = e.parts(|io| texts.io_error(io), |d| texts.error(d));
        texts.tr_parts(prefix, key, &vals)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(name: &str, body: &str) -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("pikopiko-synthdef-{name}-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&d);
        let f = d.join("synths.toml");
        std::fs::write(&f, body).unwrap();
        f
    }

    #[test]
    fn reads_every_item() {
        let f = write(
            "ok",
            "[[synth]]\nname=\"a\"\nbase=\"basic\"\nchannels=3\ntones=[0,1]\n[synth.description]\nja=\"x\"\n[[synth.params]]\nname=\"pan\"\nmin=2\nmax=9\n",
        );
        let defs = load_file(&f).unwrap();
        assert_eq!(defs.len(), 1);
        assert_eq!(defs[0].channels, Some(3));
        assert_eq!(defs[0].tones, Some(vec![0, 1]));
        assert_eq!(defs[0].params.as_ref().unwrap()[0].max, Some(9));
        assert_eq!(
            defs[0].description,
            vec![("ja".to_string(), "x".to_string())]
        );
    }

    #[test]
    fn reports_missing_and_bad_fields() {
        let f = write("bad", "[[synth]]\nname=\"a\"\n");
        assert!(matches!(
            load_file(&f),
            Err(SynthDefsError::Field(_, "base"))
        ));
        let f = write("badtoml", "[[synth\n");
        assert!(matches!(load_file(&f), Err(SynthDefsError::BadToml(_))));
        let f = write("ch", "[[synth]]\nname=\"a\"\nbase=\"basic\"\nchannels=-1\n");
        assert!(matches!(
            load_file(&f),
            Err(SynthDefsError::Field(_, "channels"))
        ));
    }
}
