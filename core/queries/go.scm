; 定義ジャンプ用のスコープ・ローカル定義・importのクエリ（Go）

[
  (function_declaration)
  (method_declaration)
  (func_literal)
  (block)
  (if_statement)
  (for_statement)
  (expression_switch_statement)
  (type_switch_statement)
  (select_statement)
  (expression_case)
  (type_case)
  (default_case)
  (communication_case)
] @scope

; 引数・レシーバー・名前付きの戻り値は本体のある関数のものだけ（interfaceや関数型の引数は除く）
(function_declaration
  parameters: (parameter_list
    [(parameter_declaration name: (identifier) @def)
     (variadic_parameter_declaration name: (identifier) @def)]))
(function_declaration
  result: (parameter_list
    [(parameter_declaration name: (identifier) @def)
     (variadic_parameter_declaration name: (identifier) @def)]))
(method_declaration
  receiver: (parameter_list
    [(parameter_declaration name: (identifier) @def)
     (variadic_parameter_declaration name: (identifier) @def)]))
(method_declaration
  parameters: (parameter_list
    [(parameter_declaration name: (identifier) @def)
     (variadic_parameter_declaration name: (identifier) @def)]))
(method_declaration
  result: (parameter_list
    [(parameter_declaration name: (identifier) @def)
     (variadic_parameter_declaration name: (identifier) @def)]))
(func_literal
  parameters: (parameter_list
    [(parameter_declaration name: (identifier) @def)
     (variadic_parameter_declaration name: (identifier) @def)]))
(func_literal
  result: (parameter_list
    [(parameter_declaration name: (identifier) @def)
     (variadic_parameter_declaration name: (identifier) @def)]))
(short_var_declaration left: (expression_list (identifier) @def))
(var_spec name: (identifier) @def)
(const_spec name: (identifier) @def)
(range_clause left: (expression_list (identifier) @def))
(type_switch_statement alias: (expression_list (identifier) @def))
(receive_statement left: (expression_list (identifier) @def))

(import_spec !name path: (_) @import.source)
(import_spec name: (package_identifier) @import.alias path: (_) @import.source)
