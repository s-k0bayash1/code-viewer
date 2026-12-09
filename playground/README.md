# 動作確認用のプロジェクト

Code Viewerの機能を手元で確かめるための、小さなサンプルの集まりです。どのファイルで何をすると、どうなるはずかを下にまとめています。

リポジトリのルートで次を実行し、このフォルダを開きます。

```bash
cargo run -p code-viewer -- playground
```

```mermaid
flowchart LR
  pg["playground/"] --> code["rust / web / python / go / java / c / cpp / ruby<br>定義ジャンプとハイライト"]
  pg --> data["data/<br>ハイライトだけの言語"]
  pg --> docs["docs/<br>Markdownとmermaid"]
  pg --> preview["preview/<br>HTMLプレビューと隔離"]
```

## 定義ジャンプ

表の「行」を含む行で「単語」を⌘クリック（またはクリックしてF12）し、「結果」のとおりになるか確かめます。

- 移動: 一覧を出さずにその行へ移動する
- 一覧: 候補の一覧が出る。先頭は表のファイル

同じ名前の定義をわざと複数のファイルに置いてあります（`connect`、`formatPrice`、`New`、`charge`、`of`、`sock_open`）。名前だけで探すと候補が複数出る場面で、ローカル変数やimportを手がかりに1件に絞れることを確かめるためです。

### Rust（rust/src）

| ファイル | 行 | 単語 | 結果 |
|---|---|---|---|
| main.rs | `let session = connect(` | `connect` | 移動: net/client.rs の `pub fn connect`（`use` したほう） |
| main.rs | `db::connect(retries)` | `connect` | 移動: db/mod.rs の `pub fn connect` |
| main.rs | `let retries = retries * 2` | 右辺の `retries` | 移動: `let retries = 3`（初期化式の中は前の変数） |
| main.rs | `s.host, retries` | `retries` | 移動: `let retries = retries * 2`（あとから定義し直したほう） |
| main.rs | `s.host, retries` の行 | `NetSession` | 移動: net/client.rs の `pub struct Session`（`as` の別名） |
| main.rs | `label(&session), name` | `name` | 移動: `if let Some(name)` |
| net/client.rs | `log(host, attempt)` | `attempt` | 移動: `for attempt in` |

### JavaScript / TypeScript（web）

| ファイル | 行 | 単語 | 結果 |
|---|---|---|---|
| app.js | `${price(total)}` | `price` | 移動: lib/format.js の `formatPrice`（別名の元の名前で探す） |
| app.js | `${price(total)}` の行 | `formatDate` | 移動: lib/format.js の `formatDate` |
| app.js | `legacy.formatPrice(total)` | `formatPrice` | 移動: legacy/format.js の `formatPrice`（`import * as legacy`） |
| app.js | `import { formatPrice as price` | `formatPrice` | 移動: lib/format.js の `formatPrice` |
| app.js | `total += item.price` | `item` | 移動: `for (const item of items)` |
| app.js | `total += item.price` | `TAX` | 移動: `const TAX` |
| app.js | `total -= coupon.amount` | `coupon` | 移動: `export function checkout`（分割代入の引数） |
| types.ts | `this.radius ** 2 * scale` | `scale` | 移動: クラスのメソッドの `area(scale: number): number {`（interfaceの引数ではない） |
| Button.tsx | `{label} (` | `label` | 移動: `export function Button` |
| Button.tsx | `new Circle(2)` | `Circle` | 移動: types.ts の `export class Circle` |
| Button.tsx | `shape.area(1)` | `area` | 一覧: 先頭は types.ts（`shape` の型は分からないので、同名のメソッドが並ぶ） |

### Python（python/shop）

| ファイル | 行 | 単語 | 結果 |
|---|---|---|---|
| views.py | `order = PlacedOrder(` | `PlacedOrder` | 移動: models.py の `class Order(Model)`（相対importの別名） |
| views.py | `log.write(` | `log` | 移動: `with ... as log` |
| views.py | `payments.charge(order)` | `charge` | 移動: payments.py の `def charge`（refunds.py にも同名あり） |
| models.py | `return subtotal` | `subtotal` | 移動: `subtotal = sum` |
| models.py | 2つ目の `def save(self):` | `save` | 移動: 1つ目の `def save(self):`（定義の名前そのものをクリックすると、同名のほかの定義へ） |

### Go（go）

| ファイル | 行 | 単語 | 結果 |
|---|---|---|---|
| cmd/app/main.go | `db.New("orders")` | `New` | 移動: internal/store/store.go の `func New`（別名つきimport） |
| cmd/app/main.go | `cache.New(16)` | `New` | 移動: internal/cache/cache.go の `func New` |
| cmd/app/main.go | `c.Put(key, i)` | `key` | 移動: `for i, key := range` |
| internal/cache/cache.go | `c.data[key] = value` | `c` | 移動: `func (c *Cache) Put`（レシーバー） |

### Java（java/src/main/java/com/example）

| ファイル | 行 | 単語 | 結果 |
|---|---|---|---|
| shop/App.java | `Money.of(100)` | `of` | 移動: util/Money.java の `of`（util/Range.java にも同名あり） |
| shop/App.java | `Money.of(100)` | `Money` | 移動: util/Money.java の `public record Money` |
| shop/App.java | `app.cart.add(arg` | `arg` | 移動: `for (String arg : args)` |
| shop/App.java | `forEach(item ->` | `println(item)` の `item` | 移動: 同じ行のラムダの引数 |

### C / C++（c、cpp）

| ファイル | 行 | 単語 | 結果 |
|---|---|---|---|
| c/main.c | `int fd = sock_open(` | `sock_open` | 一覧: 先頭は net/sock.c（`#include "net/sock.h"` に当たるもの。legacy/sock.c は後ろ） |
| c/main.c | `if (verbose)` | `verbose` | 移動: `static int verbose` |
| c/main.c | `argv[i]` | `i` | 移動: `for (int i` |
| cpp/main.cpp | `total += size` | 右の `size` | 移動: `for (const auto &size` |
| cpp/main.cpp | `return factor * 2` | `factor` | 移動: `[](int factor)` |
| cpp/main.cpp | `square.area()` | `area` | 一覧: 先頭は shapes.hpp |

### Ruby（ruby）

| ファイル | 行 | 単語 | 結果 |
|---|---|---|---|
| app.rb | `greeter.greet(name)` | `name` | 移動: `do \|name, index\|` |
| app.rb | `greeter.greet(name)` | `greeter` | 移動: `greeter = Greeter.new` |
| app.rb | `warn error.message` | `error` | 移動: `rescue StandardError => error` |
| app.rb | `greeter = Greeter.new` | `Greeter` | 移動: lib/greeter.rb の `class Greeter` |

この表と同じ内容を [core/src/playground_tests.rs](../core/src/playground_tests.rs) で自動テストしています。表を変えたらテストも合わせて変えてください。

```bash
cargo test -p cv-core playground
```

## ハイライト

ファイルを開いて、色分けされることを確かめます。上の言語のほか、ハイライトだけに対応している言語のサンプルが data/ にあります（JSON、YAML、TOML、Bash、CSS）。

## プレビュー

| ファイル | 確かめること |
|---|---|
| docs/markdown.md | ⌘⇧Vで、見出し・表・タスクリスト・脚注・コードブロックのハイライト・画像（`../preview/logo.svg`）が表示される。末尾の埋め込みスクリプトとイベント属性は動かない（ダイアログが出ない） |
| docs/diagrams.md | mermaidの図が6つ表示される。最後の書き間違えた図はエラーの表示になり、ほかの図は壊れない |
| preview/index.html | CSSと画像が反映される。ボタンの回数が増える、ダイアログが出る、フォームの送信値が表示される。「アプリ本体からの隔離」の表がすべて「想定どおり」になる |
| preview/logo.svg | 画像として表示される |
| このREADME | 冒頭の図が表示される |

## タブと分割

- ツリーでファイルを順にクリックすると、斜体の一時タブが置き換わっていく。ダブルクリックすると固定タブになる
- 定義ジャンプ（⌘⌥クリック、または⌥F12）で、移動先が右側に開く
- ⌘\ で右に分割し、⌘1・⌘2で領域を行き来する。タブをドラッグして別の領域へ移せる
- ⌘[ と ⌘] で、ジャンプする前の位置との間を行き来できる
