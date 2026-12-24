(line_comment) @comment.line
(block_comment) @comment.block

(argument name: (identifier) @variable.parameter)

(local_var name: (identifier) @variable)
(environment_var name:(identifier) @variable.builtin)
(builtin_var) @constant.builtin

(function_definition name: (variable) @function)

(named_argument name: (identifier) @variable.other.member)

(function_call name: (_) @function.method)

[
  (class_method_name)
  (instance_method_name)
] @function.method

(class) @keyword.storage.type

(number) @constant.numeric
(float) @constant.numeric.float

(string) @string
(symbol) @string.special.symbol

[
"&&"
"||"
"&"
"|"
"^"
"=="
"!="
"==="
"!=="
"<"
"<="
">"
">="
"<<"
">>"
"+"
"-"
"*"
"/"
"%"
"="
"@"
"|@|"
"@@"
"@|@"
] @operator

[
"arg"
"classvar"
"const"
"var"
] @keyword

[
  "("
  ")"
  "["
  "]"
  "{"
  "}"
  "|"
] @punctuation.bracket

[
  ";"
  "."
  ","
] @punctuation.delimiter

[
  "?"
  "!?"
  "??"
] @operator

((function_call
  name: (_) @keyword.control.conditional)
  (#any-of? @keyword.control.conditional "if" "case" "switch" "try" "protect"))

((function_call
  name: (_) @keyword.control.repeat)
  (#any-of? @keyword.control.repeat "while" "for" "forBy"))

(escape_sequence) @string.special

(duplicated_statement) @keyword.control.repeat
