#!/usr/bin/env fish
# Fish completion script for Nelix editor

complete -c nlx -s h -l help -d "Prints help information"
complete -c nlx -l strict -d "Bail on error for commands that can fail"
complete -c nlx -l tutor -d "Loads the tutorial"
complete -c nlx -l health -xa "(__nlx_langs_ops)" -d "Checks for errors"
complete -c nlx -l health -xka all -d "Prints all diagnostic informations"
complete -c nlx -l health -xka all-languages -d "Lists all languages"
complete -c nlx -l health -xka languages -d "Lists user configured languages"
complete -c nlx -l health -xka clipboard -d "Prints system clipboard provider"
complete -c nlx -s g -l grammar -x -a "fetch build" -d "Fetch or build tree-sitter grammars"
complete -c nlx -s v -o vv -o vvv -d "Increases logging verbosity"
complete -c nlx -s V -l version -d "Prints version information"
complete -c nlx -l vsplit -d "Splits all given files vertically"
complete -c nlx -l hsplit -d "Splits all given files horizontally"
complete -c nlx -s c -l config -r -d "Specifies a file to use for config"
complete -c nlx -l log -r -d "Specifies a file to use for logging"
complete -c nlx -s w -l working-dir -d "Specify initial working directory" -xa "(__fish_complete_directories)"

function __nlx_langs_ops
    nlx --health all-languages | tail -n '+2' | string replace -fr '^(\S+) .*' '$1'
end
