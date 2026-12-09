# mermaidの図

Markdownプレビュー（⌘⇧V）で、下のコードブロックが図になれば成功です。ライト・ダークどちらの表示でも読めることも確かめてください。

## フローチャート

```mermaid
flowchart LR
  open["フォルダを開く"] --> index["定義を索引化"]
  open --> tree["ファイルツリー"]
  tree --> view["コード表示"]
  view -->|⌘クリック| jump["定義ジャンプ"]
  index --> jump
  view -->|⌘⇧V| preview["プレビュー"]
```

## シーケンス図

```mermaid
sequenceDiagram
  actor U as ユーザー
  participant V as views.place
  participant P as payments.charge
  U->>V: 注文する
  V->>P: 支払う
  P-->>V: 金額
  V-->>U: 完了
```

## クラス図

```mermaid
classDiagram
  class Model {
    +save()
  }
  class Order {
    +items
    +discount
    +total()
    +save()
  }
  Model <|-- Order
```

## 状態遷移図

```mermaid
stateDiagram-v2
  [*] --> カート
  カート --> 支払い中: 注文
  支払い中 --> 完了: 成功
  支払い中 --> カート: 失敗
  完了 --> [*]
```

## ER図

```mermaid
erDiagram
  ORDER ||--|{ LINE_ITEM : contains
  ORDER {
    int id
    int discount
  }
  LINE_ITEM {
    string name
    int price
  }
```

## 円グラフ

```mermaid
pie title 言語ごとのサンプルのファイル数
  "Rust" : 4
  "JavaScript/TypeScript" : 5
  "Python" : 5
  "Go" : 4
  "Java・C・C++・Ruby" : 12
```

## 書き間違えた図

下は文法の誤りがある図です。エラーの表示になり、ほかの図やページ全体が壊れないことを確かめます。

```mermaid
flowchart LR
  A --> 
```
