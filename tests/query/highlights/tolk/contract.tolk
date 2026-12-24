contract Counter {
//^ @keyword
//       ^ @type
    storage: Storage
//  ^ @variable.other.member
//           ^ @type
}
enum Color { Red, Green = 2 }
//^ @keyword
//   ^ @type.enum
//           ^ @constant
//                ^ @constant
//                        ^ @constant.numeric
struct Point { readonly x: int }
//^ @keyword
//     ^ @type
//             ^ @keyword
//                      ^ @variable.other.member
//                         ^ @type.builtin
fun f(a: int?) { return a ?? 1; }
//^ @keyword
//  ^ @function
//                        ^ @operator
