 let g:name = "text" .. s:other
"^ @keyword
"    ^ @namespace
"      ^ @variable
"             ^ @string
"                    ^ @operator
"                       ^ @namespace
 set number tabstop=4
"^ @keyword
"    ^ @variable.builtin
"           ^ @variable.builtin
"                   ^ @constant.numeric
 nnoremap <silent> <C-n> :call Foo()<CR>
"^ @keyword
"         ^ @constant.builtin
"                  ^ @constant.character.escape
"                                   ^ @constant.character.escape
 autocmd BufRead *.txt setlocal spell
"^ @keyword
"        ^ @constant
"                ^ @string.special
"                      ^ @keyword
 colorscheme default
"^ @keyword
"            ^ @string
function! s:Run(arg) abort
" ^ @keyword.function
"       ^ @punctuation.special
"           ^ @function
"               ^ @variable.parameter
"                    ^ @keyword
  return a:arg
" ^ @keyword.control.return
"        ^ @namespace
endfunction
