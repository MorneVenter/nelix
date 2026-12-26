; Inject CSS into style elements
(style_element
  (raw_text) @injection.content
  (#set! injection.combined)
  (#set! injection.language "css"))

; Inject TypeScript into raw-text script elements. TypeScript is used for plain
; `<script>` bodies too — the TS grammar highlights JavaScript identically, and
; injection languages cannot depend on the `type` attribute's value.
(script_element
  (raw_text) @injection.content
  (#set! injection.language "typescript"))

; Template string interpolations
(template_substitution
  (expression) @injection.content
  (#set! injection.language "typescript"))
