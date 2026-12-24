; Scopes       @local.scope
; -------------------------

[
  (asm_function)
  (global_function)
  (init_function)
  (bounced_function)
  (receive_function)
  (external_function)
  (storage_function)
  (block_statement)
] @local.scope

; Definitions  @local.definition
; ------------------------------

(parameter
  name: (identifier) @local.definition.variable.parameter)

(global_constant
  name: (identifier) @local.definition.constant)

(storage_constant
  name: (identifier) @local.definition.constant)

; References   @local.reference
; -----------------------------

(self) @local.reference

(value_expression (identifier) @local.reference)
