([(comment) (documentation_comment)] @injection.content
 (#set! injection.language "comment"))

; The grammar reads an `#elif` or `#else` branch as one token, up to the matching
; `#endif`. Parse its text again, so that the branch is highlighted like the first one.
((preproc_else) @injection.content
 (#set! injection.language "c-sharp"))
