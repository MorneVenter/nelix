; Declarations start at the name, because annotations can be on lines above it.
[
  (annotation_type_declaration name: (_) @fold.start body: (_) @fold)
  (class_declaration name: (_) @fold.start body: (_) @fold)
  (compact_constructor_declaration name: (_) @fold.start body: (_) @fold)
  (constructor_declaration name: (_) @fold.start body: (_) @fold)
  (enum_declaration name: (_) @fold.start body: (_) @fold)
  (interface_declaration name: (_) @fold.start body: (_) @fold)
  (method_declaration name: (_) @fold.start body: (_) @fold)
  (module_declaration name: (_) @fold.start body: (_) @fold)
  (record_declaration name: (_) @fold.start body: (_) @fold)
]

[
  (block)
  (constructor_body)
  (lambda_expression)
  (class_body)
  (switch_expression)
  (switch_block_statement_group)
  (switch_rule)
  (array_initializer)
  (element_value_array_initializer)
  (argument_list)
  (formal_parameters)
  (string_literal)
  (block_comment)
] @fold

(line_comment) @fold.group

(import_declaration) @fold.group
