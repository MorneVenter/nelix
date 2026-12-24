const   limits = #{ max: 10, names: #["a"] };
//^ @keyword
//      ^ @constant
//               ^ @punctuation.bracket
//                  ^ @variable.other.member
//                       ^ @constant.numeric.integer
//                                  ^ @punctuation.bracket
//                                    ^ @string
model Page<T> { item: typeof limits }
//^ @keyword.storage.type
//    ^ @type
//         ^ @type.parameter
//                    ^ @keyword.operator
    #suppress "code" "reason"
//  ^ @keyword.directive
//   ^ @keyword.directive
//            ^ @string
  op read(): Page<T = string>;
//^ @keyword.function
//   ^ @function.method
