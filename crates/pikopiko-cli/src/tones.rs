//! 利用者の音色集（フォルダー）を読む：`pikopiko-tones.toml` と種類ごとの `<種類>.mml`。
//!
//! 何のためにあるか：コア（`pikopiko::synth::tones::user`）は音色集を `#include "@名前/種類"` に
//! 結びつけるだけで、ファイルの形式は知らない。TOML の読み込みはここ（CLI 側）に置く。
//!
//! フォルダーの形：
//! ```toml
//! name = "mytones"        # @mytones/… で読む
//! synth = "va"            # 対象の音源
//! version = "0.1.0"
//! [description]           # 言語ごとの説明（なくてもよい）
//! ja = "…"
//! [kinds.bass.description]
//! ja = "…"
//! ```
//! 種類は `[kinds.<種類>]` の表で宣言し、`<種類>.mml` を同じフォルダーに置く（宣言のない `.mml` は
//! 読まない）。

use std::path::{Path, PathBuf};

use pikopiko::synth::tones::user::{UserKind, UserLibrary};

/// 音色集のフォルダーを読めなかった理由。表示の文は呼ぶ側が言語に合わせて作る。
#[derive(Debug)]
#[non_exhaustive]
pub enum TonesError {
    /// ファイルを読めない（パス、入出力のエラー）。
    Read(PathBuf, std::io::Error),
    /// `pikopiko-tones.toml` が TOML として読めない。
    BadToml(PathBuf),
    /// 必須の項目がない・形が違う（パス、項目の名前）。
    Field(PathBuf, &'static str),
    /// 名前（音色集・種類）が英小文字・数字・`_` ではない（パス、名前）。
    BadName(PathBuf, String),
}

impl TonesError {
    /// 文のキーの後ろの部分と、文に入れる値。キーは呼ぶ側が実行ファイルごとの前置き（`cli-err-tones-`・`mcp-err-tones-`・`lsp-err-tones-`）を付ける。
    ///
    /// 種類ごとの文の決め方をここ（型を定めるクレート）に置くのは、種類を足したときにこの `match` が
    /// コンパイルで知らせるようにするため（実行ファイルは別のクレートなので、`#[non_exhaustive]` の型を
    /// `match` すると `_` の腕が要り、知らせが来ない）。全部の種類に文があることは `error_keys` のテストが見張る。
    /// 入出力のエラーの文は呼ぶ側の言語で `io` が作る。
    pub fn parts(
        &self,
        io: impl Fn(&std::io::Error) -> String,
    ) -> (&'static str, Vec<(&'static str, String)>) {
        let p = |path: &Path| ("path", path.display().to_string());
        match self {
            TonesError::Read(path, e) => ("read", vec![p(path), ("error", io(e))]),
            TonesError::BadToml(path) => ("toml", vec![p(path)]),
            TonesError::Field(path, f) => ("field", vec![p(path), ("field", (*f).to_string())]),
            TonesError::BadName(path, n) => ("name", vec![p(path), ("name", n.clone())]),
        }
    }

    /// 読めなかったファイルのパス。
    pub fn path(&self) -> &Path {
        match self {
            TonesError::Read(p, _)
            | TonesError::BadToml(p)
            | TonesError::Field(p, _)
            | TonesError::BadName(p, _) => p,
        }
    }
}

/// 名前として使える（`@名前/種類` に書ける）か。
fn valid_name(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// `description` の表（`ja = "…"`）を（言語, 文）の並びにする。ない・形が違うなら空。
fn descriptions(v: Option<&toml::Value>) -> Vec<(String, String)> {
    v.and_then(|v| v.as_table())
        .map(|t| {
            t.iter()
                .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string())))
                .collect()
        })
        .unwrap_or_default()
}

/// フォルダー `dir` の音色集を読む。
pub fn load_dir(dir: &Path) -> Result<UserLibrary, TonesError> {
    load_with(dir, |p| std::fs::read_to_string(p))
}

/// 音色集を、ファイルを読む関数 `read` を通して読む。形と誤りは [`load_dir`] と同じ。
///
/// 何のためにあるか：ファイルシステムを持たない使う側（ブラウザで動くエディタなど）が、手元の保存先
/// （ブラウザの保存領域など）に置いた音色集を、CLI と同じ読み方で読むため。`read` には `dir` の下の
/// パス（`dir/pikopiko-tones.toml`・`dir/<種類>.mml`）が渡る。
pub fn load_with(
    dir: &Path,
    mut read: impl FnMut(&Path) -> std::io::Result<String>,
) -> Result<UserLibrary, TonesError> {
    let manifest = dir.join("pikopiko-tones.toml");
    let text = read(&manifest).map_err(|e| TonesError::Read(manifest.clone(), e))?;
    let table: toml::Table = text
        .parse()
        .map_err(|_| TonesError::BadToml(manifest.clone()))?;
    let get = |key: &'static str| {
        table
            .get(key)
            .and_then(|v| v.as_str())
            .map(str::to_string)
            .ok_or_else(|| TonesError::Field(manifest.clone(), key))
    };
    let name = get("name")?;
    if !valid_name(&name) {
        return Err(TonesError::BadName(manifest, name));
    }
    let synth = get("synth")?;
    let version = get("version")?;
    let kinds_table = table
        .get("kinds")
        .and_then(|v| v.as_table())
        .ok_or_else(|| TonesError::Field(manifest.clone(), "kinds"))?;
    let mut kinds = Vec::new();
    for (kind, v) in kinds_table {
        if !valid_name(kind) {
            return Err(TonesError::BadName(manifest, kind.clone()));
        }
        let file = dir.join(format!("{kind}.mml"));
        let text = read(&file).map_err(|e| TonesError::Read(file, e))?;
        kinds.push(UserKind::new(
            kind.clone(),
            descriptions(v.get("description")),
            text,
        ));
    }
    Ok(UserLibrary::new(
        name,
        synth,
        version,
        descriptions(table.get("description")),
        kinds,
    ))
}

/// 探すフォルダー：`--tones` の指定と、環境変数 `PIKOPIKO_TONES`（OS のパス区切り）の順。
pub fn resolve_dirs(args: &[String], env: Option<&std::ffi::OsStr>) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = args.iter().map(PathBuf::from).collect();
    if let Some(v) = env {
        dirs.extend(std::env::split_paths(v).filter(|p| !p.as_os_str().is_empty()));
    }
    dirs
}

/// フォルダーの音色集を全部読む。同じ名前の音色集が重なったら、先に書いたもの（`--tones` が
/// 環境変数より先）が優先される。
pub fn load_dirs(dirs: &[PathBuf]) -> Result<Vec<UserLibrary>, TonesError> {
    let mut libs: Vec<UserLibrary> = Vec::new();
    for d in dirs {
        let lib = load_dir(d)?;
        if !libs.iter().any(|l| l.name == lib.name) {
            libs.push(lib);
        }
    }
    Ok(libs)
}

/// 探すフォルダー（`--tones` の指定と、環境変数 `PIKOPIKO_TONES`（OS のパス区切り））の音色集を全部読む。
/// 同じ名前の音色集が重なったら、先に書いた（`--tones` が環境変数より先）ものが優先される。
pub fn load_all(
    args: &[String],
    env: Option<&std::ffi::OsStr>,
) -> Result<Vec<UserLibrary>, TonesError> {
    load_dirs(&resolve_dirs(args, env))
}

/// Loads the tone libraries from `--tones` and `PIKOPIKO_TONES`, with a localized error.
///
/// `--tones` の指定 `args` と環境変数 `PIKOPIKO_TONES` の音色集を [`load_all`] で読む。読めなければ、
/// `prefix`（`cli-err-tones-` など）に誤りのキーを続けた表示の言語の文。3 つの実行ファイルが、
/// 環境変数の読み方と文の作り方を同じにするための口。
pub fn load_from_env(
    args: &[String],
    texts: &crate::text::Texts,
    prefix: &str,
) -> Result<Vec<UserLibrary>, String> {
    let env = std::env::var_os("PIKOPIKO_TONES");
    load_all(args, env.as_deref()).map_err(|e| {
        let (key, vals) = e.parts(|io| texts.io_error(io));
        texts.tr_parts(prefix, key, &vals)
    })
}

/// Libraries whose name clashes with a built-in tone library (the built-in one wins).
///
/// 組み込みの音色集と名前が重なる音色集。組み込みが優先されて読めないので、使う側が知らせる。
pub fn clashing(libs: &[UserLibrary]) -> impl Iterator<Item = &UserLibrary> {
    libs.iter().filter(|l| l.clashes(pikopiko::synth::all()))
}

/// 音色集のフォルダーの「変わったか」を見分けるしるし：`pikopiko-tones.toml` と `*.mml` の
/// （パス、更新時刻、大きさ）を、パスの順に並べたもの。中身は読まず、`stat` だけで作る。
/// 読めないファイル・フォルダーは、その旨のしるし（`None`）になる（消えた・できたも変化として見える）。
pub fn stamp(dirs: &[PathBuf]) -> Vec<(PathBuf, Option<(std::time::SystemTime, u64)>)> {
    let mut out = Vec::new();
    for d in dirs {
        let mut files = vec![d.join("pikopiko-tones.toml")];
        if let Ok(rd) = std::fs::read_dir(d) {
            files.extend(
                rd.filter_map(|e| e.ok().map(|e| e.path()))
                    .filter(|p| p.extension().is_some_and(|x| x == "mml")),
            );
        }
        files.sort();
        for f in files {
            let meta = std::fs::metadata(&f)
                .ok()
                .and_then(|m| m.modified().ok().map(|t| (t, m.len())));
            out.push((f, meta));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("pikopiko-tones-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn reads_manifest_and_kind_files() {
        let d = tmp("ok");
        std::fs::write(
            d.join("pikopiko-tones.toml"),
            "name = \"mine\"\nsynth = \"basic\"\nversion = \"0.1.0\"\n[description]\nja = \"自作\"\n[kinds.bass.description]\nen = \"bass\"\n",
        )
        .unwrap();
        std::fs::write(d.join("bass.mml"), "$thump = @0\n").unwrap();
        let lib = load_dir(&d).unwrap();
        assert_eq!(lib.name, "mine");
        assert_eq!(lib.kinds.len(), 1);
        assert_eq!(lib.kinds[0].tones()[0].name, "thump");
        assert_eq!(lib.description[0].1, "自作");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn stamp_changes_when_a_file_changes_or_appears() {
        let d = tmp("stamp");
        let dirs = vec![d.clone()];
        let first = stamp(&dirs);
        std::fs::write(d.join("pikopiko-tones.toml"), "name = \"a\"\n").unwrap();
        let second = stamp(&dirs);
        assert_ne!(first, second);
        assert_eq!(second, stamp(&dirs));
        std::fs::write(d.join("bass.mml"), "$x = @0\n").unwrap();
        assert_ne!(second, stamp(&dirs));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn rejects_bad_manifests() {
        let d = tmp("bad");
        assert!(matches!(load_dir(&d), Err(TonesError::Read(..))));
        std::fs::write(d.join("pikopiko-tones.toml"), "name = ").unwrap();
        assert!(matches!(load_dir(&d), Err(TonesError::BadToml(_))));
        std::fs::write(d.join("pikopiko-tones.toml"), "synth = \"va\"\n").unwrap();
        assert!(matches!(load_dir(&d), Err(TonesError::Field(_, "name"))));
        std::fs::write(
            d.join("pikopiko-tones.toml"),
            "name = \"Bad-Name\"\nsynth = \"va\"\nversion = \"1\"\n[kinds.a]\n",
        )
        .unwrap();
        assert!(matches!(load_dir(&d), Err(TonesError::BadName(..))));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn load_with_reads_through_the_given_function() {
        // パスは `join` で作る（Windows でも区切りが合うように）
        let dir = Path::new("lib");
        let files = [
            (
                dir.join("pikopiko-tones.toml"),
                "name = \"mem\"\nsynth = \"va\"\nversion = \"0.1.0\"\n[kinds.bass]\n",
            ),
            (dir.join("bass.mml"), "$thump = @0\n"),
        ];
        let read = |p: &Path| {
            files
                .iter()
                .find(|(f, _)| f == p)
                .map(|(_, s)| s.to_string())
                .ok_or_else(|| std::io::Error::from(std::io::ErrorKind::NotFound))
        };
        let lib = load_with(dir, read).unwrap();
        assert_eq!((lib.name.as_str(), lib.kinds.len()), ("mem", 1));
        assert_eq!(lib.kinds[0].text, "$thump = @0\n");
        let missing = load_with(Path::new("none"), read).unwrap_err();
        assert!(matches!(missing, TonesError::Read(..)));
    }
}
