;; Maps AST nodes (left) to highlighting classes (right)
;; See https://github.com/MorneVenter/nelix/blob/master/book/src/themes.md#scopes
;; for the supported scopes.
;; Don't forget to run the command `nlx --grammar fetch` to fetch the grammars,
;; and `nlx --grammar build` to build any out-of-date grammars.

"fn" @keyword.function
"return" @keyword.control.return
[
 "import"
 "from"
] @keyword.control.import
"export" @keyword.control.import
[
 "sketch"
 "var"
] @keyword

[
 "if"
 "else"
 ] @keyword.control.conditional
(identifier) @variable

;; highlight type names
(type_name
  (identifier) @type
) @type

(member_expr
  property: (identifier) @variable.other.member)

(fn_call
  callee: (identifier) @function
  (labeledArg
    label: (identifier) @variable.parameter
  )
)


;; operators
(binary_operator) @operator
(prefix_operator) @operator

;; punctuation

; ".." @punctuation.special

"(" @punctuation.bracket
")" @punctuation.bracket
"[" @punctuation.bracket
"]" @punctuation.bracket
"{" @punctuation.bracket
"}" @punctuation.bracket

; "." @punctuation.delimiter
"." @punctuation.delimiter
";" @punctuation.delimiter
"," @punctuation.delimiter
; ":" @punctuation.delimiter
; ";" @punctuation.delimiter

;; literals
(boolean) @constant.builtin.boolean
(string) @string
(number) @constant.numeric

;; comments
(shebang) @keyword.directive
(comment) @comment
