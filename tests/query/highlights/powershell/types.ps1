enum Color {
# ^ @keyword.storage.type
#    ^ @type
    Red
#   ^ @type.enum.variant
}

class Square : Shape {
# ^ @keyword.storage.type
#     ^ @type
#            ^ @punctuation.delimiter
#              ^ @type
    [int] $Side = 2
#     ^ @type
#         ^ @variable
#                 ^ @constant.numeric
    [int] Area() {
#         ^ @function.method
        return $this.Side
#       ^ @keyword.control.return
#              ^ @variable
#                    ^ @variable.other.member
    }
}
