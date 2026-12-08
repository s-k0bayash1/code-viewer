#!/bin/sh
# 同梱する mermaid を npm から取得して app/assets/ を更新する。
# 使い方: scripts/update_mermaid.sh 12.3.0
set -eu

VERSION="${1:?mermaid のバージョンを指定してください（例: 12.3.0）}"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

cd "$WORK"
npm pack "mermaid@${VERSION}" --silent >/dev/null
tar xzf "mermaid-${VERSION}.tgz"
gzip -9 -n -c package/dist/mermaid.min.js > "$ROOT/app/assets/mermaid.min.js.gz"
cp package/LICENSE "$ROOT/app/assets/mermaid.LICENSE"
echo "$VERSION" > "$ROOT/app/assets/mermaid.VERSION"
echo "mermaid ${VERSION} を同梱しました"
