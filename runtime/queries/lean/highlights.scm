; Variables

(identifier) @variable

((identifier) @type
  (#match? @type "^[A-Z]"))

[
  (hole)
  (synth_hole)
  (named_hole)
] @variable.builtin

(explicit_binder name: (identifier) @variable.parameter)
(implicit_binder name: (identifier) @variable.parameter)
(strict_implicit_binder name: (identifier) @variable.parameter)
(instance_binder name: (identifier) @variable.parameter)

(field
  name: (identifier) @variable.other.member)

(proj
  field: (identifier) @variable.other.member)

(paren
  arg_name: (identifier) @variable.parameter)

; Namespaces

(import
  name: (identifier) @namespace)
(open
  namespace: (identifier) @namespace)
(export
  namespace: (identifier) @namespace)
(namespace
  name: (identifier) @namespace)
(section
  name: (identifier) @namespace)
(end
  name: (identifier) @namespace)

; Declarations

(def name: (identifier) @function)
(theorem name: (identifier) @function)
(abbrev name: (identifier) @function)
(opaque name: (identifier) @function)
(constant name: (identifier) @function)
(axiom name: (identifier) @function)
(instance name: (identifier) @function)
(where_aux_def name: (identifier) @function)

(structure name: (identifier) @type)
(inductive name: (identifier) @type)

(ctor name: (identifier) @type.enum.variant)
(ctor_alt name: (identifier) @type.enum.variant)

(attributes
  name: (identifier) @attribute)

(app
  fn: (identifier) @function)

; Types

[
  (type_const)
  (sort_const)
  (prop_const)
] @type.builtin

; Keywords

[
  "abbrev"
  "alias"
  "attribute"
  "axiom"
  "by"
  "constant"
  "def"
  "deriving"
  "end"
  "example"
  "extends"
  "from"
  "generalizing"
  "have"
  "haveI"
  "initialize"
  "instance"
  "let"
  "letI"
  "namespace"
  "obtain"
  "opaque"
  "section"
  "set"
  "set_option"
  "show"
  "suffices"
  "theorem"
  "lemma"
  "universe"
  "universes"
  "using"
  "variable"
  "where"
  "elab_rules"
  "infix"
  "infixl"
  "infixr"
  "macro"
  "macro_rules"
  "notation"
  "postfix"
  "prefix"
  "syntax"
  (mutual)
] @keyword

[
  "class"
  "inductive"
  "structure"
] @keyword.storage.type

[
  "local"
  "mut"
  "noncomputable"
  "nonrec"
  "partial"
  "private"
  "protected"
  "scoped"
  "unsafe"
  (public)
] @keyword.storage.modifier

[
  "fun"
  "λ"
] @keyword.function

[
  "by_cases"
  "case"
  "cases"
  "else"
  "if"
  "induction"
  "match"
  "then"
  "with"
] @keyword.control.conditional

[
  "do"
  "for"
  "in"
] @keyword.control.repeat

[
  "export"
  "import"
  "open"
  (all)
  (meta)
  (moduleTk)
  (prelude)
] @keyword.control.import

[
  "#check"
  "#check_failure"
  "#eval"
  "#exit"
  "#print"
  "#print_axioms"
  "#reduce"
  "#synth"
  "#version"
] @keyword.directive

[
  "forall"
  "∀"
  "exists"
  "∃"
] @keyword.operator

(sorry) @error

; Literals

[
  (true_const)
  (false_const)
] @constant.builtin.boolean

(num_lit) @constant.numeric.integer
(scientific_lit) @constant.numeric.float
(char_lit) @constant.character
(name_lit) @string.special.symbol

[
  (str_lit)
  (raw_string)
  (interpolated_str)
] @string

(escape_sequence) @constant.character.escape

(interpolation) @none
(interpolation
  "{" @punctuation.special
  "}" @punctuation.special)

; Comments

(line_comment) @comment.line
(block_comment) @comment.block
[
  (doc_comment)
  (module_doc_comment)
] @comment.block.documentation

; Operators

[
  ":="
  "->"
  "→"
  "<->"
  "↔"
  "=>"
  "↦"
  "<-"
  "←"
  "="
  "≠"
  "!="
  "=="
  "≡"
  "<"
  "≤"
  "<="
  ">"
  "≥"
  ">="
  "∈"
  "∉"
  "⊆"
  "⊂"
  "∪"
  "∩"
  "¬"
  "!"
  "∧"
  "&&"
  "∨"
  "||"
  "+"
  "-"
  "*"
  "/"
  "%"
  "^"
  "∣"
  "×"
  "::"
  "++"
  "∘"
  "•"
  "|>"
  "<|"
  ">>"
  ">>="
  "=<<"
  "<$>"
  "<*>"
  "<|>"
  "&&&"
  "|||"
  "^^^"
  "<<<"
  ">>>"
  "$"
  "@"
  "@&"
  "⁻¹"
  "▸"
] @operator

; Punctuation

[
  ","
  "."
  ":"
  ";"
  "|"
] @punctuation.delimiter

[
  "("
  ")"
  "["
  "]"
  "{"
  "}"
  "⟨"
  "⟩"
  "⦃"
  "⦄"
  "#["
  "@["
] @punctuation.bracket
