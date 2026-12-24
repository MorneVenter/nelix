; Parse general comment tags. Only in descriptions: over the whole document this
; would hide the highlights of tag names and types.

((description) @injection.content
 (#set! injection.include-children)
 (#set! injection.language "comment"))

; Fenced code blocks inside doc comments (e.g. ```js in @example): highlight
; the body with the language named in the fence.
((code_block
   (code_block_language) @injection.language
   (code_block_line) @injection.content)
 (#set! injection.combined))