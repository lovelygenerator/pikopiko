//! 利用者の音色集（`#include "@名前/種類"`）をコンパイラが解決する。

use pikopiko::compiler::include::Sources;
use pikopiko::synth::tones::user::{UserKind, UserLibrary, WithLibraries};
use pikopiko::{compile_with, CompileOptions};

fn lib() -> UserLibrary {
    UserLibrary {
        name: "mytones".into(),
        synth: "basic".into(),
        version: "0.1.0".into(),
        description: vec![("en".into(), "my tones".into())],
        kinds: vec![UserKind {
            name: "lead".into(),
            description: vec![],
            text: "$mine = @0\n".into(),
        }],
    }
}

fn codes(src: &str, libs: &[UserLibrary], inner: Option<&Sources>) -> Vec<&'static str> {
    let inc = WithLibraries::new(
        inner.map(|s| s as &dyn pikopiko::compiler::include::Include),
        libs,
    );
    let opts = CompileOptions {
        include: Some(&inc),
        ..Default::default()
    };
    compile_with(src, &opts).1.iter().map(|d| d.code).collect()
}

#[test]
fn resolves_user_library_kind() {
    let libs = [lib()];
    let c = codes("#include \"@mytones/lead\"\nA $mine c", &libs, None);
    assert!(c.is_empty(), "{c:?}");
}

#[test]
fn unknown_kind_and_library_are_errors() {
    let libs = [lib()];
    assert!(codes("#include \"@mytones/nope\"\nA c", &libs, None).contains(&"E0601"));
    assert!(codes("#include \"@other/lead\"\nA c", &libs, None).contains(&"E0601"));
    // 音色集を渡さなければ読めない
    assert!(codes("#include \"@mytones/lead\"\nA c", &[], None).contains(&"E0601"));
}

#[test]
fn plain_files_still_resolve_through_wrapper() {
    let libs = [lib()];
    let files = Sources::new([("a.mml", "$x = c\n")]);
    let c = codes("#include \"a.mml\"\nA $x", &libs, Some(&files));
    assert!(c.is_empty(), "{c:?}");
}

/// `#include "@` の入力補助に、利用者の音色集のファイルと中の音色の名前が出る（組み込みの候補とは別に）。
#[test]
fn completion_lists_user_library_files() {
    use pikopiko::composer::complete::{completions, ItemKind};
    let libs = [lib()];
    let inc = WithLibraries::new(None, &libs);
    let opts = CompileOptions {
        include: Some(&inc),
        ..Default::default()
    };
    let text = "#include \"@my";
    let c = completions(text, text.chars().count(), &opts);
    assert_eq!(c.items.len(), 1, "{:?}", c.items);
    assert_eq!(c.items[0].label, "@mytones/lead");
    assert_eq!(c.items[0].kind, ItemKind::Library);
    assert_eq!(c.items[0].detail, "mine");
    assert_eq!(c.apply(text, 0).unwrap().0, "#include \"@mytones/lead");
    // 打ち始めが合わなければ出ない
    let text = "#include \"@nothing";
    assert!(completions(text, text.chars().count(), &opts)
        .items
        .is_empty());
}
