macro square {
//^ @keyword.storage.type
    ($x:expr) => { $x * $x };
}
  fn f(ref a: u32) { g(ref a); }
//^ @keyword.function
//   ^ @function
//     ^ @keyword.storage.modifier.ref
//         ^ @variable.parameter
//            ^ @type.builtin
