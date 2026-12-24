[(addition) (new_file)] @diff.plus
[(deletion) (old_file)] @diff.minus

(commit) @constant
(location) @attribute
(command) @markup.bold

(comment) @comment
; Percentage of `similarity index 95%` and `dissimilarity index 80%`.
(score) @constant.numeric

; Changed lines (`!`) of a context diff.
(change) @diff.delta

; `\ No newline at end of file`
(special) @comment

; Binary patches
(binary_hunk (size) @constant.numeric)
(binary_patch forward: (binary_hunk (payload) @diff.plus))
(binary_patch reverse: (binary_hunk (payload) @diff.minus))
