; Declarations start at the name, because attributes can be on lines above it.
[
  (accessor_declaration name: (_) @fold.start body: (_) @fold)
  (class_declaration name: (_) @fold.start body: (_) @fold)
  (constructor_declaration name: (_) @fold.start body: (_) @fold)
  (destructor_declaration name: (_) @fold.start body: (_) @fold)
  (enum_declaration name: (_) @fold.start body: (_) @fold)
  (interface_declaration name: (_) @fold.start body: (_) @fold)
  (local_function_statement name: (_) @fold.start body: (_) @fold)
  (method_declaration name: (_) @fold.start body: (_) @fold)
  (namespace_declaration name: (_) @fold.start body: (_) @fold)
  (record_declaration name: (_) @fold.start body: (_) @fold)
  (struct_declaration name: (_) @fold.start body: (_) @fold)
  (union_declaration name: (_) @fold.start body: (_) @fold)
]

(property_declaration
  name: (_) @fold.start
  accessors: (_) @fold)

[
  (block)
  (declaration_list)
  (accessor_list)
  (switch_statement)
  (switch_section)
  (switch_expression)
  (initializer_expression)
  (anonymous_object_creation_expression)
  (lambda_expression)
  (argument_list)
  (parameter_list)
  (raw_string_literal)
  (verbatim_string_literal)
] @fold

(comment) @fold.group

(using_directive) @fold.group
