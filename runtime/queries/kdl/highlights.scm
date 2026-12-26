[
    (single_line_comment)
    (multi_line_comment)

    (node_comment)
    (node_field_comment)
    (node_children_comment)
    (version)

    ; these do not show up as comments in Nelix as they are also highlighted as
    ; normal nodes
    (node . (node_comment))
    (node_field . (node_field_comment))
] @comment

(node
    (identifier) @variable)

(prop (identifier) @attribute)

(type (_) @type) @punctuation.bracket

(keyword) @constant.builtin

[
  (string)
  (multi_line_string)
] @string
(escape) @constant.character.escape
(number) @constant.numeric
(boolean) @constant.builtin.boolean

"." @punctuation.delimiter

"=" @operator

";" @punctuation.delimiter

"{" @punctuation.bracket
"}" @punctuation.bracket
