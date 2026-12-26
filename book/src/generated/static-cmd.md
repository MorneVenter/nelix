| Name | Description | Default keys |
| --- | --- | --- |
| `no_op` | Do nothing |  |
| `move_char_left` | Move left | normal: `h`, `Left`<br>insert: `Left` |
| `move_char_right` | Move right | normal: `l`, `Right`<br>insert: `Right` |
| `move_line_up` | Move up | normal: `gk` |
| `move_line_down` | Move down | normal: `gj` |
| `move_visual_line_up` | Move up | normal: `k`, `Up`<br>insert: `Up` |
| `move_visual_line_down` | Move down | normal: `j`, `Down`<br>insert: `Down` |
| `extend_char_left` | Extend left | select: `h`, `Left` |
| `extend_char_right` | Extend right | select: `l`, `Right` |
| `extend_line_up` | Extend up | select: `gk` |
| `extend_line_down` | Extend down | select: `gj` |
| `extend_visual_line_up` | Extend up | select: `k`, `Up` |
| `extend_visual_line_down` | Extend down | select: `j`, `Down` |
| `copy_selection_on_next_line` | Add a cursor on the next line | normal: `C`<br>select: `C` |
| `copy_selection_on_prev_line` | Add a cursor on the previous line | normal: `Alt-C`<br>select: `Alt-C` |
| `move_next_word_start` | Move to start of next word | normal: `w` |
| `move_prev_word_start` | Move to start of previous word | normal: `b` |
| `move_next_word_end` | Move to end of next word | normal: `e` |
| `move_prev_word_end` | Move to end of previous word |  |
| `move_next_long_word_start` | Move to start of next long word | normal: `W` |
| `move_prev_long_word_start` | Move to start of previous long word | normal: `B` |
| `move_next_long_word_end` | Move to end of next long word | normal: `E` |
| `move_prev_long_word_end` | Move to end of previous long word |  |
| `move_next_sub_word_start` | Move to start of next sub word |  |
| `move_prev_sub_word_start` | Move to start of previous sub word |  |
| `move_next_sub_word_end` | Move to end of next sub word |  |
| `move_prev_sub_word_end` | Move to end of previous sub word |  |
| `move_parent_node_end` | Move to end of the parent node | normal: `Alt-e` |
| `move_parent_node_start` | Move to beginning of the parent node | normal: `Alt-b` |
| `extend_next_word_start` | Extend to start of next word | select: `w` |
| `extend_prev_word_start` | Extend to start of previous word | select: `b` |
| `extend_next_word_end` | Extend to end of next word | select: `e` |
| `extend_prev_word_end` | Extend to end of previous word |  |
| `extend_next_long_word_start` | Extend to start of next long word | select: `W` |
| `extend_prev_long_word_start` | Extend to start of previous long word | select: `B` |
| `extend_next_long_word_end` | Extend to end of next long word | select: `E` |
| `extend_prev_long_word_end` | Extend to end of prev long word |  |
| `extend_next_sub_word_start` | Extend to start of next sub word |  |
| `extend_prev_sub_word_start` | Extend to start of previous sub word |  |
| `extend_next_sub_word_end` | Extend to end of next sub word |  |
| `extend_prev_sub_word_end` | Extend to end of prev sub word |  |
| `extend_parent_node_end` | Extend to end of the parent node | select: `Alt-e` |
| `extend_parent_node_start` | Extend to beginning of the parent node | select: `Alt-b` |
| `find_till_char` | Select to just before the next given character | normal: `t` |
| `find_next_char` | Select to the next given character | normal: `f` |
| `extend_till_char` | Extend to just before the next given character | select: `t` |
| `extend_next_char` | Extend to the next given character | select: `f` |
| `till_prev_char` | Select back to just after the previous given character | normal: `T` |
| `find_prev_char` | Select back to the previous given character | normal: `F` |
| `extend_till_prev_char` | Extend back to just after the previous given character | select: `T` |
| `extend_prev_char` | Extend back to the previous given character | select: `F` |
| `repeat_last_motion` | Repeat the last `f`, `t`, `m`, `[` or `]` motion | normal: `Alt-.`<br>select: `Alt-.` |
| `replace` | Replace each selected character with a given one | normal: `r`<br>select: `r` |
| `switch_case` | Switch between uppercase and lowercase | normal: `~`<br>select: `~` |
| `switch_to_uppercase` | Switch to uppercase | normal: `` Alt-` ``<br>select: `` Alt-` `` |
| `switch_to_lowercase` | Switch to lowercase | normal: `` ` ``<br>select: `` ` `` |
| `page_up` | Move page up | normal: `Ctrl-b`, `PageUp`, `Z Ctrl-b`, `Z PageUp`, `z Ctrl-b`, `z PageUp`<br>select: `Ctrl-b`, `PageUp`, `Z Ctrl-b`, `Z PageUp`, `z Ctrl-b`, `z PageUp`<br>insert: `PageUp` |
| `page_down` | Move page down | normal: `Ctrl-f`, `PageDown`, `Z Ctrl-f`, `z Ctrl-f`, `Z PageDown`, `z PageDown`<br>select: `Ctrl-f`, `PageDown`, `Z Ctrl-f`, `z Ctrl-f`, `Z PageDown`, `z PageDown`<br>insert: `PageDown` |
| `half_page_up` | Move half page up |  |
| `half_page_down` | Move half page down |  |
| `page_cursor_up` | Move page and cursor up |  |
| `page_cursor_down` | Move page and cursor down |  |
| `page_cursor_half_up` | Move the cursor and page half a page up | normal: `Ctrl-u`, `Z Ctrl-u`, `z Ctrl-u`, `Z Backspace`, `z Backspace`<br>select: `Ctrl-u`, `Z Ctrl-u`, `z Ctrl-u`, `Z Backspace`, `z Backspace` |
| `page_cursor_half_down` | Move the cursor and page half a page down | normal: `Ctrl-d`, `Z Space`, `z Space`, `Z Ctrl-d`, `z Ctrl-d`<br>select: `Ctrl-d`, `Z Space`, `z Space`, `Z Ctrl-d`, `z Ctrl-d` |
| `select_all` | Select whole document | normal: `%`<br>select: `%` |
| `select_regex` | Select all regex matches inside selections | normal: `s`<br>select: `s` |
| `split_selection` | Split selections on regex matches | normal: `S`<br>select: `S` |
| `split_selection_on_newline` | Split selection on newlines | normal: `Alt-s`<br>select: `Alt-s` |
| `merge_selections` | Merge selections | normal: `Alt--`<br>select: `Alt--` |
| `merge_consecutive_selections` | Merge consecutive selections | normal: `Alt-_`<br>select: `Alt-_` |
| `search` | Search for regex pattern | normal: `/`, `Z/`, `z/`<br>select: `/`, `Z/`, `z/` |
| `rsearch` | Search backward for regex pattern | normal: `?`, `Z?`, `z?`<br>select: `?`, `Z?`, `z?` |
| `search_next` | Select next search match | normal: `n`, `Zn`, `zn`<br>select: `Zn`, `zn` |
| `search_prev` | Select previous search match | normal: `N`, `ZN`, `zN`<br>select: `ZN`, `zN` |
| `extend_search_next` | Add next search match to selection | select: `n` |
| `extend_search_prev` | Add previous search match to selection | select: `N` |
| `search_selection` | Search for the selection | normal: `Alt-*`<br>select: `Alt-*` |
| `search_selection_detect_word_boundaries` | Search for the selection, as a whole word if it is one | normal: `*`<br>select: `*` |
| `make_search_word_bounded` | Modify current search to make it word bounded |  |
| `global_search` | Global search in workspace folder | normal: `Space /`<br>select: `Space /` |
| `extend_line` | Select current line, if already selected, extend to another line based on the anchor |  |
| `move_lines_down` | Move the selected lines down | normal: `Alt-j`<br>select: `Alt-j` |
| `move_lines_up` | Move the selected lines up | normal: `Alt-k`<br>select: `Alt-k` |
| `extend_line_below` | Select the line, or extend to the next one | normal: `x`<br>select: `x` |
| `extend_line_above` | Select current line, if already selected, extend to previous line |  |
| `select_line_above` | Select current line, if already selected, extend or shrink line above based on the anchor |  |
| `select_line_below` | Select current line, if already selected, extend or shrink line below based on the anchor |  |
| `extend_to_line_bounds` | Extend selection to whole lines | normal: `X`<br>select: `X` |
| `shrink_to_line_bounds` | Shrink selection to whole lines | normal: `Alt-x`<br>select: `Alt-x` |
| `delete_selection` | Delete selection | normal: `d`<br>select: `d` |
| `delete_selection_noyank` | Delete selection without yanking | normal: `Alt-d`<br>select: `Alt-d` |
| `change_selection` | Delete selection and enter insert mode | normal: `c`<br>select: `c` |
| `change_selection_noyank` | Delete selection and enter insert mode, without yanking | normal: `Alt-c`<br>select: `Alt-c` |
| `collapse_selection` | Reduce each selection to its cursor | normal: `;`<br>select: `;` |
| `flip_selections` | Swap the two ends of each selection | normal: `Alt-;`<br>select: `Alt-;` |
| `ensure_selections_forward` | Ensure all selections face forward | normal: `Alt-:`<br>select: `Alt-:` |
| `insert_mode` | Insert before selection | normal: `i`<br>select: `i` |
| `append_mode` | Append after selection | normal: `a`<br>select: `a` |
| `command_mode` | Type a `:` command | normal: `:`<br>select: `:` |
| `file_picker` | Open file picker | normal: `Space f`<br>select: `Space f` |
| `file_picker_in_current_buffer_directory` | Open file picker at current buffer's directory |  |
| `file_picker_in_current_directory` | Open file picker at current working directory | normal: `Space F`<br>select: `Space F` |
| `file_tree` | Open, focus or close the file tree | normal: `Space e`<br>select: `Space e` |
| `file_explorer` | Open file explorer in workspace root |  |
| `file_explorer_in_current_buffer_directory` | Open file explorer at current buffer's directory | normal: `Space .`<br>select: `Space .` |
| `file_explorer_in_current_directory` | Open file explorer at current working directory |  |
| `code_action` | Show code actions | normal: `Space a`<br>select: `Space a` |
| `buffer_picker` | Open buffer picker | normal: `Space b`<br>select: `Space b` |
| `recent_file_picker` | Open recent file picker | normal: `Space o`<br>select: `Space o` |
| `jumplist_picker` | Open jumplist picker | normal: `Space j`<br>select: `Space j` |
| `symbol_picker` | Open symbol picker |  |
| `syntax_symbol_picker` | Open symbol picker from syntax information |  |
| `lsp_or_syntax_symbol_picker` | Open symbol picker from LSP or syntax information | normal: `Space s`<br>select: `Space s` |
| `changed_file_picker` | Open changed file picker | normal: `Space g g`<br>select: `Space g g` |
| `stage_changes` | Stage the changes on the selected lines | normal: `Space g s`<br>select: `Space g s` |
| `stage_file` | Stage the file | normal: `Space g S`<br>select: `Space g S` |
| `unstage_changes` | Unstage the changes on the selected lines | normal: `Space g r`<br>select: `Space g r` |
| `unstage_file` | Unstage the file | normal: `Space g R`<br>select: `Space g R` |
| `blame_line` | Show the commit of the line | normal: `Space g b`<br>select: `Space g b` |
| `compare_with_last_commit` | Compare with the last commit | normal: `Space g d`<br>select: `Space g d` |
| `file_history` | Compare with a commit from the history of the file | normal: `Space g h`<br>select: `Space g h` |
| `undo_change` | Undo the changes on the selected lines | normal: `Space g u`<br>select: `Space g u` |
| `keep_ours` | Keep our side of the conflict | normal: `Space g o`<br>select: `Space g o` |
| `keep_theirs` | Keep their side of the conflict | normal: `Space g t`<br>select: `Space g t` |
| `keep_both` | Keep both sides of the conflict | normal: `Space g a`<br>select: `Space g a` |
| `goto_next_conflict` | Goto next conflict | normal: `]n`<br>select: `]n` |
| `goto_prev_conflict` | Goto previous conflict | normal: `[n`<br>select: `[n` |
| `select_references_to_symbol_under_cursor` | Select all references to the symbol in this file | normal: `Space h`<br>select: `Space h` |
| `workspace_symbol_picker` | Open workspace symbol picker |  |
| `syntax_workspace_symbol_picker` | Open workspace symbol picker from syntax information |  |
| `lsp_or_syntax_workspace_symbol_picker` | Open workspace symbol picker from LSP or syntax information | normal: `Space S`<br>select: `Space S` |
| `diagnostics_picker` | Open diagnostic picker | normal: `Space d`<br>select: `Space d` |
| `workspace_diagnostics_picker` | Open workspace diagnostic picker | normal: `Space D`<br>select: `Space D` |
| `last_picker` | Open last picker | normal: `Space '`<br>select: `Space '` |
| `insert_at_line_start` | Insert at start of line | normal: `I`<br>select: `I` |
| `insert_at_line_end` | Insert at end of line | normal: `A`<br>select: `A` |
| `open_below` | Open new line below selection | normal: `o`<br>select: `o` |
| `open_above` | Open new line above selection | normal: `O`<br>select: `O` |
| `normal_mode` | Return to normal mode | normal: `Esc`<br>select: `v`<br>insert: `Esc` |
| `select_mode` | Enter select mode | normal: `v` |
| `exit_select_mode` | Return to normal mode | select: `Esc` |
| `goto_definition` | Go to definition | normal: `gd`<br>select: `gd` |
| `goto_declaration` | Go to declaration | normal: `gD`<br>select: `gD` |
| `add_newline_above` | Add newline above | normal: `[ Space`<br>select: `[ Space` |
| `add_newline_below` | Add newline below | normal: `] Space`<br>select: `] Space` |
| `goto_type_definition` | Go to type definition | normal: `gy`<br>select: `gy` |
| `goto_implementation` | Go to implementation | normal: `gi`<br>select: `gi` |
| `goto_file_start` | Go to line number N, or the start of the file | normal: `gg` |
| `goto_file_end` | Go to file end |  |
| `extend_to_file_start` | Extend to line number N, or the start of the file | select: `gg` |
| `extend_to_file_end` | Extend to file end |  |
| `goto_file` | Go to files/URLs in selections | normal: `gf`<br>select: `gf` |
| `goto_file_hsplit` | Go to files in selections (hsplit) | normal: `Ctrl-w f`, `Space w f`<br>select: `Ctrl-w f`, `Space w f` |
| `goto_file_vsplit` | Go to files in selections (vsplit) | normal: `Ctrl-w F`, `Space w F`<br>select: `Ctrl-w F`, `Space w F` |
| `goto_reference` | Go to references | normal: `gr`<br>select: `gr` |
| `goto_window_top` | Go to the top of the screen | normal: `gt`<br>select: `gt` |
| `goto_window_center` | Go to the middle of the screen | normal: `gc`<br>select: `gc` |
| `goto_window_bottom` | Go to the bottom of the screen | normal: `gb`<br>select: `gb` |
| `goto_last_accessed_file` | Go to last accessed file | normal: `ga`<br>select: `ga` |
| `goto_last_modified_file` | Go to last modified file | normal: `gm`<br>select: `gm` |
| `goto_last_modification` | Go to the last change in this file | normal: `g.`<br>select: `g.` |
| `goto_line` | Go to line number N | normal: `G`<br>select: `G` |
| `goto_last_line` | Go to the last line | normal: `ge` |
| `extend_to_last_line` | Extend to last line | select: `ge` |
| `goto_first_diag` | Go to first diagnostic | normal: `[D`<br>select: `[D` |
| `goto_last_diag` | Go to last diagnostic | normal: `]D`<br>select: `]D` |
| `goto_next_diag` | Go to next diagnostic | normal: `]d`<br>select: `]d` |
| `goto_prev_diag` | Go to previous diagnostic | normal: `[d`<br>select: `[d` |
| `goto_next_change` | Go to next change | normal: `]g`<br>select: `]g` |
| `goto_prev_change` | Go to previous change | normal: `[g`<br>select: `[g` |
| `goto_first_change` | Go to first change | normal: `[G`<br>select: `[G` |
| `goto_last_change` | Go to last change | normal: `]G`<br>select: `]G` |
| `goto_line_start` | Go to line start | normal: `gh`, `Home`<br>select: `gh`<br>insert: `Home` |
| `goto_line_end` | Go to line end | normal: `gl`, `End`<br>select: `gl` |
| `goto_column` | Go to column number N, or the start of the line | normal: `g\|` |
| `extend_to_column` | Extend to column | select: `g\|` |
| `goto_next_buffer` | Go to next buffer | normal: `gn`<br>select: `gn` |
| `goto_previous_buffer` | Go to previous buffer | normal: `gp`<br>select: `gp` |
| `goto_line_end_newline` | Go to newline at line end | insert: `End` |
| `goto_first_nonwhitespace` | Go to first non-blank in line | normal: `gs`<br>select: `gs` |
| `trim_selections` | Leave whitespace at the ends out of the selections | normal: `_`<br>select: `_` |
| `extend_to_line_start` | Extend to line start | select: `Home` |
| `extend_to_first_nonwhitespace` | Extend to first non-blank in line |  |
| `extend_to_line_end` | Extend to line end | select: `End` |
| `extend_to_line_end_newline` | Extend to line end |  |
| `signature_help` | Show signature help |  |
| `smart_tab` | Insert a tab in the indentation, or else go to the end of the syntax node | insert: `Tab` |
| `insert_tab` | Insert a tab or spaces | insert: `Shift-Tab` |
| `insert_newline` | Insert a line break | insert: `Enter`, `Ctrl-j` |
| `insert_char_interactive` | Insert an interactively-chosen char |  |
| `append_char_interactive` | Append an interactively-chosen char |  |
| `delete_char_backward` | Delete previous char | insert: `Ctrl-h`, `Backspace`, `Shift-Backspace` |
| `delete_char_forward` | Delete next char | insert: `Ctrl-d`, `Delete` |
| `delete_word_backward` | Delete previous word | insert: `Ctrl-w`, `Alt-Backspace` |
| `delete_word_forward` | Delete next word | insert: `Alt-d`, `Alt-Delete` |
| `kill_to_line_start` | Delete till start of line | insert: `Ctrl-u` |
| `kill_to_line_end` | Delete till end of line | insert: `Ctrl-k` |
| `undo` | Undo change | normal: `u`<br>select: `u` |
| `redo` | Redo change | normal: `U`<br>select: `U` |
| `earlier` | Go back to an earlier state of the text | normal: `Alt-u`<br>select: `Alt-u` |
| `later` | Go forward to a later state of the text | normal: `Alt-U`<br>select: `Alt-U` |
| `commit_undo_checkpoint` | Start a new undo step | insert: `Ctrl-s` |
| `yank` | Yank selection | normal: `y`<br>select: `y` |
| `yank_to_clipboard` | Yank selections to clipboard | normal: `Space y`<br>select: `Space y` |
| `yank_to_primary_clipboard` | Yank selections to primary clipboard |  |
| `yank_joined` | Join and yank selections |  |
| `yank_joined_to_clipboard` | Join and yank selections to clipboard |  |
| `yank_main_selection_to_clipboard` | Yank main selection to clipboard | normal: `Space Y`<br>select: `Space Y` |
| `yank_joined_to_primary_clipboard` | Join and yank selections to primary clipboard |  |
| `yank_main_selection_to_primary_clipboard` | Yank main selection to primary clipboard |  |
| `replace_with_yanked` | Replace selection with yanked text | normal: `R`<br>select: `R` |
| `replace_selections_with_clipboard` | Replace selections by clipboard content | normal: `Space R`<br>select: `Space R` |
| `replace_selections_with_primary_clipboard` | Replace selections by primary clipboard |  |
| `paste_after` | Paste after selection | normal: `p`<br>select: `p` |
| `paste_before` | Paste before selection | normal: `P`<br>select: `P` |
| `paste_clipboard_after` | Paste clipboard after selections | normal: `Space p`<br>select: `Space p` |
| `paste_clipboard_before` | Paste clipboard before selections | normal: `Space P`<br>select: `Space P` |
| `paste_primary_clipboard_after` | Paste primary clipboard after selections |  |
| `paste_primary_clipboard_before` | Paste primary clipboard before selections |  |
| `indent` | Indent selection | normal: `>`<br>select: `>` |
| `unindent` | Unindent selection | normal: `<`<br>select: `<` |
| `format_selections` | Format selection | normal: `=`<br>select: `=` |
| `join_selections` | Join lines inside selection | normal: `J`<br>select: `J` |
| `join_selections_space` | Join lines inside selection and select spaces | normal: `Alt-J`<br>select: `Alt-J` |
| `keep_selections` | Keep selections matching regex | normal: `K`<br>select: `K` |
| `remove_selections` | Remove selections matching regex | normal: `Alt-K`<br>select: `Alt-K` |
| `align_selections` | Align the selections in a column | normal: `&`<br>select: `&` |
| `keep_primary_selection` | Keep only the primary selection | normal: `,`<br>select: `,` |
| `remove_primary_selection` | Remove primary selection | normal: `Alt-,`<br>select: `Alt-,` |
| `completion` | Invoke completion popup | insert: `Ctrl-x` |
| `hover` | Show documentation for the symbol under the cursor | normal: `Space k`<br>select: `Space k` |
| `toggle_comments` | Comment/uncomment selections | normal: `Ctrl-c`, `Space c`<br>select: `Ctrl-c`, `Space c` |
| `toggle_line_comments` | Line comment/uncomment selections | normal: `Space Alt-c`<br>select: `Space Alt-c` |
| `toggle_block_comments` | Block comment/uncomment selections | normal: `Space C`<br>select: `Space C` |
| `rotate_selections_forward` | Make the next selection the primary one | normal: `)`<br>select: `)` |
| `rotate_selections_backward` | Make the previous selection the primary one | normal: `(`<br>select: `(` |
| `rotate_selection_contents_forward` | Move the text of each selection to the next one | normal: `Alt-)`<br>select: `Alt-)` |
| `rotate_selection_contents_backward` | Move the text of each selection to the previous one | normal: `Alt-(`<br>select: `Alt-(` |
| `reverse_selection_contents` | Reverse selections contents |  |
| `expand_selection` | Expand selection to parent syntax node | normal: `Alt-o`, `Alt-Up`<br>select: `Alt-o`, `Alt-Up` |
| `shrink_selection` | Shrink selection to previously expanded syntax node | normal: `Alt-i`, `Alt-Down`<br>select: `Alt-i`, `Alt-Down` |
| `select_next_sibling` | Select next sibling in the syntax tree | normal: `Alt-n`, `Alt-Right`<br>select: `Alt-n`, `Alt-Right` |
| `select_prev_sibling` | Select previous sibling in the syntax tree | normal: `Alt-p`, `Alt-Left`<br>select: `Alt-p`, `Alt-Left` |
| `select_all_siblings` | Select all siblings of the current node | normal: `Alt-a`<br>select: `Alt-a` |
| `select_all_children` | Select all children of the current node | normal: `Alt-I`, `Alt-Shift-Down`<br>select: `Alt-I`, `Alt-Shift-Down` |
| `jump_forward` | Go forward in the jumplist | normal: `Tab`, `Ctrl-i`<br>select: `Tab`, `Ctrl-i` |
| `jump_backward` | Go back in the jumplist | normal: `Ctrl-o`<br>select: `Ctrl-o` |
| `save_selection` | Save the position to the jumplist | normal: `Ctrl-s`<br>select: `Ctrl-s` |
| `jump_view_right` | Jump to right split | normal: `Ctrl-w l`, `Space w l`, `Ctrl-w Right`, `Ctrl-w Ctrl-l`, `Space w Right`, `Space w Ctrl-l`<br>select: `Ctrl-w l`, `Space w l`, `Ctrl-w Right`, `Ctrl-w Ctrl-l`, `Space w Right`, `Space w Ctrl-l` |
| `jump_view_left` | Jump to left split | normal: `Ctrl-w h`, `Space w h`, `Ctrl-w Left`, `Space w Left`, `Ctrl-w Ctrl-h`, `Space w Ctrl-h`<br>select: `Ctrl-w h`, `Space w h`, `Ctrl-w Left`, `Space w Left`, `Ctrl-w Ctrl-h`, `Space w Ctrl-h` |
| `jump_view_up` | Jump to split above | normal: `Ctrl-w k`, `Ctrl-w Up`, `Space w k`, `Space w Up`, `Ctrl-w Ctrl-k`, `Space w Ctrl-k`<br>select: `Ctrl-w k`, `Ctrl-w Up`, `Space w k`, `Space w Up`, `Ctrl-w Ctrl-k`, `Space w Ctrl-k` |
| `jump_view_down` | Jump to split below | normal: `Ctrl-w j`, `Space w j`, `Ctrl-w Down`, `Space w Down`, `Ctrl-w Ctrl-j`, `Space w Ctrl-j`<br>select: `Ctrl-w j`, `Space w j`, `Ctrl-w Down`, `Space w Down`, `Ctrl-w Ctrl-j`, `Space w Ctrl-j` |
| `swap_view_right` | Swap with right split | normal: `Ctrl-w L`, `Space w L`<br>select: `Ctrl-w L`, `Space w L` |
| `swap_view_left` | Swap with left split | normal: `Ctrl-w H`, `Space w H`<br>select: `Ctrl-w H`, `Space w H` |
| `swap_view_up` | Swap with split above | normal: `Ctrl-w K`, `Space w K`<br>select: `Ctrl-w K`, `Space w K` |
| `swap_view_down` | Swap with split below | normal: `Ctrl-w J`, `Space w J`<br>select: `Ctrl-w J`, `Space w J` |
| `transpose_view` | Switch between side by side and stacked | normal: `Ctrl-w t`, `Space w t`, `Ctrl-w Ctrl-t`, `Space w Ctrl-t`<br>select: `Ctrl-w t`, `Space w t`, `Ctrl-w Ctrl-t`, `Space w Ctrl-t` |
| `widen_view` | Make the split wider | normal: `Ctrl-w >`, `Space w >`<br>select: `Ctrl-w >`, `Space w >` |
| `narrow_view` | Make the split narrower | normal: `Ctrl-w <`, `Space w <`<br>select: `Ctrl-w <`, `Space w <` |
| `heighten_view` | Make the split higher | normal: `Ctrl-w +`, `Space w +`<br>select: `Ctrl-w +`, `Space w +` |
| `lower_view` | Make the split lower | normal: `Ctrl-w -`, `Space w -`<br>select: `Ctrl-w -`, `Space w -` |
| `equalize_views` | Make all splits the same size | normal: `Ctrl-w =`, `Space w =`<br>select: `Ctrl-w =`, `Space w =` |
| `rotate_view` | Go to next split | normal: `Ctrl-w w`, `Space w w`, `Ctrl-w Ctrl-w`, `Space w Ctrl-w`<br>select: `Ctrl-w w`, `Space w w`, `Ctrl-w Ctrl-w`, `Space w Ctrl-w` |
| `rotate_view_reverse` | Go to previous split |  |
| `hsplit` | Split, with the new one below | normal: `Ctrl-w s`, `Space w s`, `Ctrl-w Ctrl-s`, `Space w Ctrl-s`<br>select: `Ctrl-w s`, `Space w s`, `Ctrl-w Ctrl-s`, `Space w Ctrl-s` |
| `hsplit_new` | New buffer in a split below | normal: `Ctrl-w n s`, `Space w n s`, `Ctrl-w n Ctrl-s`, `Space w n Ctrl-s`<br>select: `Ctrl-w n s`, `Space w n s`, `Ctrl-w n Ctrl-s`, `Space w n Ctrl-s` |
| `vsplit` | Split, with the new one on the right | normal: `Ctrl-w v`, `Space w v`, `Ctrl-w Ctrl-v`, `Space w Ctrl-v`<br>select: `Ctrl-w v`, `Space w v`, `Ctrl-w Ctrl-v`, `Space w Ctrl-v` |
| `vsplit_new` | New buffer in a split on the right | normal: `Ctrl-w n v`, `Space w n v`, `Ctrl-w n Ctrl-v`, `Space w n Ctrl-v`<br>select: `Ctrl-w n v`, `Space w n v`, `Ctrl-w n Ctrl-v`, `Space w n Ctrl-v` |
| `wclose` | Close split | normal: `Ctrl-w q`, `Space w q`, `Ctrl-w Ctrl-q`, `Space w Ctrl-q`<br>select: `Ctrl-w q`, `Space w q`, `Ctrl-w Ctrl-q`, `Space w Ctrl-q` |
| `wonly` | Close all other splits | normal: `Ctrl-w o`, `Space w o`, `Ctrl-w Ctrl-o`, `Space w Ctrl-o`<br>select: `Ctrl-w o`, `Space w o`, `Ctrl-w Ctrl-o`, `Space w Ctrl-o` |
| `select_register` | Choose a register for the next command | normal: `"`<br>select: `"` |
| `insert_register` | Insert the contents of a register | insert: `Ctrl-r` |
| `copy_between_registers` | Copy between two registers |  |
| `align_view_middle` | Scroll sideways to center the cursor | normal: `Zm`, `zm`<br>select: `Zm`, `zm` |
| `align_view_top` | Scroll the line to the top | normal: `Zt`, `zt`<br>select: `Zt`, `zt` |
| `align_view_center` | Scroll the line to the middle | normal: `Zc`, `Zz`, `zc`, `zz`<br>select: `Zc`, `Zz`, `zc`, `zz` |
| `align_view_bottom` | Scroll the line to the bottom | normal: `Zb`, `zb`<br>select: `Zb`, `zb` |
| `scroll_up` | Scroll view up | normal: `Zk`, `zk`, `Z Up`, `z Up`<br>select: `Zk`, `zk`, `Z Up`, `z Up` |
| `scroll_down` | Scroll view down | normal: `Zj`, `zj`, `Z Down`, `z Down`<br>select: `Zj`, `zj`, `Z Down`, `z Down` |
| `toggle_fold` | Open the fold at the cursor or close the innermost one around it | normal: `Zf`, `zf`<br>select: `Zf`, `zf` |
| `fold_all` | Close all folds | normal: `ZF`, `zF`<br>select: `ZF`, `zF` |
| `open_all_folds` | Open all folds | normal: `ZO`, `zO`<br>select: `ZO`, `zO` |
| `match_brackets` | Go to matching bracket | normal: `mm`<br>select: `mm` |
| `surround_add` | Add a pair around the selection | normal: `ms`<br>select: `ms` |
| `surround_replace` | Replace the pair around the cursor | normal: `mr`<br>select: `mr` |
| `surround_delete` | Delete the pair around the cursor | normal: `md`<br>select: `md` |
| `select_textobject_around` | Select around a text object | normal: `ma`<br>select: `ma` |
| `select_textobject_inner` | Select inside a text object | normal: `mi`<br>select: `mi` |
| `goto_next_function` | Go to next function | normal: `]f`<br>select: `]f` |
| `goto_prev_function` | Go to previous function | normal: `[f`<br>select: `[f` |
| `goto_next_class` | Go to next type definition | normal: `]t`<br>select: `]t` |
| `goto_prev_class` | Go to previous type definition | normal: `[t`<br>select: `[t` |
| `goto_next_parameter` | Go to next parameter | normal: `]a`<br>select: `]a` |
| `goto_prev_parameter` | Go to previous parameter | normal: `[a`<br>select: `[a` |
| `goto_next_comment` | Go to next comment | normal: `]c`<br>select: `]c` |
| `goto_prev_comment` | Go to previous comment | normal: `[c`<br>select: `[c` |
| `goto_next_test` | Go to next test | normal: `]T`<br>select: `]T` |
| `goto_prev_test` | Go to previous test | normal: `[T`<br>select: `[T` |
| `goto_next_xml_element` | Go to next (X)HTML element | normal: `]x`<br>select: `]x` |
| `goto_prev_xml_element` | Go to previous (X)HTML element | normal: `[x`<br>select: `[x` |
| `goto_next_entry` | Go to next entry, such as an item of a list | normal: `]e`<br>select: `]e` |
| `goto_prev_entry` | Go to previous entry, such as an item of a list | normal: `[e`<br>select: `[e` |
| `goto_next_paragraph` | Go to next paragraph | normal: `]p`<br>select: `]p` |
| `goto_prev_paragraph` | Go to previous paragraph | normal: `[p`<br>select: `[p` |
| `dap_launch` | Launch debug target | normal: `Space G l`<br>select: `Space G l` |
| `dap_restart` | Restart debugging session | normal: `Space G r`<br>select: `Space G r` |
| `dap_toggle_breakpoint` | Toggle breakpoint | normal: `Space G b`<br>select: `Space G b` |
| `dap_continue` | Continue program execution | normal: `Space G c`<br>select: `Space G c` |
| `dap_pause` | Pause program execution | normal: `Space G h`<br>select: `Space G h` |
| `dap_step_in` | Step in | normal: `Space G i`<br>select: `Space G i` |
| `dap_step_out` | Step out | normal: `Space G o`<br>select: `Space G o` |
| `dap_next` | Step to next | normal: `Space G n`<br>select: `Space G n` |
| `dap_variables` | List variables | normal: `Space G v`<br>select: `Space G v` |
| `dap_terminate` | End debug session | normal: `Space G t`<br>select: `Space G t` |
| `dap_edit_condition` | Edit breakpoint condition on current line | normal: `Space G Ctrl-c`<br>select: `Space G Ctrl-c` |
| `dap_edit_log` | Edit breakpoint log message on current line | normal: `Space G Ctrl-l`<br>select: `Space G Ctrl-l` |
| `dap_switch_thread` | Switch current thread | normal: `Space G s t`<br>select: `Space G s t` |
| `dap_switch_stack_frame` | Switch stack frame | normal: `Space G s f`<br>select: `Space G s f` |
| `dap_enable_exceptions` | Enable exception breakpoints | normal: `Space G e`<br>select: `Space G e` |
| `dap_disable_exceptions` | Disable exception breakpoints | normal: `Space G E`<br>select: `Space G E` |
| `shell_pipe` | Replace each selection with the output of a shell command it is piped to | normal: `\|`<br>select: `\|` |
| `shell_pipe_to` | Pipe each selection to a shell command, ignoring the output | normal: `Alt-\|`<br>select: `Alt-\|` |
| `shell_insert_output` | Insert the output of a shell command before each selection | normal: `!`<br>select: `!` |
| `shell_append_output` | Append the output of a shell command after each selection | normal: `Alt-!`<br>select: `Alt-!` |
| `shell_keep_pipe` | Keep the selections for which a shell command succeeds | normal: `$`<br>select: `$` |
| `suspend` | Suspend Nelix and return to the shell | normal: `Ctrl-z`<br>select: `Ctrl-z` |
| `rename_symbol` | Rename symbol | normal: `Space r`<br>select: `Space r` |
| `increment` | Increase the number or date under the cursor | normal: `Ctrl-a`<br>select: `Ctrl-a` |
| `decrement` | Decrease the number or date under the cursor | normal: `Ctrl-x`<br>select: `Ctrl-x` |
| `record_macro` | Start or stop recording a macro | normal: `Q`<br>select: `Q` |
| `replay_macro` | Play a macro | normal: `q`<br>select: `q` |
| `command_palette` | Open command palette | normal: `Space ?`<br>select: `Space ?` |
| `settings_menu` | Open settings | normal: `Space ,`<br>select: `Space ,` |
| `goto_word` | Go to a word by its two-letter label | normal: `gw` |
| `extend_to_word` | Extend to a word by its two-letter label | select: `gw` |
| `goto_next_tabstop` | Go to next snippet placeholder |  |
| `goto_prev_tabstop` | Go to previous snippet placeholder |  |
| `rotate_selections_first` | Make the first selection your primary one |  |
| `rotate_selections_last` | Make the last selection your primary one |  |
