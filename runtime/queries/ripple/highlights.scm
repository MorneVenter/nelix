; Variables and properties
(identifier) @variable

(member_expression
  property: (identifier) @variable.other.member)

; Keywords
(component_declaration "component" @keyword)
(fragment_declaration "fragment" @keyword)

; Modules and namespaces
(module_declaration
  "module" @keyword
  name: [
    (identifier) @namespace
    (nested_identifier (identifier) @namespace)
  ]?)

(internal_module
  "namespace" @keyword
  name: [
    (identifier) @namespace
    (nested_identifier (identifier) @namespace)
  ])

; What comes before a dot is a namespace: `A` and `B` in `A.B.C`. In
; `import x = A.B.C`, `C` can be anything.
(nested_identifier
  object: [
    (identifier) @namespace
    (nested_identifier (identifier) @namespace)
  ])

(ambient_declaration "global" @namespace)

; Reserved identifiers
[
  "track"
  "untrack"
] @function.builtin

; Functions
(component_declaration
  name: (identifier) @function)

(fragment_declaration
  name: (identifier) @function)

(function_declaration
  name: (identifier) @function)

(function_signature
  name: (identifier) @function)

(class_declaration
  name: (identifier) @type)

(enum_declaration
  name: (identifier) @type)

(enum_body
  name: (property_name (identifier) @constant))

(enum_assignment
  name: (property_name (identifier) @constant))

(method_definition
  name: (property_name (identifier) @function.method))

(abstract_method_signature
  name: (property_name (identifier) @function.method))

(field_definition
  property: (property_name (identifier) @variable.other.member))

(call_expression
  function: (identifier) @function)

(call_expression
  function: (member_expression
    property: (identifier) @function.method))

; Parameters
(required_parameter
  pattern: (identifier) @variable.parameter)

(rest_parameter
  (identifier) @variable.parameter)

; The prop in a component's `class as cls: string`
(required_parameter
  name: (identifier) @variable.other.member)

; A tuple member's label: `[first: string, rest?: number]`
(tuple_type
  (_
    name: (identifier) @variable.parameter))

; JSX/Components
(jsx_opening_element
  "<" @punctuation.bracket
  name: (jsx_element_name) @tag
  ">" @punctuation.bracket)

(jsx_opening_fragment
  "<" @punctuation.bracket
  ">" @punctuation.bracket)

(jsx_closing_element
  "</" @punctuation.bracket
  name: (jsx_element_name) @tag
  ">" @punctuation.bracket)

(jsx_closing_fragment
  "</" @punctuation.bracket
  ">" @punctuation.bracket)

(jsx_self_closing_element
  "<" @punctuation.bracket
  name: (jsx_non_namespaced_element_name) @tag
  "/>" @punctuation.bracket)

; Override identifier coloring for JSX element names

; Regular element names (plain identifiers)
(jsx_opening_element
  name: (jsx_element_name (identifier) @tag))

(jsx_closing_element
  name: (jsx_element_name (identifier) @tag))

(jsx_self_closing_element
  name: (jsx_non_namespaced_element_name (identifier) @tag))

; Names in parts (`<my-element>`, `<Menu.Item>`)
(jsx_element_name
  [
    (jsx_hyphenated_name (identifier) @tag)
    (jsx_member_name (identifier) @tag)
  ])

(jsx_non_namespaced_element_name
  [
    (jsx_hyphenated_name (identifier) @tag)
    (jsx_member_name (identifier) @tag)
  ])

(jsx_attribute
  name: [(identifier) (jsx_namespace_name) (jsx_hyphenated_name)] @attribute)

(jsx_attribute
  name: (jsx_hyphenated_name (identifier) @attribute))

(jsx_expression
  "{" @punctuation.bracket
  "}" @punctuation.bracket)

; Dynamic tags (`<{expr}>`): braces take the tag delimiter color while the
; expression inside keeps regular expression highlighting.
(jsx_opening_element
  name: (jsx_element_name
    (jsx_expression
      "{" @punctuation.bracket
      "}" @punctuation.bracket)))

(jsx_closing_element
  name: (jsx_element_name
    (jsx_expression
      "{" @punctuation.bracket
      "}" @punctuation.bracket)))

(jsx_self_closing_element
  name: (jsx_non_namespaced_element_name
    (jsx_expression
      "{" @punctuation.bracket
      "}" @punctuation.bracket)))

; Capitalized dynamic tag names read as components.
(jsx_opening_element
  name: (jsx_element_name
    (jsx_expression
      (identifier) @tag
      (#match? @tag "^[A-Z]"))))

(jsx_closing_element
  name: (jsx_element_name
    (jsx_expression
      (identifier) @tag
      (#match? @tag "^[A-Z]"))))

(jsx_self_closing_element
  name: (jsx_non_namespaced_element_name
    (jsx_expression
      (identifier) @tag
      (#match? @tag "^[A-Z]"))))

; Leave jsx_text uncaptured so text children use the editor's regular text color.

; Style elements. `<style` and `</style>` are single tokens; the self-closing
; form (`<style apply={theme} />`) has no body. The raw CSS body is left
; uncaptured so the CSS injection colors it.
(style_element
  [
    "<style"
    "</style>"
  ] @tag)

(style_element
  [
    ">"
    "/>"
  ] @punctuation.bracket)

; Script elements. The `script` tag name and the surrounding punctuation are
; separate tokens (unlike style's single `<style` token); the raw JS/TS body is
; left uncaptured so the TypeScript injection colors it.
(script_element
  "script" @tag)

(script_element
  [
    "<"
    "</"
    ">"
    "/>"
  ] @punctuation.bracket)

(jsx_if_expression
  "@" @keyword.control
  "if" @keyword.control)

(jsx_else_if_clause
  "if" @keyword.control)

(jsx_else_clause
  "@else" @keyword.control)

(jsx_for_expression
  "@" @keyword.control
  "for" @keyword.control)

(jsx_empty_clause
  "@empty" @keyword.control)

(jsx_switch_expression
  "@" @keyword.control
  "switch" @keyword.control)

(jsx_switch_case
  "@case" @keyword.control)

(jsx_switch_default
  "@default" @keyword.control)

(jsx_try_expression
  "@" @keyword.control
  "try" @keyword.control)

(jsx_pending_clause
  "@pending" @keyword.control)

(jsx_catch_clause
  "@catch" @keyword.control)

; Types
(type_identifier) @type
(predefined_type) @type.builtin
(type_parameter (identifier) @type.parameter)

; Literals
(string) @string
(template_string) @string
(template_literal_type) @string

(number) @constant.numeric
(true) @constant.builtin.boolean
(false) @constant.builtin.boolean
(null) @constant.builtin
(undefined) @constant.builtin

; Regex
(regex) @string.regexp
(regex_pattern) @string.regexp
(regex_flags) @string.regexp

; Comments
(comment) @comment

; Operators
(unary_expression operator: _ @operator)
(binary_expression operator: _ @operator)
(augmented_assignment_expression operator: _ @operator)
(update_expression operator: _ @operator)
(union_type "|" @operator)
(intersection_type "&" @operator)
(literal_type "-" @operator)

; Control flow keywords
[
  "if"
  "else"
  "switch"
  "case"
  "default"
  "for"
  "while"
  "do"
  "break"
  "continue"
  "return"
  "throw"
  "try"
  "pending"
  "catch"
  "finally"
] @keyword.control

[
  "await"
  "async"
] @keyword.control

[
  "import"
  "export"
  "from"
  "as"
] @keyword.control.import

; Type assertions (`value as const`) and renamed props are not import syntax;
; re-scope their `as` after the group above so this more specific pattern takes
; precedence.
(as_expression "as" @keyword)
(satisfies_expression "satisfies" @keyword)
(required_parameter "as" @keyword)
(renders_type operator: _ @keyword)
(mapped_type_clause "as" @keyword)
(non_null_expression "!" @operator)

; Words that are keywords only here
(enum_declaration "enum" @keyword)
(infer_type "infer" @keyword)
(type_predicate "is" @keyword)
(asserts "asserts" @keyword)
(type_parameter "out" @keyword)
(import_attribute ["with" "assert"] @keyword.control.import)
(import_statement "defer" @keyword.control.import)
(import_require_clause "require" @function.builtin)

; Other keywords
[
  "function"
  "class"
  "interface"
  "type"
  "extends"
  "implements"
  "new"
  "typeof"
  "keyof"
  "instanceof"
  "in"
  "of"
  "void"
  "delete"
  "yield"
  "static"
  "get"
  "set"
  "abstract"
  "readonly"
  "declare"
  "override"
  "public"
  "private"
  "protected"
] @keyword

[
  "let"
  "const"
  "var"
  "using"
] @keyword.storage

; Special identifiers
[
  (this)
  (super)
] @variable.builtin

; Properties
(property_signature
  name: (property_name (identifier) @variable.other.member))

(method_signature
  name: (property_name (identifier) @function.method))

(pair
  key: (property_name (identifier) @variable.other.member))

(shorthand_property_identifier) @variable.other.member
(shorthand_property_identifier_pattern) @variable.other.member

; Private properties
(private_property_identifier) @variable.other.member.private

; Punctuation
["(" ")" "[" "]" "{" "}"] @punctuation.bracket
["." "," ";" ":" "..."] @punctuation.delimiter

; JSX statement container fences should keep directive coloring over generic brackets.
(jsx_statement_container
  "@{" @keyword.control
  "}" @keyword.control)

(template_substitution
  "${" @punctuation.special
  "}" @punctuation.special)

(template_type
  "${" @punctuation.special
  "}" @punctuation.special)

; Special: Arrow function
"=>" @operator

; Hash bang
(hash_bang_line) @comment
