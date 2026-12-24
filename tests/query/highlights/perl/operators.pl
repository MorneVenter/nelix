print "a" if not $x and $y;
# ^ @function
#     ^ @string
#         ^ @keyword.control.conditional
#            ^ @keyword.operator
#                ^ @variable
#                   ^ @keyword.operator
my @files = <*.c>;
#  ^ @variable
#            ^ @string.special
my $n = $r->$#*;
#       ^ @variable
#           ^ @variable
