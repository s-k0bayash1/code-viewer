; 定義ジャンプ用のスコープ・ローカル定義・importのクエリ（Python）

[
  (function_definition)
  (lambda)
  (class_definition)
  (list_comprehension)
  (set_comprehension)
  (dictionary_comprehension)
  (generator_expression)
] @scope

(parameters (_) @def.pattern)
(lambda_parameters (_) @def.pattern)
(assignment left: (_) @def.pattern)
(for_statement left: (_) @def.pattern)
(for_in_clause left: (_) @def.pattern)
(as_pattern alias: (as_pattern_target) @def.pattern)
(named_expression name: (identifier) @def)
(function_definition name: (identifier) @def.outer)
(class_definition name: (identifier) @def.outer)

(import_from_statement
  module_name: (_) @import.source)
(import_from_statement
  module_name: (_) @import.source
  name: (dotted_name . (identifier) @import.name .))
(import_from_statement
  module_name: (_) @import.source
  name: (aliased_import
    name: (dotted_name . (identifier) @import.name .)
    alias: (identifier) @import.alias))
(import_statement
  name: (dotted_name) @import.source)
(import_statement
  name: (aliased_import
    name: (dotted_name) @import.source
    alias: (identifier) @import.alias))
