    public union Pet(Cat, Dog);
//         ^ @keyword
//               ^ @type
//                   ^ @type
//                        ^ @type
    static class E
    {
        extension<T>(List<T> source)
//      ^ @keyword
//                           ^ @variable.parameter
        {
            bool Empty() => source?.Any() ?? false;
//               ^ @function
//                                  ^ @function
        }
        void M()
        {
            int union = 1, extension = 2;
//              ^ @variable
//                         ^ @variable
            obj?.field = @"a ""b""";
//               ^ @variable.other.member
//                       ^ @string
//                           ^ @constant.character.escape
        }
    }
