((comment) @injection.content
  (#set! injection.language "comment"))

; Scriptlets are shell scripts, unless `-p` names another interpreter. Only their lines count, so
; that conditions such as `%if` between them keep their own colors.

(prep_scriptlet (script_block (script_line) @injection.content)
  (#set! injection.language "bash")
  (#set! injection.include-children)
  (#set! injection.combined))
(generate_buildrequires (script_block (script_line) @injection.content)
  (#set! injection.language "bash")
  (#set! injection.include-children)
  (#set! injection.combined))
(conf_scriptlet (script_block (script_line) @injection.content)
  (#set! injection.language "bash")
  (#set! injection.include-children)
  (#set! injection.combined))
(build_scriptlet (script_block (script_line) @injection.content)
  (#set! injection.language "bash")
  (#set! injection.include-children)
  (#set! injection.combined))
(install_scriptlet (script_block (script_line) @injection.content)
  (#set! injection.language "bash")
  (#set! injection.include-children)
  (#set! injection.combined))
(check_scriptlet (script_block (script_line) @injection.content)
  (#set! injection.language "bash")
  (#set! injection.include-children)
  (#set! injection.combined))
(clean_scriptlet (script_block (script_line) @injection.content)
  (#set! injection.language "bash")
  (#set! injection.include-children)
  (#set! injection.combined))
(runtime_scriptlet (script_block (script_line) @injection.content)
  (#set! injection.language "bash")
  (#set! injection.include-children)
  (#set! injection.combined))

(runtime_scriptlet_interpreter
  interpreter: (script_interpreter
    program: (interpreter_program) @_program)
  (script_block (script_line) @injection.content)
  (#eq? @_program "<lua>")
  (#set! injection.language "lua")
  (#set! injection.include-children)
  (#set! injection.combined))

(runtime_scriptlet_interpreter
  interpreter: (script_interpreter
    program: (interpreter_program) @_program)
  (script_block (script_line) @injection.content)
  (#match? @_program "sh$")
  (#set! injection.language "bash")
  (#set! injection.include-children)
  (#set! injection.combined))

(runtime_scriptlet_interpreter
  interpreter: (script_interpreter
    program: (interpreter_program) @_program)
  (script_block (script_line) @injection.content)
  (#match? @_program "python")
  (#set! injection.language "python")
  (#set! injection.include-children)
  (#set! injection.combined))

(runtime_scriptlet_interpreter
  interpreter: (script_interpreter
    program: (interpreter_program) @_program)
  (script_block (script_line) @injection.content)
  (#match? @_program "perl")
  (#set! injection.language "perl")
  (#set! injection.include-children)
  (#set! injection.combined))

(macro_expansion
  (builtin) @_builtin
  (script_code) @injection.content
  (#eq? @_builtin "lua:")
  (#set! injection.language "lua"))
