; Starts at the name, because the type can be on a line of its own.
(function_definition
  declarator: (_) @fold.start
  body: (_) @fold)

[
  (struct_specifier)
  (union_specifier)
  (enum_specifier)
  (compound_statement)
  (switch_statement)
  (case_statement)
  (declaration_list)
  (initializer_list)
  (argument_list)
  (parameter_list)
  (preproc_if)
  (preproc_ifdef)
  (preproc_elif)
  (preproc_else)
  (preproc_function_def)
] @fold

(comment) @fold.group

(preproc_include) @fold.group
