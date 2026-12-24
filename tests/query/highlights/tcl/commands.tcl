 regexp {a+} $text match
#^ @function.builtin
#             ^ @variable
if {$a > 10} {
#  ^ @punctuation.delimiter
#      ^ @operator
#        ^ @constant.numeric
    puts "big"
#   ^ @function.builtin
#        ^ @string
} elseif {$a} {
# ^ @keyword.control.conditional
    puts "set"
}
