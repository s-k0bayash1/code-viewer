; 定義ジャンプ用のスコープ・ローカル定義・importのクエリ（C++）

[
  (function_definition)
  (compound_statement)
  (for_statement)
  (for_range_loop)
  (lambda_expression)
  (catch_clause)
] @scope

; 引数は関数定義のものだけ（プロトタイプの引数は除く）
(function_definition
  declarator: (function_declarator
    parameters: (parameter_list (parameter_declaration declarator: (_) @def.pattern))))
(function_definition
  declarator: (pointer_declarator
    declarator: (function_declarator
      parameters: (parameter_list (parameter_declaration declarator: (_) @def.pattern)))))
(function_definition
  declarator: (function_declarator
    parameters: (parameter_list (optional_parameter_declaration declarator: (_) @def.pattern))))
(function_definition
  declarator: (reference_declarator
    (function_declarator
      parameters: (parameter_list (parameter_declaration declarator: (_) @def.pattern)))))
(lambda_expression
  declarator: (abstract_function_declarator
    parameters: (parameter_list (parameter_declaration declarator: (_) @def.pattern))))
(catch_clause
  parameters: (parameter_list (parameter_declaration declarator: (_) @def.pattern)))
(declaration declarator: (_) @def.pattern)
(for_range_loop declarator: (_) @def.pattern)

(preproc_include path: (string_literal) @import.source)
