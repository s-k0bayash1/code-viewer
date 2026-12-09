# Code Viewer

macOS向けの軽量なソースコードビューアです。

- tree-sitterによるシンタックスハイライト
- ⌘クリックで定義へジャンプ（フォルダ全体の定義を索引化）
- Markdown・HTMLのプレビュー（Markdown内のmermaidは図として表示）、画像の表示
- ファイル名検索（⌘P）、シンボル検索（⌘T）、ファイル内検索（⌘F）
- タブと、左右に最大4つまでの分割表示

編集機能はありません。閲覧専用です。

## 使い方

| 操作 | キー |
|---|---|
| フォルダを開く | ⌘O、またはウィンドウへドロップ |
| ファイルを開く | ⌘P（⌘Enterで右側に開く） |
| シンボルを検索 | ⌘T |
| 定義へジャンプ | ⌘クリック、またはカーソルを置いてF12 |
| 定義を右側に開く | ⌘⌥クリック、または⌥F12 |
| 戻る / 進む | ⌘[ / ⌘]、マウスの戻る・進むボタン（分割した領域ごと） |
| タブを閉じる / 閉じたタブを開き直す | ⌘W / ⌘⇧T、タブの×、中クリック |
| 前 / 次のタブ | ⌘⇧[ / ⌘⇧]、⌃Tab / ⌃⇧Tab |
| 右に分割 | ⌘\、タブバー右端のボタン |
| 分割した領域を移動 | ⌘1〜⌘4 |
| ファイル内検索 | ⌘F（Enterで次、⇧Enterで前） |
| 行へ移動 | ⌘L |
| コード / プレビュー切替 | ⌘⇧V |
| 再読み込み | ⌘R |

### タブと分割

- ツリーのクリックや定義ジャンプで開いたファイルは、一時タブ（名前が斜体）になります。次に別のファイルを開くと一時タブは置き換わるので、タブが増えすぎません。ツリーやタブをダブルクリックすると固定タブになります。⌘Pで開いたファイルは最初から固定タブです。
- ツリーを⌥クリックすると、右側の領域に開きます。
- タブはドラッグで並べ替えられます。別の領域のタブバーや本文に落とすとその領域へ移り、本文の右端に落とすと新しく右に分割します。
- 領域の最後のタブを閉じると、その領域も閉じます。
- ウィンドウを閉じるのは ⌘⇧W です（⌘W はタブを閉じるのに使います）。

コマンドラインから `code-viewer <フォルダまたはファイル>` で開くこともできます。ファイルを指定した場合は、そのファイルが属するgitリポジトリのルートを開きます。

## 対応言語

| 言語 | ハイライト | 定義ジャンプ |
|---|---|---|
| Rust, JavaScript/JSX, TypeScript/TSX, Python, Go, Java, C, C++, Ruby | ○ | ○ |
| Bash, JSON, YAML, TOML, CSS, HTML | ○ | － |
| Markdown | プレビュー（mermaid対応） | － |

言語の追加は [core/src/lang.rs](core/src/lang.rs) の表に1件足し、対応するtree-sitterの文法crateを `core/Cargo.toml` に加えます。

## 定義ジャンプの仕組みと限界

フォルダを開くと、バックグラウンドで全ファイルをtree-sitterで解析し、関数・クラス・型・メソッドなどの定義を名前で索引化します（`.gitignore` 対象と1MBを超えるファイルは除外）。⌘クリックした単語と同じ名前の定義を探し、同じファイル、同じ言語で近いディレクトリ、の順に候補を並べます。候補が複数あれば一覧から選びます。

```mermaid
sequenceDiagram
  actor U as ユーザー
  participant UI as 画面（ui/app.js）
  participant A as find_definition（app）
  participant I as 定義索引（core）
  U->>UI: 単語を⌘クリック
  UI->>A: 単語と、いま開いているファイル
  A->>I: 同じ名前の定義を探す
  I-->>A: 候補を近い順に並べて返す
  A-->>UI: 候補
  alt 候補が1つに絞れた
    UI->>UI: その行を開く
  else 候補が複数
    UI->>U: 一覧を出して選んでもらう
  end
```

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

### 同梱しているmermaid

Markdownプレビューの図は、アプリに同梱した [mermaid](https://github.com/mermaid-js/mermaid)（MITライセンス）で描画します。ネットワークには接続しません。版は `app/assets/mermaid.VERSION` に記録しています。更新するときは次を実行します（npmが必要です）。

```sh
scripts/update_mermaid.sh <バージョン>
```

## 構成

```
core/     ハイライト・定義索引・Markdown変換（GUIに依存しないライブラリ）
app/      Tauri 2 のアプリ本体（コマンド、プレビュー用 cvfile:// と同梱ファイル用 cvasset:// のプロトコル）
ui/       画面（素のHTML/CSS/JS。ビルド工程なし）
scripts/  .app の作成、アイコン生成、mermaidの更新
```

```mermaid
flowchart LR
  subgraph ui_layer["ui/（WKWebView）"]
    screen["画面<br>app.js"]
    frame["プレビュー<br>sandbox付きiframe"]
  end
  subgraph app_layer["app/（Tauri 2）"]
    cmd["コマンド<br>read_file・find_definition など"]
    cvfile["cvfile://<br>フォルダ内のファイル"]
    cvasset["cvasset://<br>同梱のmermaid"]
  end
  subgraph core_layer["core/"]
    hl["ハイライト<br>tree-sitter-highlight"]
    idx["定義索引<br>tree-sitter-tags"]
    md["Markdown変換<br>pulldown-cmark"]
  end
  folder[("開いたフォルダ")]

  screen -->|IPC| cmd
  frame --> cvfile
  frame --> cvasset
  cmd --> hl
  cmd --> idx
  cvfile --> md
  md --> hl
  cmd --> folder
  idx --> folder
  cvfile --> folder
```

画面はmacOS標準のWebKit（WKWebView）で描画するため、Chromiumを同梱せずアプリは小さく保てます。

プレビューはsandbox付きiframeで表示し、アプリ本体とは別のオリジンとして扱います。Markdownプレビューで実行するのは同梱のmermaidだけで、Markdownに書かれたスクリプトやイベント属性（`onerror` など）はCSPで止めます。HTMLプレビューではスクリプトを実行しますが、アプリの機能（ファイル読み込みなど）は呼べず、`fetch` でフォルダ内のファイルを読むこともできません。画像・CSS・通常の `<script src>` は読み込めます。ES modules（`type="module"`）や `localStorage` を使うページは、プレビューでは正しく動かないことがあります。
