; Syntax highlighting queries for tree-sitter-rpmspec
;
; Organized following the structure of an RPM spec file:
; 1. Preamble (tags, dependencies)
; 2. Scriptlets (%prep, %build, %install, etc.)
; 3. Files section
; 4. Macros
; 5. Conditionals
; 6. Literals and operators

; =============================================================================
; PREAMBLE
; =============================================================================

; Tags like Name:, Version:, Release:, etc.
[
  (tag)
  (dependency_tag)
] @type

; Dependency tag qualifier (e.g., post in Requires(post):)
(qualifier) @attribute

; Boolean dependency operators
[
  "if"
  "else"
  "unless"
  "with"
  "without"
] @keyword.operator

; Boolean dependency parentheses
(boolean_dependency
  "(" @punctuation.bracket
  ")" @punctuation.bracket)

; -----------------------------------------------------------------------------
; Dependency Types
; -----------------------------------------------------------------------------

; ELF dependencies: libc.so.6(GLIBC_2.2.5)(64bit)
(elf_dependency
  soname: (soname) @namespace
  symbol_version: (elf_symbol_version) @variable.other.member
  arch: (elf_arch) @attribute)

; Path dependencies: /usr/bin/pkg-config
(path_dependency) @string.special.path

; Qualified dependencies: perl(Carp), pkgconfig(glib-2.0)
(qualified_dependency
  name: (_) @function
  qualifier: (dependency_qualifier
    content: (_) @variable.parameter))

; ISA qualifiers override - known architecture patterns
((dependency_qualifier
   content: (word) @attribute)
 (#match? @attribute "^(x86-64|x86-32|aarch64|arm|ppc-64|ppc-32|s390x)$"))

; Simple dependencies: make, cmake-filesystem >= 3
; Note: qualified_dependency also has name field
(qualified_dependency
  name: (_) @namespace)
(dependency
  (word) @namespace)
(version_dependency
  (word) @namespace)

; Source tag file paths
(preamble_tag
  value: (file) @string.special.path)

; Description and package sections
(description
  "%description" @type)
(package
  "%package" @type)

; Sourcelist section
(sourcelist
  "%sourcelist" @type)
(sourcelist
  (file) @string.special.path)

; Patchlist section
(patchlist
  "%patchlist" @type)
(patchlist
  (file) @string.special.path)

; =============================================================================
; SCRIPTLETS
; =============================================================================

; Build scriptlets (%prep, %build, %install, %check, %clean)
(prep_scriptlet
  (section_prep) @function.builtin)
(generate_buildrequires
  (section_generate_buildrequires) @function.builtin)
(conf_scriptlet
  (section_conf) @function.builtin)
(build_scriptlet
  (section_build) @function.builtin)
(install_scriptlet
  (section_install) @function.builtin)
(check_scriptlet
  (section_check) @function.builtin)
(clean_scriptlet
  (section_clean) @function.builtin)

; Runtime scriptlets (%pre, %post, %preun, %postun, etc.)
[
  "%pre"
  "%post"
  "%preun"
  "%postun"
  "%pretrans"
  "%posttrans"
  "%preuntrans"
  "%postuntrans"
  "%verify"
] @function.builtin

; Scriptlet interpreter (-p <program>)
(script_interpreter
  "-p" @variable.parameter)
(interpreter_program) @string.special.path

; Scriptlet augment options (-a, -p for append/prepend)
(scriptlet_augment_option) @variable.parameter

; Trigger scriptlets
[
  "%triggerprein"
  "%triggerin"
  "%triggerun"
  "%triggerpostun"
] @function.builtin

; File trigger scriptlets
[
  "%filetriggerin"
  "%filetriggerun"
  "%filetriggerpostun"
  "%transfiletriggerin"
  "%transfiletriggerun"
  "%transfiletriggerpostun"
] @function.builtin

; -----------------------------------------------------------------------------
; Prep macros (%setup, %autosetup, %patch, %autopatch)
; -----------------------------------------------------------------------------

[
  (setup_macro "%" @punctuation.special)
  (autosetup_macro "%" @punctuation.special)
  (autopatch_macro "%" @punctuation.special)
  (patch_macro "%" @punctuation.special)
]

; All prep macros use macro_option for their options via argument: field
[
  (setup_macro argument: (macro_option) @variable.parameter)
  (autosetup_macro argument: (macro_option) @variable.parameter)
  (autopatch_macro argument: (macro_option) @variable.parameter)
  (patch_macro argument: (macro_option) @variable.parameter)
]

; Patch number arguments
[
  (autopatch_macro (macro_argument) @constant.numeric.integer)
  (patch_macro (macro_argument) @constant.numeric.integer)
]

; =============================================================================
; FILES SECTION
; =============================================================================

(files
  "%files" @type)

; File directives
[
  "%artifact"
  "%attr"
  "%caps"
  "%config"
  "%defattr"
  "%dir"
  "%doc"
  "%docdir"
  "%exclude"
  "%ghost"
  "%license"
  "%missingok"
  "%readme"
] @keyword.storage.type

; %config options: noreplace, missingok
(config_option) @variable.parameter

; =============================================================================
; CHANGELOG
; =============================================================================

(changelog
  "%changelog" @type)

(changelog_entry
  ["*" "-"] @markup.list.unnumbered)

(changelog_header
  date: (changelog_date) @constant)

(changelog_header
  author: (changelog_author) @label)

(changelog_header
  (email) @string.special.url)

(changelog_header
  version: (changelog_version) @constant.numeric.integer)

; =============================================================================
; MACROS
; =============================================================================

; -----------------------------------------------------------------------------
; Macro definitions
; -----------------------------------------------------------------------------

(macro_definition
  "%" @punctuation.special
  ["define" "global"] @constant.builtin
  name: (identifier) @function.macro)

(macro_undefinition
  "%" @punctuation.special
  (builtin) @constant.builtin
  (identifier) @function.macro)

; -----------------------------------------------------------------------------
; Simple macro expansion (%name, %!name, %*, etc.)
; -----------------------------------------------------------------------------

(macro_simple_expansion
  "%" @punctuation.special
  (simple_macro) @function.macro)

(macro_simple_expansion
  "%" @punctuation.special
  (negated_macro) @function.macro)

(macro_simple_expansion
  "%" @punctuation.special
  (special_macro) @function.macro)

; Option references in parametric macro bodies: %-f, %-f*
(macro_simple_expansion
  "%" @punctuation.special
  (macro_option))

; -----------------------------------------------------------------------------
; Parametric macro expansion (%name [options] [arguments])
; -----------------------------------------------------------------------------

; Note: parametric_macro_name includes the '%' prefix and is aliased to simple_macro
(macro_parametric_expansion
  name: (identifier) @function.macro)

(macro_parametric_expansion
  option: (macro_option) @variable.parameter)

(macro_parametric_expansion
  argument: (word) @variable.parameter)

(macro_parametric_expansion
  argument: (integer) @constant.numeric.integer)

(macro_parametric_expansion
  argument: (quoted_string) @string)

; Macro options in parametric expansions
(macro_option) @variable.parameter

; -----------------------------------------------------------------------------
; Brace macro expansion (%{name}, %{name:arg}, etc.)
; -----------------------------------------------------------------------------

(macro_expansion
  "%{" @punctuation.special
  "}" @punctuation.special) @none

(macro_expansion
  (builtin) @constant.builtin
  argument: (_) @variable.parameter)

(macro_expansion
  (identifier) @function.macro)

(macro_expansion
  (identifier)
  argument: [
    (word) @variable.parameter
    (concatenation
      (word) @variable.parameter)
  ])

; Conditional expansion (%{?name}, %{!?name})
(conditional_expansion
  condition: (identifier) @function.macro)

; -----------------------------------------------------------------------------
; General macro rules
; -----------------------------------------------------------------------------

(special_variable_name) @constant
(builtin) @constant.builtin

; =============================================================================
; CONDITIONALS
; =============================================================================

; Conditional directives
[
  "%if"
  "%ifarch"
  "%ifnarch"
  "%ifos"
  "%ifnos"
  "%elif"
  "%elifarch"
  "%elifos"
  "%else"
  "%endif"
] @keyword.control.conditional

; Macro conditional operators
[
  "defined"
  "undefined"
] @keyword.operator

; %{with foo}, %{defined foo}
[
  (with_operator
    "%{" @punctuation.special
    (identifier) @function.macro
    "}" @punctuation.special)
  (defined_operator
    "%{" @punctuation.special
    (identifier) @function.macro
    "}" @punctuation.special)
]

; =============================================================================
; LITERALS AND OPERATORS
; =============================================================================

; Numbers
(integer) @constant.numeric.integer
(float) @constant.numeric.float
(version) @constant.numeric.float

; Strings
(quoted_string) @string

; URLs
(url) @string.special.url

; Comments
(comment) @comment

; Inline %{dnl ...} comments
((builtin) @comment
  (#eq? @comment "dnl"))

((macro_expansion
  "%{" @comment
  (builtin) @_dnl)
  (#eq? @_dnl "dnl"))

((macro_expansion
  (builtin) @_dnl
  _ @comment)
  (#eq? @_dnl "dnl"))

; Comparison and logical operators
[
  "!="
  "<"
  "<="
  "="
  "=="
  ">"
  ">="
  "and"
  "&&"
  "or"
  "||"
] @operator
