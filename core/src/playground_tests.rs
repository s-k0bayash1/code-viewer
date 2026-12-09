//! `playground/` の定義ジャンプが、`playground/README.md` に書いた期待どおりに動くことを確かめる。
//! READMEの確認手順を変えたら、ここも合わせて変える。

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::OnceLock;

use crate::resolve::lookup;
use crate::Index;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../playground")
}

fn index() -> &'static Index {
    static INDEX: OnceLock<Index> = OnceLock::new();
    INDEX.get_or_init(|| Index::build(&root().canonicalize().unwrap(), &AtomicBool::new(false)))
}

enum Expect {
    /// 一覧を出さずに、このファイルの、この文字列を含む行へ移動する
    Jump(&'static str, &'static str),
    /// 一覧を出し、先頭はこのファイル
    List(&'static str),
}

/// `file` の中で `line_has` を含む `line_nth` 番目の行にある、`word` の `nth` 番目を⌘クリックする
struct Case {
    file: &'static str,
    line_has: &'static str,
    line_nth: usize,
    word: &'static str,
    nth: usize,
    expect: Expect,
}

const fn c(file: &'static str, line_has: &'static str, word: &'static str, nth: usize, expect: Expect) -> Case {
    Case { file, line_has, line_nth: 0, word, nth, expect }
}

use Expect::{Jump, List};

const CASES: &[Case] = &[
    // Rust
    c("rust/src/main.rs", "let session = connect(", "connect", 0, Jump("rust/src/net/client.rs", "pub fn connect")),
    c("rust/src/main.rs", "db::connect(retries)", "connect", 0, Jump("rust/src/db/mod.rs", "pub fn connect")),
    c("rust/src/main.rs", "let retries = retries * 2", "retries", 1, Jump("rust/src/main.rs", "let retries = 3")),
    c("rust/src/main.rs", "s.host, retries", "retries", 0, Jump("rust/src/main.rs", "let retries = retries * 2")),
    c("rust/src/main.rs", "s.host, retries", "NetSession", 0, Jump("rust/src/net/client.rs", "pub struct Session")),
    c("rust/src/main.rs", "label(&session), name", "name", 0, Jump("rust/src/main.rs", "if let Some(name)")),
    c("rust/src/net/client.rs", "log(host, attempt)", "attempt", 0, Jump("rust/src/net/client.rs", "for attempt in")),
    // JavaScript / TypeScript
    c("web/app.js", "${price(total)}", "price", 0, Jump("web/lib/format.js", "export function formatPrice")),
    c("web/app.js", "${price(total)}", "formatDate", 0, Jump("web/lib/format.js", "export function formatDate")),
    c("web/app.js", "legacy.formatPrice(total)", "formatPrice", 0, Jump("web/legacy/format.js", "export function formatPrice")),
    c("web/app.js", "import { formatPrice as price", "formatPrice", 0, Jump("web/lib/format.js", "export function formatPrice")),
    c("web/app.js", "total += item.price", "item", 0, Jump("web/app.js", "for (const item of items)")),
    c("web/app.js", "total += item.price", "TAX", 0, Jump("web/app.js", "const TAX")),
    c("web/app.js", "total -= coupon.amount", "coupon", 0, Jump("web/app.js", "export function checkout")),
    c("web/types.ts", "this.radius ** 2 * scale", "scale", 0, Jump("web/types.ts", "area(scale: number): number {")),
    c("web/Button.tsx", "{label} (", "label", 0, Jump("web/Button.tsx", "export function Button")),
    c("web/Button.tsx", "new Circle(2)", "Circle", 0, Jump("web/types.ts", "export class Circle")),
    c("web/Button.tsx", "shape.area(1)", "area", 0, List("web/types.ts")),
    // Python
    c("python/shop/views.py", "order = PlacedOrder(", "PlacedOrder", 0, Jump("python/shop/models.py", "class Order(Model)")),
    c("python/shop/views.py", "log.write(", "log", 0, Jump("python/shop/views.py", "as log")),
    c("python/shop/views.py", "payments.charge(order)", "charge", 0, Jump("python/shop/payments.py", "def charge")),
    c("python/shop/models.py", "return subtotal", "subtotal", 0, Jump("python/shop/models.py", "subtotal = sum")),
    Case {
        file: "python/shop/models.py",
        line_has: "def save(self):",
        line_nth: 1,
        word: "save",
        nth: 0,
        expect: Jump("python/shop/models.py", "def save(self):"),
    },
    // Go
    c("go/cmd/app/main.go", "db.New(\"orders\")", "New", 0, Jump("go/internal/store/store.go", "func New")),
    c("go/cmd/app/main.go", "cache.New(16)", "New", 0, Jump("go/internal/cache/cache.go", "func New")),
    c("go/cmd/app/main.go", "c.Put(key, i)", "key", 0, Jump("go/cmd/app/main.go", "for i, key := range")),
    c("go/internal/cache/cache.go", "c.data[key] = value", "c", 0, Jump("go/internal/cache/cache.go", "func (c *Cache) Put")),
    // Java
    c("java/src/main/java/com/example/shop/App.java", "Money.of(100)", "of", 0, Jump("java/src/main/java/com/example/util/Money.java", "public static Money of")),
    c("java/src/main/java/com/example/shop/App.java", "Money.of(100)", "Money", 0, Jump("java/src/main/java/com/example/util/Money.java", "public record Money")),
    c("java/src/main/java/com/example/shop/App.java", "app.cart.add(arg", "arg", 0, Jump("java/src/main/java/com/example/shop/App.java", "for (String arg : args)")),
    c("java/src/main/java/com/example/shop/App.java", "forEach(item ->", "item", 1, Jump("java/src/main/java/com/example/shop/App.java", "forEach(item ->")),
    // C / C++
    c("c/main.c", "int fd = sock_open(", "sock_open", 0, List("c/net/sock.c")),
    c("c/main.c", "if (verbose)", "verbose", 0, Jump("c/main.c", "static int verbose")),
    c("c/main.c", "argv[i]", "i", 0, Jump("c/main.c", "for (int i")),
    c("cpp/main.cpp", "total += size", "size", 1, Jump("cpp/main.cpp", "for (const auto &size")),
    c("cpp/main.cpp", "return factor * 2", "factor", 1, Jump("cpp/main.cpp", "[](int factor)")),
    c("cpp/main.cpp", "square.area()", "area", 0, List("cpp/shapes.hpp")),
    // Ruby
    c("ruby/app.rb", "greeter.greet(name)", "name", 0, Jump("ruby/app.rb", "do |name, index|")),
    c("ruby/app.rb", "greeter.greet(name)", "greeter", 0, Jump("ruby/app.rb", "greeter = Greeter.new")),
    c("ruby/app.rb", "warn error.message", "error", 0, Jump("ruby/app.rb", "rescue StandardError => error")),
    c("ruby/app.rb", "greeter = Greeter.new", "Greeter", 0, Jump("ruby/lib/greeter.rb", "class Greeter")),
];

/// 行の中で単語として現れる `word` の `nth` 番目のUTF-16列
fn word_col(line: &str, word: &str, nth: usize) -> Option<u32> {
    let is_ident = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
    line.match_indices(word)
        .filter(|(i, _)| {
            let before = line[..*i].chars().next_back();
            let after = line[i + word.len()..].chars().next();
            !before.is_some_and(is_ident) && !after.is_some_and(is_ident)
        })
        .nth(nth)
        .map(|(i, _)| line[..i].encode_utf16().count() as u32)
}

#[test]
fn playground_jumps_match_readme() {
    let idx = index();
    let mut failures = Vec::new();
    for case in CASES {
        let src = std::fs::read_to_string(root().join(case.file)).unwrap();
        let lines: Vec<&str> = src.lines().collect();
        let Some(line) = lines.iter().enumerate().filter(|(_, l)| l.contains(case.line_has)).nth(case.line_nth).map(|(i, _)| i) else {
            failures.push(format!("{}: 「{}」の行がない", case.file, case.line_has));
            continue;
        };
        let col = word_col(lines[line], case.word, case.nth).unwrap();
        let r = lookup(Some(idx), case.file, Some(&src), case.word, Some((line as u32, col)));
        let label = format!("{} の「{}」", case.file, case.word);
        let first = r.items.first();
        match case.expect {
            Jump(path, text) => {
                let ok = r.jump
                    && first.is_some_and(|d| {
                        let target = std::fs::read_to_string(root().join(&d.path)).unwrap();
                        d.path == path && target.lines().nth(d.line as usize).is_some_and(|l| l.contains(text))
                    });
                if !ok {
                    failures.push(format!("{label}: {path} の「{text}」へ移動するはず。結果: jump={} {:?}", r.jump, r.items.iter().map(|d| format!("{}:{}", d.path, d.line + 1)).collect::<Vec<_>>()));
                }
            }
            List(path) => {
                let ok = !r.jump && r.items.len() >= 2 && first.is_some_and(|d| d.path == path);
                if !ok {
                    failures.push(format!("{label}: 一覧の先頭が {path} のはず。結果: jump={} {:?}", r.jump, r.items.iter().map(|d| format!("{}:{}", d.path, d.line + 1)).collect::<Vec<_>>()));
                }
            }
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}
