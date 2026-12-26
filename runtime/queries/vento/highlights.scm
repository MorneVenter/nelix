; Tags

[
  "if"
  "/if"
  "else"
] @keyword.control.conditional

[
  "for"
  "/for"
  "of"
] @keyword.control.repeat

[
  "import"
  "from"
  "export"
  "/export"
  "include"
  "layout"
  "/layout"
] @keyword.control.import

[
  "function"
  "/function"
] @keyword.function

[
  "async"
  "await"
  "default"
  "/default"
  "echo"
  "fragment"
  "/fragment"
  "set"
  "/set"
  "slot"
  "/slot"
] @keyword

(identifier) @variable

[
  "{{"
  "{{-"
  "{{>"
  "{{->"
  "}}"
  "-}}"
] @punctuation.bracket

"," @punctuation.delimiter

[
  "|>"
  "="
] @operator

(front_matter_delimiter) @punctuation.delimiter

(comment_tag) @comment
