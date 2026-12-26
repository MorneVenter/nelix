import Init.Data
-- ^ @keyword.control.import
--     ^ @namespace

/-- Adds one -/
def increment (n : Nat) : Nat := n + 1
--  ^ @function
--             ^ @variable.parameter
--                 ^ @type
--                                 ^ @operator
--                                   ^ @constant.numeric.integer

structure Point where
-- ^ @keyword.storage.type
--        ^ @type
  x : Nat
--^ @variable.other.member

theorem same (a : Nat) : a = a := by
-- ^ @keyword
--      ^ @function
  sorry
-- ^ @error

#eval increment 2
-- ^ @keyword.directive
--    ^ @function

def greet (name : String) : IO Unit := do
  let text := "hi\n"
--^ @keyword
--             ^ @string
--               ^ @constant.character.escape
  if true then
--^ @keyword.control.conditional
--   ^ @constant.builtin.boolean
    pure ()
