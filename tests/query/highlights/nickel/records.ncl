let base = import "base.ncl" in
#^ @keyword
#          ^ @keyword.control.import
#                 ^ @string
#                            ^ @keyword
{
  include base,
# ^ @keyword.control.import
#         ^ @variable.other.member
  port | Number = 8080,
# ^ @variable.other.member
#        ^ @type.builtin
#                 ^ @constant.numeric
}
