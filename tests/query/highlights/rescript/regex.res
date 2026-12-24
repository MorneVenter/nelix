let re = /ab+c/gi
//^ @keyword
//       ^ @string.regexp
let d = dict{"a": 1}
//      ^ @type
//           ^ @string
//                ^ @constant.numeric
let x = 1 /* note */
//  ^ @variable
//      ^ @constant.numeric
//        ^ @comment.block
