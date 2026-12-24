val context = view.context
//  ^ @variable
class A(val context: Context) { fun f() = g(context) }
//          ^ @variable
