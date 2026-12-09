; 定義ジャンプ用のスコープ・ローカル定義・importのクエリ（Ruby）

[
  (method)
  (singleton_method)
  (class)
  (module)
  (singleton_class)
  (lambda)
  (block)
  (do_block)
] @scope

(method_parameters (_) @def.pattern)
(block_parameters (_) @def.pattern)
(lambda_parameters (_) @def.pattern)
(assignment left: (_) @def.pattern)
(for pattern: (_) @def.pattern)
(exception_variable (identifier) @def)

(call
  method: (identifier) @_method
  arguments: (argument_list . (string (string_content) @import.source))
  (#eq? @_method "require"))
(call
  method: (identifier) @_method
  arguments: (argument_list . (string (string_content) @import.relsource))
  (#eq? @_method "require_relative"))
