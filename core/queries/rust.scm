; 定義ジャンプ用のスコープ・ローカル定義・importのクエリ（Rust）

[
  (function_item)
  (closure_expression)
  (block)
  (for_expression)
  (match_arm)
  (if_expression)
  (while_expression)
] @scope

; 引数は本体のある関数のものだけ（traitのメソッド宣言や関数ポインタ型の引数は除く）
(function_item parameters: (parameters (parameter pattern: (_) @def.pattern)))
(closure_parameters (_) @def.pattern)
(let_declaration pattern: (_) @def.pattern)
(let_condition pattern: (_) @def.pattern)
(for_expression pattern: (_) @def.pattern)
(match_arm pattern: (match_pattern) @def.pattern)

(use_declaration
  argument: (scoped_identifier
    path: (_) @import.source
    name: (identifier) @import.name))
(use_declaration
  argument: (use_as_clause
    path: (scoped_identifier
      path: (_) @import.source
      name: (identifier) @import.name)
    alias: (identifier) @import.alias))
(scoped_use_list
  path: (_) @import.source
  list: (use_list (identifier) @import.name))
(scoped_use_list
  path: (_) @import.source
  list: (use_list
    (use_as_clause
      path: (identifier) @import.name
      alias: (identifier) @import.alias)))
