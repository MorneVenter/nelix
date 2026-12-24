record R(int with, int record);
//^ @keyword
//           ^ @variable.parameter
class A { int union = 1; R F(R r, int allows) { return r with { union = allows }; } }
//            ^ @variable
//                                    ^ @variable.parameter
//                                                       ^ @keyword
