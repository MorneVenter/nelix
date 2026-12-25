[
  (function_definition)
  (class_definition)
  (with_statement)
  (match_statement)
  (case_clause)
  (elif_clause)
  (else_clause)
  (except_clause)
  (finally_clause)
  (list)
  (list_comprehension)
  (dictionary)
  (dictionary_comprehension)
  (set)
  (set_comprehension)
  (tuple)
  (generator_expression)
  (parenthesized_expression)
  (argument_list)
  (parameters)
  (string)
] @fold

; These also contain their `else`, which folds by itself.
(if_statement
  "if" @fold.start
  consequence: (block) @fold)

(for_statement
  "for" @fold.start
  body: (block) @fold)

(while_statement
  "while" @fold.start
  body: (block) @fold)

(try_statement
  "try" @fold.start
  body: (block) @fold)

(comment) @fold.group

[
  (import_statement)
  (import_from_statement)
  (future_import_statement)
] @fold.group
