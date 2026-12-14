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

### コマンドラインから開く

`cv` コマンドで、ターミナルからフォルダやファイルを開けます。

```sh
cv                     # 今いるフォルダ
cv ~/src/project       # フォルダ
cv src/main.rs         # ファイル（gitリポジトリの中ならリポジトリごと開く）
cv src/main.rs:42      # 42行目を表示する。grep -n やコンパイラの出力の「:行:列」もそのまま渡せる
```

呼ぶたびに新しいウィンドウで開きます。ウィンドウごとに別のアプリとして動くので、Dockにはその数だけアイコンが並びます。

`cv` は `scripts/cv` です。[インストール](#インストール)すると使えるようになります。

アプリは `/Applications`、`~/Applications`、このリポジトリの `dist/` の順に探します。ほかの場所に置いた場合は、環境変数 `CODE_VIEWER_APP` に .app のパスを指定してください。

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

言語の追加は [core/src/lang.rs](core/src/lang.rs) の表に1件足し、対応するtree-sitterの文法crateを `core/Cargo.toml` に加えます。ローカル変数やimportの解決も対応させるときは、[core/queries/](core/queries/) にクエリを、[core/src/resolve.rs](core/src/resolve.rs) に規則を足します。

## 定義ジャンプの仕組みと限界

定義ジャンプは2段階で探します。

1. **クリックしたファイルの中で解決する**: ⌘クリックしたファイルだけをその場でtree-sitterで解析し、スコープをたどって引数・ローカル変数・ファイル直下の変数の定義を探します。見つかればそこへ移動します。
2. **フォルダ全体の索引から探す**: ファイル内で決まらなければ、フォルダを開いたときにバックグラウンドで作った索引（関数・クラス・型・メソッドなどの定義を名前で引けるもの。`.gitignore` 対象と1MBを超えるファイルは除外）から同じ名前の定義を探します。

2の候補は次の順に並べます。1件に絞れればそのまま移動し、絞れなければ一覧から選びます。

1. その名前のimport元に当たるファイル（`import {open} from './lib/file'` の `open`、`util.Do()` の `util` など）
2. 同じファイル
3. クリックしたファイルがimportしているファイル（`#include` や `require` を含む）
4. 同じ言語で、ディレクトリが近いもの
5. 他の言語

`import {a as b}` のように別名で取り込んだ名前は、元の名前で探します。

```mermaid
sequenceDiagram
  actor U as ユーザー
  participant UI as 画面（ui/app.js）
  participant A as find_definition（app）
  participant R as ファイル内の解決（core）
  participant I as 定義索引（core）
  U->>UI: 単語を⌘クリック
  UI->>A: 単語と、その位置（ファイル・行・列）
  A->>R: クリックしたファイルを解析する
  alt 引数やローカル変数だった
    R-->>A: ファイル内の定義
  else ファイル内では決まらない
    R-->>A: import元などの手がかり
    A->>I: 同じ名前の定義を探す
    I-->>A: 手がかりに当たるものを先頭にした候補
  end
  A-->>UI: 候補と、1件に絞れたか
  alt 1件に絞れた
    UI->>UI: その行を開く
  else 候補が複数
    UI->>U: 一覧を出して選んでもらう
  end
```

ファイル内の解決とimportの手がかりは、言語ごとに次の範囲に対応しています。

| 言語 | ファイル内で解決するもの | importの手がかり |
|---|---|---|
| Rust | 引数、`let`、クロージャ、`for`、`if let`、`match` のパターン | `use`（`as` の別名、`{a, b}` の一覧を含む）、`crate::a::f` のようなパス |
| JavaScript/TypeScript | 引数、`const`・`let`・`var`、分割代入、`for`、`catch`、関数宣言 | `import`（別名・名前空間を含む）、`require` |
| Python | 引数、代入、`for`、`with ... as`、`except ... as`、内包表記、関数・クラス定義 | `import`、`from ... import`（相対importを含む） |
| Go | 引数・レシーバー、`:=`、`var`・`const`、`range` | `import`（別名を含む） |
| Java | 引数、ローカル変数、フィールド、拡張for、ラムダ、`catch`、try-with-resources | `import` |
| C / C++ | 引数、ローカル変数、ファイル直下の変数、範囲for（C++）、ラムダ（C++） | `#include "..."` |
| Ruby | 引数、ブロック引数、代入、`for`、`rescue => e` | `require`、`require_relative` |

型や import を厳密に解決する意味解析ではないため、次の制約があります。

- `obj.method()` のメソッドは、`obj` の型が分からないため同名の候補がすべて出る（importの手がかりがあればその候補が先頭）
- 外部ライブラリ（開いたフォルダの外）の定義には飛べない
- tsconfigのpathsのような別名の設定は読まないので、`@/components/x` などは末尾のパスが一致するファイルを手がかりにする

また、`.gitignore` の対象（`node_modules` や `target` など）はファイルツリーと⌘Pにも表示しません。

開いたファイルはその都度索引を更新します。フォルダ全体の変更を反映するには開き直してください。

## インストール

Rust（1.92以上）とXcode Command Line Toolsが必要です。

```sh
scripts/install.sh
```

ビルドして、アプリを `~/Applications` に、`cv` へのリンクを `~/.local/bin` に置きます。置き場所は環境変数 `APP_DIR` と `BIN_DIR` で変えられます。更新するときは `git pull` してから同じコマンドを実行します。

`cv` はこのリポジトリの `scripts/cv` を指すリンクなので、リポジトリを移動したり消したりすると使えなくなります。

## ビルド

インストールと同じく、RustとXcode Command Line Toolsが必要です。

```sh
# 開発用に起動
cargo run -p code-viewer -- ~/path/to/project
cargo run -p code-viewer -- src/main.rs:42   # 行を指定して開く

# .app を作る（dist/Code Viewer.app）
scripts/bundle.sh
```

`scripts/bundle.sh` はアプリを作るだけで、どこにも置きません。

### 動作確認

[playground/](playground/) に、定義ジャンプ・ハイライト・プレビューを確かめるためのサンプルと手順があります。

```sh
cargo run -p code-viewer -- playground
```

### 同梱しているmermaid

Markdownプレビューの図は、アプリに同梱した [mermaid](https://github.com/mermaid-js/mermaid)（MITライセンス）で描画します。ネットワークには接続しません。版は `app/assets/mermaid.VERSION` に記録しています。更新するときは次を実行します（npmが必要です）。

```sh
scripts/update_mermaid.sh <バージョン>
```

## 構成

```
core/     ハイライト・定義索引・ファイル内の解決・Markdown変換（GUIに依存しないライブラリ）
app/      Tauri 2 のアプリ本体（コマンド、プレビュー用 cvfile:// と同梱ファイル用 cvasset:// のプロトコル）
ui/       画面（素のHTML/CSS/JS。ビルド工程なし）
scripts/  .app の作成とインストール、cvコマンド、アイコン生成、mermaidの更新
playground/  動作確認用のサンプル（確認手順は playground/README.md）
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
    res["ファイル内の解決<br>core/queries のクエリ"]
    md["Markdown変換<br>pulldown-cmark"]
  end
  folder[("開いたフォルダ")]

  screen -->|IPC| cmd
  frame --> cvfile
  frame --> cvasset
  cmd --> hl
  cmd --> idx
  cmd --> res
  cvfile --> md
  md --> hl
  cmd --> folder
  idx --> folder
  cvfile --> folder
```

画面はmacOS標準のWebKit（WKWebView）で描画するため、Chromiumを同梱せずアプリは小さく保てます。

プレビューはsandbox付きiframeで表示し、アプリ本体とは別のオリジンとして扱います。Markdownプレビューで実行するのは同梱のmermaidだけで、Markdownに書かれたスクリプトやイベント属性（`onerror` など）はCSPで止めます。HTMLプレビューではスクリプトを実行しますが、アプリの機能（ファイル読み込みなど）は呼べず、`fetch` でフォルダ内のファイルを読むこともできません。画像・CSS・通常の `<script src>` は読み込めます。ES modules（`type="module"`）や `localStorage` を使うページは、プレビューでは正しく動かないことがあります。

## ライセンス

[MIT](LICENSE)。自由に使って構いませんが、無保証です。

同梱しているmermaidのライセンスは [app/assets/mermaid.LICENSE](app/assets/mermaid.LICENSE) にあります。
