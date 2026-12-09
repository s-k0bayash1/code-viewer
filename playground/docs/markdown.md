# Markdownプレビューの確認

⌘⇧V でプレビューに切り替えて、表示を確かめます。

## 文字の装飾

**太字**、*斜体*、~~取り消し線~~、`インラインのコード`、[HTMLプレビューのページへのリンク](../preview/index.html)。

> 引用です。
> 2行目です。

脚注も使えます[^1]。

[^1]: これが脚注です。

## リスト

- 箇条書き
  - 入れ子
- [x] 終わったタスク
- [ ] 終わっていないタスク

1. 番号つき
2. リスト

## 表

| 機能 | キー | 備考 |
|---|:---:|---:|
| 定義ジャンプ | ⌘クリック | 右寄せ |
| ファイルを開く | ⌘P | |

## 画像

同じフォルダの外（`../preview/`）にある画像を相対パスで表示します。

![ロゴ](../preview/logo.svg)

## コードブロックのハイライト

```rust
fn main() {
    let name = "world";
    println!("Hello, {name}!");
}
```

```typescript
const greet = (name: string): string => `Hello, ${name}!`;
```

```python
def greet(name: str) -> str:
    return f"Hello, {name}!"
```

```go
func Greet(name string) string { return "Hello, " + name + "!" }
```

```json
{ "name": "world", "count": 3 }
```

```text
言語を指定しないコードブロックは、ハイライトせずにそのまま表示します。
```

## 埋め込んだスクリプトが動かないこと

下にはスクリプトとイベント属性を書いてありますが、実行されないのが想定どおりです。ダイアログが出たり、この段落のあとに「スクリプトが動いた」と表示されたりしたら問題です。

<script>document.write('スクリプトが動いた'); alert('スクリプトが動いた');</script>
<img src="does-not-exist.png" alt="（読み込めない画像）" onerror="alert('onerrorが動いた')">
