; 定義ジャンプ用のスコープ・ローカル定義・importのクエリ（JavaScript / TypeScript 共通）

[
  (statement_block)
  (function_declaration)
  (function_expression)
  (generator_function_declaration)
  (generator_function)
  (arrow_function)
  (method_definition)
  (for_statement)
  (for_in_statement)
  (catch_clause)
] @scope

; 引数は本体のある関数のものだけ（interfaceや関数型の引数は除く）
(function_declaration parameters: (formal_parameters (_) @def.pattern))
(function_expression parameters: (formal_parameters (_) @def.pattern))
(generator_function_declaration parameters: (formal_parameters (_) @def.pattern))
(generator_function parameters: (formal_parameters (_) @def.pattern))
(arrow_function parameters: (formal_parameters (_) @def.pattern))
(method_definition parameters: (formal_parameters (_) @def.pattern))
(arrow_function parameter: (identifier) @def)
(variable_declarator name: (_) @def.pattern)
(for_in_statement kind: _ left: (_) @def.pattern)
(catch_clause parameter: (_) @def.pattern)
(function_declaration name: (identifier) @def.outer)
(generator_function_declaration name: (identifier) @def.outer)
(function_expression name: (identifier) @def)

(import_statement
  source: (string (string_fragment) @import.source))
(import_statement
  (import_clause (identifier) @import.alias)
  source: (string (string_fragment) @import.source))
(import_statement
  (import_clause (namespace_import (identifier) @import.alias))
  source: (string (string_fragment) @import.source))
(import_statement
  (import_clause
    (named_imports
      (import_specifier name: (identifier) @import.name !alias)))
  source: (string (string_fragment) @import.source))
(import_statement
  (import_clause
    (named_imports
      (import_specifier name: (_) @import.name alias: (identifier) @import.alias)))
  source: (string (string_fragment) @import.source))

; const { a } = require('./x') は importとして扱う
(variable_declarator
  name: (_) @import.pattern
  value: (call_expression
    function: (identifier) @_require
    arguments: (arguments . (string (string_fragment) @import.source)))
  (#eq? @_require "require"))
