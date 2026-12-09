//! ファイル内の解決（ローカル変数・引数・import）のテスト

use std::sync::atomic::AtomicBool;

use crate::resolve::{analyze, check_queries, lookup, ModPath};
use crate::Index;

/// `src` 中で単語として現れる `word` の `nth` 番目（0始まり）の位置（行, UTF-16列）
fn pos(src: &str, word: &str, nth: usize) -> (u32, u32) {
    let is_ident = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
    let mut found = 0;
    for (i, _) in src.match_indices(word) {
        let before = src[..i].chars().next_back();
        let after = src[i + word.len()..].chars().next();
        if before.is_some_and(is_ident) || after.is_some_and(is_ident) {
            continue;
        }
        if found == nth {
            let line_start = src[..i].rfind('\n').map(|p| p + 1).unwrap_or(0);
            let line = src[..line_start].matches('\n').count() as u32;
            let col = src[line_start..i].encode_utf16().count() as u32;
            return (line, col);
        }
        found += 1;
    }
    panic!("`{word}` の {nth} 番目が見つからない");
}

#[derive(Debug, PartialEq)]
enum R {
    /// ファイル内の定義へ移動する
    Local((u32, u32)),
    /// クリックした位置が定義そのもの
    AtDef,
    /// ファイル内では決まらない（索引で探す）
    NotLocal,
}

fn click(path: &str, src: &str, word: &str, nth: usize) -> R {
    let r = lookup(None, path, Some(src), word, Some(pos(src, word, nth)));
    if r.at_definition {
        R::AtDef
    } else if let Some(d) = r.items.first() {
        assert_eq!(d.path, path);
        R::Local((d.line, d.col))
    } else {
        R::NotLocal
    }
}

fn local(src: &str, word: &str, nth: usize) -> R {
    R::Local(pos(src, word, nth))
}

fn seg(s: &[&str]) -> Vec<String> {
    s.iter().map(|s| s.to_string()).collect()
}

#[test]
fn resolve_queries_compile() {
    assert_eq!(check_queries(), Vec::<String>::new());
}

#[test]
fn rust_locals() {
    let p = "src/a.rs";
    let s = r#"use crate::net::client::{Client, connect as dial};
fn run(a: i32, (b, c): (i32, i32)) -> i32 {
    let x = a + b;
    let x = x * c;
    let f = |n| n + x;
    if let Some(v) = opt { use_it(v); }
    match r { Ok(val) => val, Err(None) => 0 }
    let p = Point { x, y: 1 };
    p.x + Self::x + module::a + f(1)
}
"#;
    assert_eq!(click(p, s, "a", 1), local(s, "a", 0), "引数");
    assert_eq!(click(p, s, "b", 1), local(s, "b", 0), "タプルパターンの引数");
    assert_eq!(click(p, s, "x", 2), local(s, "x", 0), "初期化式の中は前の x");
    assert_eq!(click(p, s, "x", 3), local(s, "x", 1), "シャドーイング");
    assert_eq!(click(p, s, "n", 1), local(s, "n", 0), "クロージャの引数");
    assert_eq!(click(p, s, "v", 1), local(s, "v", 0), "if let");
    assert_eq!(click(p, s, "val", 1), local(s, "val", 0), "match");
    assert_eq!(click(p, s, "x", 4), local(s, "x", 1), "フィールドの省略記法");
    assert_eq!(click(p, s, "f", 1), local(s, "f", 0), "クロージャの呼び出し");
    assert_eq!(click(p, s, "x", 1), R::AtDef, "定義そのもの");
    assert_eq!(click(p, s, "x", 5), R::NotLocal, "フィールドアクセス");
    assert_eq!(click(p, s, "x", 6), R::NotLocal, "パス修飾");
    assert_eq!(click(p, s, "a", 2), R::NotLocal, "モジュールのパス");
    assert_eq!(click(p, s, "None", 0), R::NotLocal, "大文字のパターンは束縛ではない");
    assert_eq!(click(p, s, "use_it", 0), R::NotLocal, "関数");
}

#[test]
fn rust_imports() {
    let p = "src/a.rs";
    let s = "use crate::net::client::{Client, connect as dial};\nuse crate::util;\nfn f() { Client::new(); dial(); util::helper(); crate::x::y::z(); }\n";
    let a = analyze(p, s, pos(s, "Client", 1).0, pos(s, "Client", 1).1, "Client").unwrap();
    assert_eq!(a.hint.unwrap().segs, seg(&["net", "client"]));
    let (l, c) = pos(s, "dial", 1);
    let a = analyze(p, s, l, c, "dial").unwrap();
    assert_eq!(a.search.as_deref(), Some("connect"), "別名は元の名前で探す");
    let (l, c) = pos(s, "helper", 0);
    let a = analyze(p, s, l, c, "helper").unwrap();
    assert_eq!(a.hint.unwrap().segs, seg(&["util"]), "use したモジュールで修飾");
    let (l, c) = pos(s, "z", 0);
    let a = analyze(p, s, l, c, "z").unwrap();
    assert_eq!(a.hint.unwrap().segs, seg(&["x", "y"]), "crate:: からのパス");

    // 別crateのパスは、crate名を除いて照合する
    let s = "use cv_core::resolve::{lookup, DefLookup};\nfn f() { lookup(); }\n";
    let (l, c) = pos(s, "lookup", 1);
    let a = analyze("app/src/main.rs", s, l, c, "lookup").unwrap();
    assert!(a.hint.unwrap().matches("core/src/resolve.rs"));
}

#[test]
fn javascript_locals_and_imports() {
    let p = "ui/app.js";
    let s = r#"import { foo as bar, baz } from './lib/util.js';
import * as ns from '../shared/x';
const { a, b: renamed } = obj;
function outer(p, { q }, [r], s = p) {
  const inner = () => p + q + r + a + renamed;
  for (const item of list) { use(item); }
  try {} catch (err) { log(err); }
  return obj.p + bar() + ns.thing() + baz;
}
const late = () => helper();
function helper() {}
const { x } = require('./mod');
x();
"#;
    assert_eq!(click(p, s, "p", 2), local(s, "p", 0), "引数");
    assert_eq!(click(p, s, "p", 1), local(s, "p", 0), "既定値の中の引数");
    assert_eq!(click(p, s, "q", 1), local(s, "q", 0), "分割代入の引数");
    assert_eq!(click(p, s, "r", 1), local(s, "r", 0), "配列パターンの引数");
    assert_eq!(click(p, s, "a", 1), local(s, "a", 0), "ファイル直下の分割代入");
    assert_eq!(click(p, s, "renamed", 1), local(s, "renamed", 0));
    assert_eq!(click(p, s, "item", 1), local(s, "item", 0), "for...of");
    assert_eq!(click(p, s, "err", 1), local(s, "err", 0), "catch");
    assert_eq!(click(p, s, "helper", 0), local(s, "helper", 1), "後で定義される関数");
    assert_eq!(click(p, s, "p", 3), R::NotLocal, "プロパティ");
    assert_eq!(click(p, s, "b", 0), R::NotLocal, "分割代入のキー");

    let at = |w: &str, n: usize| {
        let (l, c) = pos(s, w, n);
        analyze(p, s, l, c, w).unwrap()
    };
    let a = at("bar", 1);
    assert_eq!(a.search.as_deref(), Some("foo"));
    assert_eq!(a.hint, Some(ModPath { segs: seg(&["ui", "lib", "util"]), exact: true, guess: false }));
    assert_eq!(at("baz", 1).hint.unwrap().segs, seg(&["ui", "lib", "util"]));
    assert_eq!(at("thing", 0).hint.unwrap().segs, seg(&["shared", "x"]), "名前空間import");
    assert_eq!(at("x", 1).hint.unwrap().segs, seg(&["ui", "mod"]), "require");
    assert_eq!(at("bar", 0).search.as_deref(), Some("foo"), "import文の上でも");
}

#[test]
fn typescript_parameters() {
    let p = "src/a.ts";
    let s = "function f(x: number, y?: Opts, z: number = x): number {\n  return x + (y?.n ?? z);\n}\n";
    assert_eq!(click(p, s, "x", 2), local(s, "x", 0));
    assert_eq!(click(p, s, "y", 1), local(s, "y", 0));
    assert_eq!(click(p, s, "z", 1), local(s, "z", 0));
    assert_eq!(click(p, s, "n", 0), R::NotLocal);
    let s2 = "const C = (props: P) => <div>{props.a}</div>;\n";
    assert_eq!(click("src/a.tsx", s2, "props", 1), local(s2, "props", 0), "TSX");
}

#[test]
fn python_locals_and_imports() {
    let p = "app/views.py";
    let s = r#"from .models import User as U
from pkg import helpers
from . import forms
import pkg.sub
class C:
    attr = 1
    def m(self, n, *rest, key=None, **kw):
        total = n
        for i in range(n):
            total = total + i
        with open(n) as fh:
            pass
        return attr, self.total, fh, rest, kw, key
def f(x=1):
    ys = [z * x for z in range(x)]
    return f(x=x), ys, U, helpers.run(), pkg.sub.go(), forms.clean()
"#;
    assert_eq!(click(p, s, "n", 1), local(s, "n", 0), "引数");
    assert_eq!(click(p, s, "total", 2), local(s, "total", 0), "代入の右辺は前の定義");
    assert_eq!(click(p, s, "i", 1), local(s, "i", 0), "for");
    assert_eq!(click(p, s, "fh", 1), local(s, "fh", 0), "with ... as");
    assert_eq!(click(p, s, "attr", 1), R::NotLocal, "メソッドからクラス変数は見えない");
    assert_eq!(click(p, s, "total", 3), R::NotLocal, "属性");
    assert_eq!(click(p, s, "z", 0), local(s, "z", 1), "内包表記");
    assert_eq!(click(p, s, "x", 3), R::NotLocal, "キーワード引数の名前");
    assert_eq!(click(p, s, "x", 4), local(s, "x", 0));
    assert_eq!(click(p, s, "f", 1), local(s, "f", 0), "ファイル直下の関数");
    assert_eq!(click(p, s, "m", 0), R::NotLocal, "関数名そのものは索引で探す（ほかの同名の定義を出す）");
    assert_eq!(click(p, s, "rest", 1), local(s, "rest", 0));
    assert_eq!(click(p, s, "key", 1), local(s, "key", 0));

    let at = |w: &str, n: usize| {
        let (l, c) = pos(s, w, n);
        analyze(p, s, l, c, w).unwrap()
    };
    let a = at("U", 1);
    assert_eq!(a.search.as_deref(), Some("User"));
    assert_eq!(a.hint, Some(ModPath { segs: seg(&["app", "models"]), exact: true, guess: false }), "相対import");
    assert_eq!(at("run", 0).hint.unwrap().segs, seg(&["pkg", "helpers"]));
    assert_eq!(at("go", 0).hint.unwrap().segs, seg(&["pkg", "sub"]));
    assert!(at("clean", 0).hint.unwrap().matches("app/forms.py"), "相対importしたモジュールで修飾");
}

#[test]
fn go_locals_and_imports() {
    let p = "cmd/server/main.go";
    let s = r#"package main

import (
	"example.com/proj/internal/util"
	alias "example.com/proj/pkg/v2"
)

var global = 1

func (s *Server) Run(ctx context.Context, name string) error {
	x := util.Do(ctx)
	for i, v := range items {
		_ = i + v + global
	}
	t := T{name: name}
	util := t
	return s.err(x, util.Do(), alias.New())
}
"#;
    assert_eq!(click(p, s, "ctx", 1), local(s, "ctx", 0));
    assert_eq!(click(p, s, "s", 1), local(s, "s", 0), "レシーバー");
    assert_eq!(click(p, s, "x", 1), local(s, "x", 0));
    assert_eq!(click(p, s, "v", 1), local(s, "v", 0), "range");
    assert_eq!(click(p, s, "global", 1), local(s, "global", 0), "パッケージ変数");
    assert_eq!(click(p, s, "name", 1), R::NotLocal, "複合リテラルのキー");
    assert_eq!(click(p, s, "name", 2), local(s, "name", 0));
    let (l, c) = pos(s, "Do", 0);
    let a = analyze(p, s, l, c, "Do").unwrap();
    assert!(a.hint.as_ref().unwrap().matches("internal/util/do.go"), "{:?}", a.hint);
    assert!(!a.hint.unwrap().matches("internal/other/do.go"));
    let (l, c) = pos(s, "Do", 1);
    let a = analyze(p, s, l, c, "Do").unwrap();
    assert!(a.hint.is_none(), "修飾側がローカル変数ならimportを手がかりにしない");
    let (l, c) = pos(s, "New", 0);
    let a = analyze(p, s, l, c, "New").unwrap();
    assert!(a.hint.unwrap().matches("pkg/v2/new.go"), "別名つきimport");
}

#[test]
fn java_locals() {
    let p = "src/main/java/com/x/A.java";
    let s = r#"package com.x;
import com.y.Util;
class A {
    int count;
    void run(int n, String... rest) {
        int total = n + count;
        for (String r : rest) { log(r); }
        list.forEach(item -> use(item));
        try (var in = open()) { in.read(); } catch (Exception e) { log(e); }
        this.count = total;
        Util.go();
    }
}
"#;
    assert_eq!(click(p, s, "n", 1), local(s, "n", 0));
    assert_eq!(click(p, s, "count", 1), local(s, "count", 0), "フィールド");
    assert_eq!(click(p, s, "r", 1), local(s, "r", 0));
    assert_eq!(click(p, s, "item", 1), local(s, "item", 0), "ラムダ");
    assert_eq!(click(p, s, "in", 1), local(s, "in", 0), "try-with-resources");
    assert_eq!(click(p, s, "e", 1), local(s, "e", 0));
    assert_eq!(click(p, s, "count", 2), R::NotLocal, "this.count");
    assert_eq!(click(p, s, "log", 0), R::NotLocal, "メソッド呼び出し");
    let (l, c) = pos(s, "go", 0);
    let a = analyze(p, s, l, c, "go").unwrap();
    assert!(a.hint.unwrap().matches("src/main/java/com/y/Util.java"));
}

#[test]
fn c_and_cpp_locals() {
    let s = "#include \"net/sock.h\"\nstatic int count;\nint sum(int *xs, int n) {\n  int total = 0;\n  for (int i = 0; i < n; i++) total += xs[i];\n  int proto(int z);\n  return total + count + p->n;\n}\n";
    for p in ["src/a.c", "src/a.cpp"] {
        assert_eq!(click(p, s, "xs", 1), local(s, "xs", 0), "{p} ポインタ引数");
        assert_eq!(click(p, s, "n", 1), local(s, "n", 0), "{p}");
        assert_eq!(click(p, s, "i", 2), local(s, "i", 0), "{p} for");
        assert_eq!(click(p, s, "total", 2), local(s, "total", 0), "{p}");
        assert_eq!(click(p, s, "count", 1), local(s, "count", 0), "{p} ファイル直下");
        assert_eq!(click(p, s, "n", 2), R::NotLocal, "{p} メンバー");
        assert_eq!(click(p, s, "z", 0), R::NotLocal, "{p} プロトタイプの引数は定義にしない");
        let (l, c) = pos(s, "xs", 1);
        let a = analyze(p, s, l, c, "xs").unwrap();
        assert!(a.file_imports.iter().any(|m| m.matches("lib/net/sock.c")), "{p} include");
    }
    let s = "void f() {\n  for (auto &item : items) use(item);\n  auto g = [](int k) { return k; };\n  ns::item();\n}\n";
    let p = "src/a.cpp";
    assert_eq!(click(p, s, "item", 1), local(s, "item", 0), "範囲for");
    assert_eq!(click(p, s, "k", 1), local(s, "k", 0), "ラムダ");
    assert_eq!(click(p, s, "item", 2), R::NotLocal, "名前空間の修飾");
}

#[test]
fn ruby_locals() {
    let p = "lib/a.rb";
    let s = r#"require_relative 'support/helper'
top = 1
class Foo
  def run(n, opt = n, *rest, key: 1, &blk)
    total = n
    items.each do |item|
      total += item
    end
    [1].map { |x| x + key }
    total.to_s + top.to_s
  rescue => err
    log(err)
  end
end
"#;
    assert_eq!(click(p, s, "n", 1), local(s, "n", 0), "既定値の中の引数");
    assert_eq!(click(p, s, "n", 2), local(s, "n", 0));
    assert_eq!(click(p, s, "item", 1), local(s, "item", 0), "ブロック引数");
    assert_eq!(click(p, s, "total", 1), local(s, "total", 0), "ブロックの中から外側の変数");
    assert_eq!(click(p, s, "key", 1), local(s, "key", 0), "キーワード引数");
    assert_eq!(click(p, s, "x", 1), local(s, "x", 0));
    assert_eq!(click(p, s, "err", 1), local(s, "err", 0));
    assert_eq!(click(p, s, "top", 1), R::NotLocal, "メソッドの外の変数は見えない");
    let (l, c) = pos(s, "n", 1);
    let a = analyze(p, s, l, c, "n").unwrap();
    assert!(a.file_imports.iter().any(|m| m.matches("lib/support/helper.rb")));
}

#[test]
fn signature_parameters_do_not_leak() {
    // 本体のない宣言（interface、関数型、trait、Goのinterface）の引数は、外側の定義にしない
    let s = "interface Api { get(url: string): void }\ntype H = (ev: E) => void;\nfunction f(data: D) {\n  const cb: (data: string) => void = g;\n  return [url, ev, data];\n}\n";
    let p = "src/a.ts";
    assert_eq!(click(p, s, "url", 1), R::NotLocal, "interfaceのメソッドの引数");
    assert_eq!(click(p, s, "ev", 1), R::NotLocal, "関数型の引数");
    assert_eq!(click(p, s, "data", 2), local(s, "data", 0), "型注釈の中の引数ではなく f の引数");

    let s = "trait T { fn go(&self, name: &str); }\nfn f() { name(); }\n";
    assert_eq!(click("src/a.rs", s, "name", 1), R::NotLocal, "traitのメソッド宣言の引数");

    let s = "package m\ntype I interface { Do(ctx Ctx) }\ntype F func(arg int)\nfunc g() { _ = ctx; _ = arg }\n";
    assert_eq!(click("a.go", s, "ctx", 1), R::NotLocal, "interfaceのメソッドの引数");
    assert_eq!(click("a.go", s, "arg", 1), R::NotLocal, "関数型の引数");
    let s = "package m\nfunc g() (n int, err error) { f := func(k int) int { return k }; return f(n), err }\n";
    assert_eq!(click("a.go", s, "n", 1), local(s, "n", 0), "名前付きの戻り値");
    assert_eq!(click("a.go", s, "k", 1), local(s, "k", 0), "関数リテラルの引数");
}

#[test]
fn if_let_with_same_name() {
    let s = "fn f(x: Option<i32>) { if let Some(x) = x { use_it(x); } while let Some(y) = y {} }\n";
    let p = "src/a.rs";
    assert_eq!(click(p, s, "x", 2), local(s, "x", 0), "右辺は外側の x");
    assert_eq!(click(p, s, "x", 3), local(s, "x", 1), "本体は新しい x");
    assert_eq!(click(p, s, "y", 1), R::NotLocal);
}

#[test]
fn deeply_nested_pattern_does_not_overflow() {
    // 入れ子の深いパターンでもスタックがあふれない（テストのスレッドはスタックが小さい）
    let depth = 50_000;
    let s = format!("const {}x{} = v;\nx;\n", "[".repeat(depth), "]".repeat(depth));
    let col = 6 + depth as u32;
    let r = lookup(None, "a.js", Some(&s), "x", Some((1, 0)));
    assert_eq!((r.items[0].line, r.items[0].col), (0, col), "深い位置の定義へ解決する");
    let r = lookup(None, "a.js", Some(&s), "x", Some((0, col)));
    assert!(r.at_definition, "深い位置の定義そのもの");
}

#[test]
fn stale_position_is_ignored() {
    let s = "fn f(a: i32) { a }\n";
    // 位置の単語が一致しなければ解析しない
    assert!(analyze("a.rs", s, 0, 0, "a").is_none());
    assert_eq!(click("a.rs", s, "a", 1), local(s, "a", 0));
}

#[test]
fn import_hint_ranks_candidates() {
    let dir = std::env::temp_dir().join(format!("cv-resolve-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for d in ["ui/lib", "ui/other", "src/net", "src/db", "std"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
    }
    let app = "import { open } from './lib/file';\nopen();\nfunction open2() {}\n";
    std::fs::write(dir.join("ui/app.js"), app).unwrap();
    std::fs::write(dir.join("ui/lib/file.js"), "export function open() {}\n").unwrap();
    std::fs::write(dir.join("ui/other/open.js"), "export function open() {}\n").unwrap();
    std::fs::write(dir.join("ui/near.js"), "function open() {}\n").unwrap();
    let main = "use crate::net::connect;\nfn main() { connect(); }\n";
    std::fs::write(dir.join("src/main.rs"), main).unwrap();
    std::fs::write(dir.join("src/net/mod.rs"), "pub fn connect() {}\n").unwrap();
    std::fs::write(dir.join("src/db/mod.rs"), "pub fn connect() {}\n").unwrap();
    std::fs::write(dir.join("src/io.rs"), "pub struct Error;\n").unwrap();
    std::fs::write(dir.join("src/error.rs"), "pub struct Error;\n").unwrap();
    let io = "use std::io::Error;\nfn f() -> Error {}\n";
    std::fs::write(dir.join("src/lib.rs"), io).unwrap();
    let idx = Index::build(&dir, &AtomicBool::new(false));

    // crate名を外して照合した手がかりは、順位を上げるだけで移動はしない
    let r = lookup(Some(&idx), "src/lib.rs", Some(io), "Error", Some(pos(io, "Error", 1)));
    assert!(!r.jump, "{r:?}");
    assert_eq!(r.items[0].path, "src/io.rs");

    let r = lookup(Some(&idx), "ui/app.js", Some(app), "open", Some(pos(app, "open", 1)));
    assert!(r.jump, "{r:?}");
    assert_eq!(r.items[0].path, "ui/lib/file.js");
    assert_eq!(r.items.len(), 3);

    let r = lookup(Some(&idx), "src/main.rs", Some(main), "connect", Some(pos(main, "connect", 1)));
    assert!(r.jump, "{r:?}");
    assert_eq!(r.items[0].path, "src/net/mod.rs");

    // 位置がなければ従来どおり（ディレクトリが近い順で、一覧を出す）
    let r = lookup(Some(&idx), "ui/app.js", None, "open", None);
    assert!(!r.jump);
    assert_eq!(r.items[0].path, "ui/near.js");

    // 関数名そのものをクリックしたときは、同名のほかの定義を一覧に出す
    let r = lookup(Some(&idx), "ui/near.js", Some("function open() {}\n"), "open", Some((0, 9)));
    assert!(!r.at_definition, "{r:?}");
    assert_eq!(r.items.len(), 2);
    assert!(r.items.iter().all(|d| d.path != "ui/near.js"));

    // 索引の定義そのものをクリックしたときは、ほかの候補を一覧に出す
    let db = "pub fn connect() {}\n";
    let r = lookup(Some(&idx), "src/db/mod.rs", Some(db), "connect", Some((0, 7)));
    assert!(!r.at_definition, "{r:?}");
    assert_eq!(r.items.len(), 1);
    assert_eq!(r.items[0].path, "src/net/mod.rs");

    let _ = std::fs::remove_dir_all(&dir);
}
