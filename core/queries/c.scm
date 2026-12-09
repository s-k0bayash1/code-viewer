; 定義ジャンプ用のスコープ・ローカル定義・importのクエリ（C）

[
  (function_definition)
  (compound_statement)
  (for_statement)
] @scope

; 引数は関数定義のものだけ（プロトタイプの引数は除く）
(function_definition
  declarator: (function_declarator
    parameters: (parameter_list (parameter_declaration declarator: (_) @def.pattern))))
(function_definition
  declarator: (pointer_declarator
    declarator: (function_declarator
      parameters: (parameter_list (parameter_declaration declarator: (_) @def.pattern)))))
(declaration declarator: (_) @def.pattern)

(preproc_include path: (string_literal) @import.source)
