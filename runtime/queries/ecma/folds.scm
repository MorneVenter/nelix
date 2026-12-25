; Declarations start at the name, because decorators can be on lines above it.
[
  (class name: (_) @fold.start body: (_) @fold)
  (class_declaration name: (_) @fold.start body: (_) @fold)
  (function_declaration name: (_) @fold.start body: (_) @fold)
  (function_expression name: (_) @fold.start body: (_) @fold)
  (generator_function name: (_) @fold.start body: (_) @fold)
  (generator_function_declaration name: (_) @fold.start body: (_) @fold)
  (method_definition name: (_) @fold.start body: (_) @fold)
]

[
  (function_expression)
  (generator_function)
  (arrow_function)
  (class_body)
  (statement_block)
  (switch_statement)
  (switch_case)
  (switch_default)
  (object)
  (object_pattern)
  (array)
  (array_pattern)
  (arguments)
  (formal_parameters)
  (parenthesized_expression)
  (template_string)
  (import_statement)
  (export_clause)
] @fold

(comment) @fold.group

(import_statement) @fold.group
