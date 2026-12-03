//! クレートの中の文法仕様の写し（`spec/`）が、正本の `docs/spec.md`・`docs/en/spec.md` と同じ中身か。
//! 食い違ったら `scripts/release.sh sync` で写し直す。

use std::path::Path;

fn check(doc: &str, copy: &str) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let doc_path = root.join("../..").join(doc);
    // crates.io から取ったパッケージにはリポジトリの文書がないので、そのときは調べない
    let Ok(want) = std::fs::read_to_string(&doc_path) else {
        return;
    };
    assert!(
        want == copy,
        "{doc} と crates/pikopiko/spec/ の写しが違う。`scripts/release.sh sync` で写し直す"
    );
}

#[test]
fn spec_copies_match_the_docs() {
    check("docs/spec.md", pikopiko::SPEC);
    check("docs/en/spec.md", pikopiko::SPEC_EN);
}
