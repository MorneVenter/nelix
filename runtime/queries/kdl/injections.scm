; The settings of niri. These patterns start below the nodes, because tree-sitter needs minutes to
; prepare one that has both a node and its arguments.

; match/exclude regex with regular string
((prop
  key: (identifier) @_name
  value: (value
    (string
      (string_fragment) @injection.content)))
  (#any-of? @_name "app-id" "title" "namespace")
  (#set! injection.language "regex"))

; spawn "fish" "-c" "..."
((identifier) @_action
  .
  (node_field
    (value
      (string
        (string_fragment) @_executable)))
  .
  (node_field
    (value
      (string
        (string_fragment) @_flag)))
  .
  (node_field
    (value
      (string
        (string_fragment) @injection.content)))
  (#eq? @_action "spawn")
  (#eq? @_executable "fish")
  (#eq? @_flag "-c")
  (#set! injection.language "fish"))

([
  (single_line_comment)
  (multi_line_comment)
] @injection.content
  (#set! injection.language "comment"))
