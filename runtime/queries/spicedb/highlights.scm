; highlights.scm

[
  "definition"
  "caveat"
  "permission"
  "relation"
  "nil"
  "partial"
  "use"
  "import"
] @keyword

[
  ","
  ":"
  "."
  ";"
  "/"
] @punctuation.delimiter

[
  "("
  ")"
  "{"
  "}"
] @punctuation.bracket

[
  "|"
  "+"
  "-"
  "&"
  "#"
  "->"
  "..."
  "="
] @operator
["with" "and"] @keyword.operator
(self_expression) @variable.builtin

[
  "nil"
  "*"
] @constant.builtin

(comment) @comment
(type_identifier) @type
(cel_type_identifier) @type
(cel_variable_identifier) @variable.parameter
(field_identifier) @variable.other.member
[
  (func_identifier)
  (method_identifier)
] @function.method

(string_literal) @string
(expiration_trait) @attribute
(caveat_comment) @comment
(caveat_string) @string

(use_flag name: (identifier) @attribute)
(partial_reference name: (identifier) @type)
(permission_type_annotation (identifier) @type)
["any" "all"] @function.builtin
