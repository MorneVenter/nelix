    #define FOO
//  ^ @keyword.directive
//   ^ @keyword.directive
    #pragma warning disable CS0168
//   ^ @keyword.directive
    #nullable enable
//   ^ @keyword.directive
    /// A documentation comment
    class C
    {
    #region R
//   ^ @keyword.directive
        #if FOO
//       ^ @keyword.directive
        int F() { return Call(1); }
//      ^ @type.builtin
//          ^ @function
//                ^ @keyword
//                       ^ @function
        #elif BAR
//       ^ @keyword.directive
        int F() { return Call(2); }
//      ^ @type.builtin
//          ^ @function
//                ^ @keyword
//                       ^ @function
        #else
//       ^ @keyword.directive
        int F() { return Call(3); }
//      ^ @type.builtin
//          ^ @function
//                ^ @keyword
//                       ^ @function
        #endif
//       ^ @keyword.directive
    #endregion
//   ^ @keyword.directive
    }
