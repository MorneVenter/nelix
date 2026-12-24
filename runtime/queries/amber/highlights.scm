; Comments

(comment) @comment
(doc_comment) @comment.line.documentation
(shebang) @keyword.directive
(preprocessor_directive) @keyword.directive

; Literals

(string) @string
(escape_sequence) @constant.character.escape
; Only the delimiters: the content is highlighted by the bash injection.
(command ["$"] @string)
(command_option) @variable.parameter
(integer) @constant.numeric.integer
(number) @constant.numeric.float
(boolean) @constant.builtin.boolean
(null) @constant.builtin
(status) @variable.builtin

(command
  "$" @punctuation.special)

; Types

(type_name_symbol) @type.builtin

; Variables & parameters

(variable) @variable

(function_parameter_list_item
  name: (variable) @variable.parameter)

(main_block
  args: (variable) @variable.parameter)

(handler_failed
  (variable) @variable.parameter)

(handler_exited
  (variable) @variable.parameter)

(import_item
  (variable) @variable)

; Functions

(function_definition
  name: (variable) @function)

(function_call
  name: (variable) @function)

(builtin) @function.builtin

(nameof
  "nameof" @function.builtin)

; Keywords

[
  "let"
  "const"
  "pub"
] @keyword

"fun" @keyword.function

[
  "return"
] @keyword.control.return

[
  "import"
  "from"
] @keyword.control.import

(import_item
  "as" @keyword.control.import)

[
  "if"
  "else"
  "then"
] @keyword.control.conditional

[
  "for"
  "in"
  "while"
  "loop"
  "break"
  "continue"
] @keyword.control.repeat

[
  "fail"
  "failed"
  "succeeded"
  "exited"
] @keyword.control.exception

(handler_propagation) @keyword.control.exception

[
  "main"
  "test"
] @keyword

(reference) @keyword.storage.modifier

(command_modifier) @keyword.storage.modifier

[
  "and"
  "or"
  "not"
  "is"
  "len"
] @keyword.operator

(type_operation
  "as" @keyword.operator)

; Operators

[
  "="
  "+="
  "-="
  "*="
  "/="
  "%="
  "+"
  "-"
  "*"
  "/"
  "%"
  "=="
  "!="
  "<"
  "<="
  ">"
  ">="
  ".."
  "..="
  "|"
] @operator

(function_definition
  "?" @operator)

; Punctuation

[
  "("
  ")"
  "["
  "]"
  "{"
  "}"
] @punctuation.bracket

[
  ","
  ":"
  ";"
] @punctuation.delimiter

(interpolation
  "{" @punctuation.special
  "}" @punctuation.special)
