; Functions / components / fragments
(function_declaration) @function.around
(function_declaration body: (statement_block) @function.inside)

(component_declaration) @function.around
(component_declaration body: (_) @function.inside)

(fragment_declaration) @function.around
(fragment_declaration body: (component_body) @function.inside)

(method_definition) @function.around
(method_definition body: (statement_block) @function.inside)

; Classes / interfaces
(class_declaration) @class.around
(class_declaration body: (class_body) @class.inside)

; Parameters
(required_parameter) @parameter.around
(required_parameter pattern: (_) @parameter.inside)

(rest_parameter) @parameter.around
(rest_parameter (identifier) @parameter.inside)

; Comments
(comment) @comment.around
(comment) @comment.inside

(pair) @entry.around
(pair value: (_) @entry.inside)
