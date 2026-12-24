; Concerto Language - Indent Queries (Nelix)
; ============================================
; Nelix-specific indentation rules. For use in MorneVenter/nelix at
; runtime/queries/concerto/indents.scm
;
; Nelix uses @indent and @outdent captures, same as tree-sitter convention.
; See: https://github.com/MorneVenter/nelix/blob/master/book/src/guides/indent.md

; Indent inside declaration bodies and decorator argument lists
[
  (class_body)
  (enum_body)
  (map_body)
  (decorator_arguments)
] @indent

; Outdent at closing braces and parentheses
[
  "}"
  ")"
] @outdent
