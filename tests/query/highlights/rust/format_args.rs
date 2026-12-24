fn show(name: &str, width: usize) {
    println!("{0} {name:>10.2} {{x}}\n", 1);
//            ^ @punctuation.special
//             ^ @constant.numeric
//                 ^ @variable
//                     ^ @punctuation
//                      ^ @operator
//                       ^ @constant.numeric
//                         ^ @operator
//                             ^ @constant.character.escape
//                               ^ @string
//                                  ^ @constant.character.escape
    println!("{:#x?} {:+.*} {:*^width$} {:<MAX$}", 1);
//              ^ @special
//                     ^ @operator
//                      ^ @operator
//                              ^ @variable
//                                   ^ @operator
//                                         ^ @constant
}
