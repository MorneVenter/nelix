module a::m {
    public(package) fun f(s: &mut S, r: &S): u64 { g(&r.x) }
//  ^ @keyword
//                  ^ @keyword
//                      ^ @function
//                           ^ @keyword.storage.modifier.mut
//                                ^ @type
//                                      ^ @keyword.storage.modifier.ref
//                                                 ^ @function
//                                                   ^ @keyword.storage.modifier.ref
    fun new(): S { S { x: 1 } }
//      ^ @function
//             ^ @type
//                 ^ @type
//                     ^ @variable.other.member
}
