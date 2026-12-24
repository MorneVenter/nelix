let a: [3 of Int] = consume b
//^ @keyword
//      ^ @constant.numeric.integer
//        ^ @keyword
//           ^ @type
//                  ^ @keyword
let x = unsafe f()
//      ^ @keyword
//             ^ @function
nonisolated(nonsending) func g(_ v: sending C?) { v = nil }
//^ @keyword
//          ^ @keyword
//                      ^ @keyword.function
//                           ^ @function.method
//                                  ^ @keyword
//                                                    ^ @constant.builtin
