# pre-commit と pre-push が共有する検査の部品（sh で読み込む。単体では実行しない）。
#
# 何のためにあるか：コミットのたびに全部の検査を走らせると時間がかかるので、検査を 2 つに分ける。
# - コミットのとき（pre-commit）：書式・clippy・全部の機能でのテスト・書き出す物の禁止語。
# - push の前（pre-push）：rustdoc のリンク切れ・機能を外したビルドとテスト・no_std・翻訳ファイル。
# 全部をどちらかでは必ず通すので、push される物はこれまでと同じ検査を通っている。
# どの工程に何秒かかったかを表示する（重い所を見つけるため）。

# 工程の名前を表示し、前の工程にかかった秒数を表示する。
hook_step() {
  now=$(date +%s)
  if [ -n "${HOOK_STEP_NAME:-}" ]; then
    echo "  （${HOOK_STEP_NAME}：$((now - HOOK_STEP_START)) 秒）"
  fi
  HOOK_STEP_NAME="$1"
  HOOK_STEP_START=$now
  if [ -n "$1" ]; then
    echo "$HOOK_NAME: $1"
  fi
}

# 最後の工程の秒数と、全体の秒数を表示する。
hook_done() {
  hook_step ""
  echo "$HOOK_NAME: 完了（全体 $(( $(date +%s) - HOOK_BEGIN )) 秒）"
}

# 渡したファイルの一覧（1 行に 1 つ）が、どのビルドとテストからも読まれない文書だけか。
# 文書の一覧は tools/hook-notes-only.txt（開発用のリポジトリだけにある。ないときは常に偽で、何も飛ばさない）。
# 一覧が空のときも偽（何も変えていないコミットは、ふつうどおり検査する）。
hook_only_notes() {
  [ -n "$1" ] || return 1
  list=tools/hook-notes-only.txt
  [ -f "$list" ] || return 1
  pats=$(grep -v '^#' "$list" | sed '/^[[:space:]]*$/d')
  # パターンをファイル名に展開させない（set -f は括弧の中だけに効く）
  echo "$1" | (set -f; while IFS= read -r f; do
    hit=""
    for p in $pats; do
      # shellcheck disable=SC2254 # パターンとして当てる
      case "$f" in $p) hit=1; break ;; esac
    done
    if [ -z "$hit" ]; then
      echo "$f"
      break
    fi
  done) | grep -q . && return 1
  return 0
}

# 公開リポジトリへ書き出すファイルに、公開しない文書への参照・個人の情報が無いこと
# （書き出しの道具は開発用のリポジトリにだけある）。履歴に残さないよう、コミットのときに確かめる。
# 設定 publish.toml があり shipgate が入っていればそれで、なければ書き出しのスクリプトで確かめる。
hook_export_check() {
  if [ -f publish.toml ] && command -v shipgate >/dev/null 2>&1; then
    hook_step "書き出す物の禁止語（shipgate）"
    shipgate check --quiet
  elif [ -f tools/export-public.sh ]; then
    hook_step "書き出す物の禁止語"
    sh tools/export-public.sh --check
  fi
  # 変更履歴の断片の形（断片をまとめる道具も開発用のリポジトリにだけある）
  if [ -f tools/changes.sh ]; then
    hook_step "変更履歴の断片"
    sh tools/changes.sh check
  fi
}

# コミットのときの検査（書式・clippy・全部の機能でのテスト）。
hook_commit_checks() {
  hook_step "cargo fmt"
  cargo fmt --all --check
  hook_step "cargo clippy"
  cargo clippy --workspace --all-targets --all-features --quiet -- -D warnings
  hook_step "cargo test（全部の機能）"
  cargo test --workspace --all-features --quiet
}

# push の前の検査（重いもの）。
hook_push_checks() {
  hook_step "rustdoc のリンク切れ"
  RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features --quiet
  # 本番のビルド（`--release`）でだけ出る警告：開発のビルドの確かめだけが使う項目（`debug_assertions` の中の
  # 確かめ）は本番では使われなくなるので、開発のビルドの clippy（pre-commit）では見つからない。利用者が
  # `cargo build --release` で目にする警告をここで止める。ライブラリと実行ファイルだけを見る（1 分ほど）
  hook_step "本番のビルドの clippy"
  cargo clippy --workspace --all-features --release --quiet -- -D warnings
  # 機能を外したビルドとテスト（CI と同じ）。機能の組み合わせでしか通らない道があるので、
  # ビルドだけでなくテストも走らせる（`va` 機能だけで落ちる曲を、ここで見つけたことがある）。
  # ただし、全部の機能でのテスト（pre-commit）と同じテストを走らせるだけの組み合わせは、ビルドの確認
  # （`cargo check`）にする：本体を最適化して組み直すのに 1 分ほどかかり、テストで新しく分かることがない。
  hook_step "機能を外したビルドとテスト"
  # 内蔵の音源 `basic`・`ay`・`buzzer` は既定の機能。拡張音源を外したテストはこの 3 つを入れて走らせ、全部を
  # 外した組み立ては、一覧と翻訳に出てこないこと・一覧の先頭で鳴ることだけを確かめる（tests/without_builtin.rs）
  cargo test -p pikopiko --no-default-features --features basic,ay,buzzer --quiet
  cargo test -p pikopiko --no-default-features --features fm4 --test without_builtin --quiet
  cargo check -p pikopiko --no-default-features --quiet
  cargo check -p pikopiko --no-default-features --features basic,ay,buzzer,mixer --tests --quiet
  cargo test -p pikopiko-cli --no-default-features --quiet
  cargo test -p pikopiko-cli --no-default-features --features mcp --quiet
  # リモート MCP（HTTP）：ビルドでき、TLS の依存を入れない
  cargo check -p pikopiko-cli --no-default-features --features mcp-http --tests --quiet
  if cargo tree -p pikopiko-cli --no-default-features --features mcp-http -e normal --prefix none | grep -E '^(rustls|native-tls|openssl|openssl-sys|tokio-rustls|hyper-rustls|hyper-tls) '; then
    echo "$HOOK_NAME: mcp-http 機能に TLS の依存が入っている"
    exit 1
  fi
  cargo test -p pikopiko-cli --no-default-features --features cli --quiet
  # 言語サーバーだけ（lsp 機能）は、コマンドライン・MCP・音の出力の部品を入れない
  cargo test -p pikopiko-cli --no-default-features --features lsp --quiet
  if cargo tree -p pikopiko-cli --no-default-features --features lsp -e normal --prefix none | grep -E '^(clap|rmcp|tokio|cpal|pikopiko-visualizer) '; then
    echo "$HOOK_NAME: lsp 機能だけで CLI・MCP・音の出力の依存が入っている"
    exit 1
  fi
  # pikopiko-wasm は内蔵の音源を外して組み立てられる（ワークスペースの依存が本体の既定の機能を入れない）
  cargo check -p pikopiko-wasm --no-default-features --features fm4 --quiet
  cargo build -p pikopiko-runtime --no-default-features --quiet
  cargo build -p pikopiko-runtime --no-default-features --features sfx,libm --quiet
  # no_std ターゲットが入っていれば、ランタイム層をビルドして確かめる（公開リポジトリの CI では必ず行う）
  if rustup target list --installed 2>/dev/null | grep -q thumbv6m-none-eabi; then
    hook_step "no_std（thumbv6m-none-eabi）"
    cargo build -p pikopiko-runtime --no-default-features --features ay,buzzer,sn76489,apu2a03,scc,dmg,fm4,pcm,sfx,libm --target thumbv6m-none-eabi --quiet
    # マイコン向けの C の口（静的ライブラリ。全部の音源を入れて組み立てる）
    cargo build -p pikopiko-runtime-ffi --all-features --target thumbv6m-none-eabi --quiet
  fi
  # 翻訳ファイル（.ftl）の検査。ftl-check が入っていなければ飛ばす
  # 入れ方：cargo install --locked --git https://github.com/lovelygenerator/ftl-check --tag v0.1.0
  if command -v ftl-check >/dev/null 2>&1; then
    hook_step "ftl-check"
    ftl-check --quiet
  else
    echo "$HOOK_NAME: ftl-check がないので翻訳ファイルの検査を飛ばす"
  fi
}

# `target/` が大きくなりすぎていないか（あふれる前に気づくため）。決めた大きさ（GB。既定 20、
# PIKOPIKO_TARGET_WARN_GB で変えられる）を超えていたら警告を出す。消すのは使う人が決める
# （`cargo clean`、または古いものだけを消す cargo-sweep）。止めはしない。
# ビルドの結果は、プロファイル・依存・Rust の版・機能の組み合わせが変わるたびに別に残り、古いものは自動では消えない。
hook_target_size() {
  dir=${CARGO_TARGET_DIR:-target}
  [ -d "$dir" ] || return 0
  limit=${PIKOPIKO_TARGET_WARN_GB:-20}
  kb=$(du -sk "$dir" 2>/dev/null | cut -f1)
  [ -n "$kb" ] || return 0
  gb=$((kb / 1024 / 1024))
  if [ "$gb" -ge "$limit" ]; then
    echo "$HOOK_NAME: 警告：$dir が ${gb}GB ある（目安 ${limit}GB）。古いビルドの結果がたまっている。"
    echo "$HOOK_NAME:   全部消す：cargo clean ／ 古いものだけ消す：cargo sweep --time 7（cargo install cargo-sweep）"
  fi
}

