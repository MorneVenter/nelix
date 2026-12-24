import "@stdlib/deploy";
//^ @keyword.control.import
//     ^ @string.special.path
const LIMIT: Int = 1;
//^ @keyword.storage.type
//    ^ @constant
//           ^ @type.builtin
fun total(a: Int): Int {
//^ @keyword.function
//  ^ @function
//        ^ @variable.parameter
    foreach (k, v in m) { x ^= k; }
//  ^ @keyword.control.repeat
//                ^ @keyword.control.repeat
//                          ^ @operator
    try { a.b.c = 1; } catch (e) { return a; }
//  ^ @keyword.control.exception
//          ^ @variable.other.member
//                     ^ @keyword.control.exception
//                                 ^ @keyword.control.return
}
asm fun drop2(x: Int) { DROP }
//^ @keyword.function
//      ^ @function
//                      ^ @function.builtin
contract A {
//^ @keyword.storage.type
//       ^ @variable
    value: Int = 0;
//  ^ @variable.other.member
    get fun value(): Int { return self.value; }
//  ^ @keyword.storage.modifier
//          ^ @function.method
//                                ^ @variable.builtin
//                                     ^ @variable.other.member
}
