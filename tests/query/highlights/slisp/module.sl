(use  std (net sock))
;^ @keyword
;     ^ @namespace
;          ^ @namespace
(ext  sin 'libm ((x . f64)) f64)
;^ @keyword
;     ^ @function
;          ^ @namespace
;                 ^ @variable.parameter
;                     ^ @type.builtin
(def  half (x) (* x 0.5))
;     ^ @function
;           ^ @variable.parameter
;                   ^ @constant.numeric.float
