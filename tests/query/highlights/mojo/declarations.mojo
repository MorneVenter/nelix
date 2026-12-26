struct Point(Copyable):
# ^ @keyword
#      ^ @type
    """A point."""
#    ^ @comment.block.documentation
    var x: Int
#   ^ @keyword.storage
    def move(mut self, by: Int) raises:
#   ^ @keyword.function
#       ^ @function
#            ^ @keyword.storage.modifier
#                ^ @variable.builtin
#                      ^ @variable.parameter
#                               ^ @keyword.control.exception
        self.x += by
#            ^ @variable.other.member

trait Shape:
# ^ @keyword
#     ^ @type
    def area(self) -> Int: ...

comptime SIZE = 4
# ^ @keyword
