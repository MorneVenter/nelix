object A:
  def f(x: Int): Int =
    if x > 0 then
      1
    else
      2
  end f
//^ @keyword
  val end = 1
//^ @keyword.storage.type
//    ^ @variable
