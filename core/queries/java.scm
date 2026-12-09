; 定義ジャンプ用のスコープ・ローカル定義・importのクエリ（Java）

[
  (class_body)
  (method_declaration)
  (constructor_declaration)
  (lambda_expression)
  (block)
  (for_statement)
  (enhanced_for_statement)
  (catch_clause)
  (try_with_resources_statement)
] @scope

(formal_parameter name: (identifier) @def)
(spread_parameter (variable_declarator name: (identifier) @def))
(local_variable_declaration declarator: (variable_declarator name: (identifier) @def))
(field_declaration declarator: (variable_declarator name: (identifier) @def))
(enhanced_for_statement name: (identifier) @def)
(catch_formal_parameter name: (identifier) @def)
(lambda_expression parameters: (identifier) @def)
(inferred_parameters (identifier) @def)
(resource name: (identifier) @def)

(import_declaration
  (scoped_identifier
    scope: (_) @import.source
    name: (identifier) @import.name))
(import_declaration
  (scoped_identifier) @import.source
  (asterisk))
