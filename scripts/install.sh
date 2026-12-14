#!/bin/sh
# ビルドして、アプリと cv コマンドを置く。更新するときも同じく実行する。
#
#   APP_DIR  アプリを置くフォルダ（既定: ~/Applications）
#   BIN_DIR  cv へのリンクを置くフォルダ（既定: ~/.local/bin）
set -eu

cd "$(dirname "$0")/.."
repo=$(pwd -P)
app_dir=${APP_DIR:-$HOME/Applications}
bin_dir=${BIN_DIR:-$HOME/.local/bin}
name="Code Viewer.app"

scripts/bundle.sh

# アプリを置き換える。コピーし終えてから入れ替えるので、途中で失敗しても古いアプリは残る
mkdir -p "$app_dir"
tmp="$app_dir/.$name.installing"
rm -rf "$tmp"
ditto "dist/$name" "$tmp"
rm -rf "$app_dir/$name"
mv "$tmp" "$app_dir/$name"
echo "アプリを置きました: $app_dir/$name"

# cv へのリンク。同じ名前の別のファイルがあるときは上書きしない
mkdir -p "$bin_dir"
link="$bin_dir/cv"
if [ -e "$link" ] && [ ! -L "$link" ]; then
  echo "install: $link が既にあり、リンクではないので置き換えません" >&2
  exit 1
fi
ln -sfn "$repo/scripts/cv" "$link"
echo "cv を置きました: $link"

case ":$PATH:" in
  *":$bin_dir:"*) ;;
  *) echo "注意: $bin_dir がPATHに入っていません。シェルの設定に追加してください" >&2 ;;
esac

# cv は /Applications を先に探すので、そこに古いアプリが残っていると新しい方が使われない
if [ "$app_dir" != /Applications ] && [ -d "/Applications/$name" ]; then
  echo "注意: /Applications/$name が残っています。cv はそちらを開くので、不要なら削除してください" >&2
fi
