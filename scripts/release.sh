#!/bin/sh
# crates.io に出す前の準備と検査の道具。リポジトリのどこから実行してもよい。
# この道具は手元のファイルを書き換えて検査するだけで、crates.io への登録・git の push・タグ付けはしない。
#
#   scripts/release.sh sync              写しを作り直す（文法仕様 crates/pikopiko/spec/ と、出す各クレートの LICENSE-*。正本は release/。MCP の resource にする取扱説明書の 3 ページ crates/pikopiko-cli/guide/ も）
#   scripts/release.sh bump <版>         全クレートの版を <版> にそろえる（例：0.1.1、0.2.0）
#   scripts/release.sh check [<基準の版>] 公開の前の検査（下の「検査」）。アップロードはしない
#   scripts/release.sh order             出す順を表示する
#
# 版の決まり（0.x の間）：
# - 全クレートを同じ版で出す（ワークスペースの [workspace.package] と [workspace.dependencies] をそろえる）
# - 公開APIを壊す変更・文法の互換性のない変更・最低限の Rust の版を上げる変更はマイナーを上げる（0.1.x → 0.2.0）
# - 互換性を保つ追加と修正はパッチを上げる（0.1.0 → 0.1.1）
# - クレートの版と、文法の版・イベント列バイナリの形式の版は別に数える
#
# 検査：
# 1. 文法仕様の写しが docs/ と同じで、出す各クレートに README.md と、正本（開発用は release/、書き出した作業コピーはルート）と同じ LICENSE-MIT・LICENSE-APACHE がある
#    （crates.io のパッケージにはクレートのフォルダーの中しか入らないので、ライセンス文は写しを置く）
# 2. CHANGELOG.md に「## [<版>]」の節がある
# 3. 出すクレートがすべて scripts/publish-order.txt に載っている（クレートを足したらそこにも足す）
# 4. フォーマット・clippy・テスト（機能を外したビルドも。PIKOPIKO_HOOK_FULL=1 で .githooks/pre-commit に全部を走らせる）
# 5. 前の版との互換性（cargo-semver-checks があり、<基準の版> を渡したとき。なければ飛ばす）
#    入れ方：cargo install cargo-semver-checks --locked
# 6. パッケージを作って組み立てられるか（cargo publish --workspace --dry-run。--dry-run なので crates.io にも
#    GitHub にも何も送らない。crates.io の索引を読むのでネットワークが要る）
#
# crates.io に登録する手順（手で行う。この道具は実行しない。GitHub の公開リポジトリとは関係しない）：
# 0. 開発用のリポジトリでは全クレートが publish = false で止まっている。tools/export-public.sh で書き出した
#    作業コピー（目印の行が消え、出すクレートだけが出せる）に移って、そこで以下を行う
# 1. scripts/release.sh check が通ることを確かめ、変更をコミットする
# 2. scripts/release.sh order の順に 1 つずつ crates.io に登録する：cargo publish -p <クレート>
#    cargo は前のクレートが索引に載るまで待ってから次を組み立てる。新しいクレートを続けて出すと
#    crates.io が間を置くよう求めることがあるので、そのときは少し待って止まったクレートから続ける
# 3. 全部出したら v<版> のタグを付ける：git tag v<版>
set -eu

root=$(git rev-parse --show-toplevel)
cd "$root"

# 出す順（依存される側が先）。一覧は scripts/publish-order.txt（書き出しの検査も同じファイルを読む）
ORDER=$(sed -e 's/#.*//' -e 's/[[:space:]]*$//' -e '/^$/d' scripts/publish-order.txt)

usage() {
  sed -n '2,9p' "$0" | sed 's/^# \{0,1\}//' >&2
  exit 2
}

say() { printf '== %s\n' "$*"; }
fail() {
  printf 'エラー: %s\n' "$*" >&2
  exit 1
}

# ワークスペースの版
current_version() {
  sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1
}

# 開発用のリポジトリでは、出すクレートも「publish = false  # export: publish」で止めてあり、
# 公開リポジトリへ書き出すとき（tools/export-public.sh）にこの行が消える。目印のある行は出すクレートとして数える
MARK='publish = false  # export: publish'

# 出さないクレートか（目印のない publish = false）
unpublished() {
  grep -q '^publish = false' "$1" && ! grep -qxF "$MARK" "$1"
}

# 目印が残っているか（開発用のリポジトリか）
marked() {
  grep -qxF "$MARK" crates/*/Cargo.toml 2>/dev/null
}

# 出すクレートの名前（目印のない publish = false を除く）
publishable() {
  for f in crates/*/Cargo.toml; do
    unpublished "$f" && continue
    sed -n 's/^name = "\(.*\)"/\1/p' "$f" | head -n 1
  done
}

# 出すクレートのフォルダー
publishable_dirs() {
  for f in crates/*/Cargo.toml; do
    unpublished "$f" && continue
    dirname "$f"
  done
}

# ライセンス文の正本のフォルダー。開発用のリポジトリでは release/、書き出した作業コピーではルート
license_dir() {
  if [ -f release/LICENSE-MIT ]; then echo release; else echo .; fi
}

# MCP の resource にする取扱説明書の写し。写しはクレートの中（crates/pikopiko-cli/guide/）にあって、
# 正本の相対リンク（ほかのページ・文法仕様）は写しの中では切れるので、公開リポジトリの URL に置き換える。
# 置き換えは crates/pikopiko-cli/tests/guide_copy.rs と同じ規則（`](../` は docs/ の下、`](NN-` はガイドのページ）
GUIDE_URL=https://github.com/lovelygenerator/pikopiko/blob/main/docs
guide_copy() {
  sed -E -e "s#\]\(\.\./#](${GUIDE_URL}/#g" -e "s#\]\(([0-9][0-9]-)#](${GUIDE_URL}/guide/\1#g" "$1"
}

sync_spec() {
  cp docs/spec.md crates/pikopiko/spec/ja.md
  cp docs/en/spec.md crates/pikopiko/spec/en.md
  say "文法仕様の写しを更新した（crates/pikopiko/spec/）"
  guide_copy docs/guide/04-mml.md >crates/pikopiko-cli/guide/mml.md
  guide_copy docs/guide/10-ai.md >crates/pikopiko-cli/guide/ai.md
  guide_copy docs/guide/13-finishing.md >crates/pikopiko-cli/guide/finishing.md
  say "取扱説明書の写しを更新した（crates/pikopiko-cli/guide/。MCP の resource）"
  for d in $(publishable_dirs); do
    cp "$(license_dir)/LICENSE-MIT" "$(license_dir)/LICENSE-APACHE" "$d/"
  done
  say "ライセンス文の写しを更新した（出す各クレートの LICENSE-*）"
}

bump() {
  new=$1
  echo "$new" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+$' || fail "版は 0.1.1 のように書く: $new"
  old=$(current_version)
  [ "$old" != "$new" ] || fail "すでに $new"
  # [workspace.package] の version と、[workspace.dependencies] の version = "…" を書き換える
  tmp=$(mktemp)
  awk -v new="$new" '
    /^\[/ { sect = $0 }
    sect == "[workspace.package]" && /^version = "/ { print "version = \"" new "\""; next }
    sect == "[workspace.dependencies]" { sub(/version = "[^"]*"/, "version = \"" new "\"") }
    { print }
  ' Cargo.toml >"$tmp"
  mv "$tmp" Cargo.toml
  cargo update --workspace --quiet
  say "版を $old から $new にした（Cargo.toml・Cargo.lock）"
  grep -q "^## \[$new\]" CHANGELOG.md ||
    echo "次に CHANGELOG.md の [Unreleased] の中身を「## [$new]」の節に移す"
}

check() {
  baseline=${1:-}
  version=$(current_version)
  say "版 $version を検査する"

  say "1. 文法仕様・ライセンス文の写しと README"
  cmp -s docs/spec.md crates/pikopiko/spec/ja.md &&
    cmp -s docs/en/spec.md crates/pikopiko/spec/en.md ||
    fail "文法仕様の写しが docs/ と違う。scripts/release.sh sync で写し直す"
  guide_copy docs/guide/04-mml.md | cmp -s - crates/pikopiko-cli/guide/mml.md &&
    guide_copy docs/guide/10-ai.md | cmp -s - crates/pikopiko-cli/guide/ai.md &&
    guide_copy docs/guide/13-finishing.md | cmp -s - crates/pikopiko-cli/guide/finishing.md ||
    fail "取扱説明書の写し（crates/pikopiko-cli/guide/）が docs/guide/ と違う。scripts/release.sh sync で写し直す"
  for d in $(publishable_dirs); do
    for l in LICENSE-MIT LICENSE-APACHE; do
      cmp -s "$(license_dir)/$l" "$d/$l" || fail "$d/$l が正本（$(license_dir)/$l）と違うか、ない。scripts/release.sh sync で写し直す"
    done
    [ -f "$d/README.md" ] || fail "$d/README.md がない（crates.io のページの本文になる）"
  done

  say "2. CHANGELOG.md"
  grep -q "^## \[$version\]" CHANGELOG.md || fail "CHANGELOG.md に「## [$version]」の節がない"

  say "3. 出す順"
  # 一覧は先に変数へ取る（grep -q が途中で読むのをやめると、書き込む側が書き込みの誤りを出すため。
  # Windows の Git Bash では「head: write error: Permission denied」と出る）
  names=$(publishable)
  for name in $names; do
    printf '%s\n' "$ORDER" | grep -x "$name" >/dev/null || fail "$name が scripts/publish-order.txt にない（足す）"
  done
  for name in $ORDER; do
    printf '%s\n' "$names" | grep -x "$name" >/dev/null || fail "scripts/publish-order.txt の $name はワークスペースにない（publish = false かもしれない）"
  done

  say "4. フォーマット・clippy・テスト"
  PIKOPIKO_HOOK_FULL=1 sh .githooks/pre-commit

  say "5. 前の版との互換性"
  if [ -z "$baseline" ]; then
    echo "基準の版を渡していないので飛ばす（最初の公開では不要）"
  elif ! command -v cargo-semver-checks >/dev/null 2>&1; then
    echo "cargo-semver-checks がないので飛ばす（cargo install cargo-semver-checks --locked）"
  else
    cargo semver-checks --workspace --baseline-version "$baseline"
  fi

  say "6. パッケージ"
  if marked; then
    echo "開発用のリポジトリでは publish = false で止めてあるので飛ばす（tools/export-public.sh で書き出した作業コピーで実行する）"
    say "検査はすべて通った（6 は書き出した作業コピーで）"
    return
  fi
  if [ -n "$(git status --porcelain)" ]; then
    echo "（作業中の変更がある。出すときはコミットしてから）"
    cargo publish --workspace --dry-run --allow-dirty
  else
    cargo publish --workspace --dry-run
  fi
  say "検査はすべて通った"
}

[ $# -ge 1 ] || usage
cmd=$1
shift
case "$cmd" in
sync) sync_spec ;;
bump)
  [ $# -eq 1 ] || usage
  bump "$1"
  ;;
check) check "$@" ;;
order) echo "$ORDER" | sed '/^$/d' ;;
*) usage ;;
esac
