# Code Viewer

macOS向けの軽量なソースコードビューアです。

- tree-sitterによるシンタックスハイライト
- ⌘クリックで定義へジャンプ（フォルダ全体の定義を索引化）
- Markdown・HTMLのプレビュー、画像の表示
- ファイル名検索（⌘P）、シンボル検索（⌘T）、ファイル内検索（⌘F）

編集機能はありません。閲覧専用です。

## 使い方

| 操作 | キー |
|---|---|
| フォルダを開く | ⌘O、またはウィンドウへドロップ |
| ファイルを開く | ⌘P |
| シンボルを検索 | ⌘T |
| 定義へジャンプ | ⌘クリック、またはカーソルを置いてF12 |
| 戻る / 進む | ⌘[ / ⌘]、マウスの戻る・進むボタン |
| ファイル内検索 | ⌘F（Enterで次、⇧Enterで前） |
| 行へ移動 | ⌘L |
| コード / プレビュー切替 | ⌘⇧V |
| 再読み込み | ⌘R |

コマンドラインから `code-viewer <フォルダまたはファイル>` で開くこともできます。ファイルを指定した場合は、そのファイルが属するgitリポジトリのルートを開きます。

## 対応言語

| 言語 | ハイライト | 定義ジャンプ |
|---|---|---|
| Rust, JavaScript/JSX, TypeScript/TSX, Python, Go, Java, C, C++, Ruby | ○ | ○ |
| Bash, JSON, YAML, TOML, CSS, HTML | ○ | － |
| Markdown | プレビュー | － |

言語の追加は [core/src/lang.rs](core/src/lang.rs) の表に1件足し、対応するtree-sitterの文法crateを `core/Cargo.toml` に加えます。

## 定義ジャンプの仕組みと限界

フォルダを開くと、バックグラウンドで全ファイルをtree-sitterで解析し、関数・クラス・型・メソッドなどの定義を名前で索引化します（`.gitignore` 対象と1MBを超えるファイルは除外）。⌘クリックした単語と同じ名前の定義を探し、同じファイル、同じ言語で近いディレクトリ、の順に候補を並べます。候補が複数あれば一覧から選びます。

型や import を解決する意味解析ではないため、次の制約があります。

- 同名の定義が複数あると候補が複数出る
- ローカル変数や引数の定義には飛べない
- 外部ライブラリ（開いたフォルダの外）の定義には飛べない

また、`.gitignore` の対象（`node_modules` や `target` など）はファイルツリーと⌘Pにも表示しません。

開いたファイルはその都度索引を更新します。フォルダ全体の変更を反映するには開き直してください。

## ビルド

Rust（1.92以上）とXcode Command Line Toolsが必要です。

```sh
# 開発用に起動
cargo run -p code-viewer -- ~/path/to/project

# .app を作る（dist/Code Viewer.app）
scripts/bundle.sh
```

`scripts/bundle.sh` は `/Applications` へのコピーまではしません。

## 構成

```
core/     ハイライト・定義索引・Markdown変換（GUIに依存しないライブラリ）
app/      Tauri 2 のアプリ本体（コマンド、プレビュー用 cvfile:// プロトコル）
ui/       画面（素のHTML/CSS/JS。ビルド工程なし）
scripts/  .app の作成、アイコン生成
```

画面はmacOS標準のWebKit（WKWebView）で描画するため、Chromiumを同梱せずアプリは小さく保てます。

プレビューはsandbox付きiframeで表示し、アプリ本体とは別のオリジンとして扱います。MarkdownプレビューではHTML内のスクリプトを実行しません。HTMLプレビューではスクリプトを実行しますが、アプリの機能（ファイル読み込みなど）は呼べず、`fetch` でフォルダ内のファイルを読むこともできません。画像・CSS・通常の `<script src>` は読み込めます。ES modules（`type="module"`）や `localStorage` を使うページは、プレビューでは正しく動かないことがあります。
