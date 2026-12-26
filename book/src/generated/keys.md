<!-- ANCHOR: movement -->
| Keys | What it does | Command |
| --- | --- | --- |
| `h`, `Left` | Move left | `move_char_left` |
| `j`, `Down` | Move down | `move_visual_line_down` |
| `k`, `Up` | Move up | `move_visual_line_up` |
| `l`, `Right` | Move right | `move_char_right` |
| `w` | Move to start of next word | `move_next_word_start` |
| `e` | Move to end of next word | `move_next_word_end` |
| `b` | Move to start of previous word | `move_prev_word_start` |
| `W` | Move to start of next long word | `move_next_long_word_start` |
| `E` | Move to end of next long word | `move_next_long_word_end` |
| `B` | Move to start of previous long word | `move_prev_long_word_start` |
| `f` | Select to the next given character | `find_next_char` |
| `F` | Select back to the previous given character | `find_prev_char` |
| `t` | Select to just before the next given character | `find_till_char` |
| `T` | Select back to just after the previous given character | `till_prev_char` |
| `Alt-.` | Repeat the last `f`, `t`, `m`, `[` or `]` motion | `repeat_last_motion` |
| `Home` | Go to line start | `goto_line_start` |
| `End` | Go to line end | `goto_line_end` |
| `G` | Go to line number N | `goto_line` |
| `Ctrl-d` | Move the cursor and page half a page down | `page_cursor_half_down` |
| `Ctrl-u` | Move the cursor and page half a page up | `page_cursor_half_up` |
| `Ctrl-f`, `PageDown` | Move page down | `page_down` |
| `Ctrl-b`, `PageUp` | Move page up | `page_up` |
| `Ctrl-o` | Go back in the jumplist | `jump_backward` |
| `Ctrl-i`, `Tab` | Go forward in the jumplist | `jump_forward` |
| `Ctrl-s` | Save the position to the jumplist | `save_selection` |
<!-- ANCHOR_END: movement -->

<!-- ANCHOR: changes -->
| Keys | What it does | Command |
| --- | --- | --- |
| `i` | Insert before selection | `insert_mode` |
| `a` | Append after selection | `append_mode` |
| `I` | Insert at start of line | `insert_at_line_start` |
| `A` | Insert at end of line | `insert_at_line_end` |
| `o` | Open new line below selection | `open_below` |
| `O` | Open new line above selection | `open_above` |
| `d` | Delete selection | `delete_selection` |
| `Alt-d` | Delete selection without yanking | `delete_selection_noyank` |
| `c` | Delete selection and enter insert mode | `change_selection` |
| `Alt-c` | Delete selection and enter insert mode, without yanking | `change_selection_noyank` |
| `r` | Replace each selected character with a given one | `replace` |
| `R` | Replace selection with yanked text | `replace_with_yanked` |
| `y` | Yank selection | `yank` |
| `p` | Paste after selection | `paste_after` |
| `P` | Paste before selection | `paste_before` |
| `"` | Choose a register for the next command | `select_register` |
| `u` | Undo change | `undo` |
| `U` | Redo change | `redo` |
| `Alt-u` | Go back to an earlier state of the text | `earlier` |
| `Alt-U` | Go forward to a later state of the text | `later` |
| `>` | Indent selection | `indent` |
| `<` | Unindent selection | `unindent` |
| `=` | Format selection (**LSP**) | `format_selections` |
| `J` | Join lines inside selection | `join_selections` |
| `Alt-J` | Join lines inside selection and select spaces | `join_selections_space` |
| `Alt-j` | Move the selected lines down | `move_lines_down` |
| `Alt-k` | Move the selected lines up | `move_lines_up` |
| `Ctrl-c` | Comment/uncomment selections | `toggle_comments` |
| `~` | Switch between uppercase and lowercase | `switch_case` |
| `` ` `` | Switch to lowercase | `switch_to_lowercase` |
| `` Alt-` `` | Switch to uppercase | `switch_to_uppercase` |
| `Ctrl-a` | Increase the number or date under the cursor | `increment` |
| `Ctrl-x` | Decrease the number or date under the cursor | `decrement` |
| `Q` | Start or stop recording a macro | `record_macro` |
| `q` | Play a macro | `replay_macro` |
<!-- ANCHOR_END: changes -->

<!-- ANCHOR: selections -->
| Keys | What it does | Command |
| --- | --- | --- |
| `x` | Select the line, or extend to the next one | `extend_line_below` |
| `X` | Extend selection to whole lines | `extend_to_line_bounds` |
| `Alt-x` | Shrink selection to whole lines | `shrink_to_line_bounds` |
| `%` | Select whole document | `select_all` |
| `;` | Reduce each selection to its cursor | `collapse_selection` |
| `Alt-;` | Swap the two ends of each selection | `flip_selections` |
| `Alt-:` | Ensure all selections face forward | `ensure_selections_forward` |
| `_` | Leave whitespace at the ends out of the selections | `trim_selections` |
| `C` | Add a cursor on the next line | `copy_selection_on_next_line` |
| `Alt-C` | Add a cursor on the previous line | `copy_selection_on_prev_line` |
| `s` | Select all regex matches inside selections | `select_regex` |
| `S` | Split selections on regex matches | `split_selection` |
| `Alt-s` | Split selection on newlines | `split_selection_on_newline` |
| `K` | Keep selections matching regex | `keep_selections` |
| `Alt-K` | Remove selections matching regex | `remove_selections` |
| `,` | Keep only the primary selection | `keep_primary_selection` |
| `Alt-,` | Remove primary selection | `remove_primary_selection` |
| `)` | Make the next selection the primary one | `rotate_selections_forward` |
| `(` | Make the previous selection the primary one | `rotate_selections_backward` |
| `Alt-)` | Move the text of each selection to the next one | `rotate_selection_contents_forward` |
| `Alt-(` | Move the text of each selection to the previous one | `rotate_selection_contents_backward` |
| `&` | Align the selections in a column | `align_selections` |
| `Alt--` | Merge selections | `merge_selections` |
| `Alt-_` | Merge consecutive selections | `merge_consecutive_selections` |
<!-- ANCHOR_END: selections -->

<!-- ANCHOR: syntax -->
| Keys | What it does | Command |
| --- | --- | --- |
| `Alt-o`, `Alt-Up` | Expand selection to parent syntax node (**TS**) | `expand_selection` |
| `Alt-i`, `Alt-Down` | Shrink selection to previously expanded syntax node (**TS**) | `shrink_selection` |
| `Alt-n`, `Alt-Right` | Select next sibling in the syntax tree (**TS**) | `select_next_sibling` |
| `Alt-p`, `Alt-Left` | Select previous sibling in the syntax tree (**TS**) | `select_prev_sibling` |
| `Alt-a` | Select all siblings of the current node (**TS**) | `select_all_siblings` |
| `Alt-I`, `Alt-Shift-Down` | Select all children of the current node (**TS**) | `select_all_children` |
| `Alt-e` | Move to end of the parent node (**TS**) | `move_parent_node_end` |
| `Alt-b` | Move to beginning of the parent node (**TS**) | `move_parent_node_start` |
<!-- ANCHOR_END: syntax -->

<!-- ANCHOR: search -->
| Keys | What it does | Command |
| --- | --- | --- |
| `/` | Search for regex pattern | `search` |
| `?` | Search backward for regex pattern | `rsearch` |
| `n` | Select next search match | `search_next` |
| `N` | Select previous search match | `search_prev` |
| `*` | Search for the selection, as a whole word if it is one | `search_selection_detect_word_boundaries` |
| `Alt-*` | Search for the selection | `search_selection` |
<!-- ANCHOR_END: search -->

<!-- ANCHOR: shell -->
| Keys | What it does | Command |
| --- | --- | --- |
| `\|` | Replace each selection with the output of a shell command it is piped to | `shell_pipe` |
| `Alt-\|` | Pipe each selection to a shell command, ignoring the output | `shell_pipe_to` |
| `!` | Insert the output of a shell command before each selection | `shell_insert_output` |
| `Alt-!` | Append the output of a shell command after each selection | `shell_append_output` |
| `$` | Keep the selections for which a shell command succeeds | `shell_keep_pipe` |
| `Ctrl-z` | Suspend Nelix and return to the shell | `suspend` |
<!-- ANCHOR_END: shell -->

<!-- ANCHOR: modes -->
| Keys | What it does | Command |
| --- | --- | --- |
| `v` | Enter select mode | `select_mode` |
| `:` | Type a `:` command | `command_mode` |
| `Esc` | Return to normal mode | `normal_mode` |
<!-- ANCHOR_END: modes -->

<!-- ANCHOR: goto -->
| Keys | What it does | Command |
| --- | --- | --- |
| `gg` | Go to line number N, or the start of the file | `goto_file_start` |
| `g\|` | Go to column number N, or the start of the line | `goto_column` |
| `ge` | Go to the last line | `goto_last_line` |
| `gf` | Go to files/URLs in selections | `goto_file` |
| `gh` | Go to line start | `goto_line_start` |
| `gl` | Go to line end | `goto_line_end` |
| `gs` | Go to first non-blank in line | `goto_first_nonwhitespace` |
| `gd` | Go to definition (**LSP**) | `goto_definition` |
| `gD` | Go to declaration (**LSP**) | `goto_declaration` |
| `gy` | Go to type definition (**LSP**) | `goto_type_definition` |
| `gr` | Go to references (**LSP**) | `goto_reference` |
| `gi` | Go to implementation (**LSP**) | `goto_implementation` |
| `gt` | Go to the top of the screen | `goto_window_top` |
| `gc` | Go to the middle of the screen | `goto_window_center` |
| `gb` | Go to the bottom of the screen | `goto_window_bottom` |
| `ga` | Go to last accessed file | `goto_last_accessed_file` |
| `gm` | Go to last modified file | `goto_last_modified_file` |
| `gn` | Go to next buffer | `goto_next_buffer` |
| `gp` | Go to previous buffer | `goto_previous_buffer` |
| `gk` | Move up | `move_line_up` |
| `gj` | Move down | `move_line_down` |
| `g.` | Go to the last change in this file | `goto_last_modification` |
| `gw` | Go to a word by its two-letter label | `goto_word` |
<!-- ANCHOR_END: goto -->

<!-- ANCHOR: match -->
| Keys | What it does | Command |
| --- | --- | --- |
| `mm` | Go to matching bracket | `match_brackets` |
| `ms` | Add a pair around the selection | `surround_add` |
| `mr` | Replace the pair around the cursor | `surround_replace` |
| `md` | Delete the pair around the cursor | `surround_delete` |
| `ma` | Select around a text object | `select_textobject_around` |
| `mi` | Select inside a text object | `select_textobject_inner` |
<!-- ANCHOR_END: match -->

<!-- ANCHOR: previous -->
| Keys | What it does | Command |
| --- | --- | --- |
| `[d` | Go to previous diagnostic (**LSP**) | `goto_prev_diag` |
| `[D` | Go to first diagnostic (**LSP**) | `goto_first_diag` |
| `[g` | Go to previous change | `goto_prev_change` |
| `[G` | Go to first change | `goto_first_change` |
| `[f` | Go to previous function (**TS**) | `goto_prev_function` |
| `[t` | Go to previous type definition (**TS**) | `goto_prev_class` |
| `[a` | Go to previous parameter (**TS**) | `goto_prev_parameter` |
| `[c` | Go to previous comment (**TS**) | `goto_prev_comment` |
| `[e` | Go to previous entry, such as an item of a list (**TS**) | `goto_prev_entry` |
| `[T` | Go to previous test (**TS**) | `goto_prev_test` |
| `[p` | Go to previous paragraph | `goto_prev_paragraph` |
| `[x` | Go to previous (X)HTML element (**TS**) | `goto_prev_xml_element` |
| `[n` | Goto previous conflict | `goto_prev_conflict` |
| `[ Space` | Add newline above | `add_newline_above` |
<!-- ANCHOR_END: previous -->

<!-- ANCHOR: next -->
| Keys | What it does | Command |
| --- | --- | --- |
| `]d` | Go to next diagnostic (**LSP**) | `goto_next_diag` |
| `]D` | Go to last diagnostic (**LSP**) | `goto_last_diag` |
| `]g` | Go to next change | `goto_next_change` |
| `]G` | Go to last change | `goto_last_change` |
| `]f` | Go to next function (**TS**) | `goto_next_function` |
| `]t` | Go to next type definition (**TS**) | `goto_next_class` |
| `]a` | Go to next parameter (**TS**) | `goto_next_parameter` |
| `]c` | Go to next comment (**TS**) | `goto_next_comment` |
| `]e` | Go to next entry, such as an item of a list (**TS**) | `goto_next_entry` |
| `]T` | Go to next test (**TS**) | `goto_next_test` |
| `]p` | Go to next paragraph | `goto_next_paragraph` |
| `]x` | Go to next (X)HTML element (**TS**) | `goto_next_xml_element` |
| `]n` | Goto next conflict | `goto_next_conflict` |
| `] Space` | Add newline below | `add_newline_below` |
<!-- ANCHOR_END: next -->

<!-- ANCHOR: window -->
| Keys | What it does | Command |
| --- | --- | --- |
| `Ctrl-w Ctrl-w`, `Ctrl-w w` | Go to next split | `rotate_view` |
| `Ctrl-w Ctrl-s`, `Ctrl-w s` | Split, with the new one below | `hsplit` |
| `Ctrl-w Ctrl-v`, `Ctrl-w v` | Split, with the new one on the right | `vsplit` |
| `Ctrl-w Ctrl-t`, `Ctrl-w t` | Switch between side by side and stacked | `transpose_view` |
| `Ctrl-w >` | Make the split wider | `widen_view` |
| `Ctrl-w <` | Make the split narrower | `narrow_view` |
| `Ctrl-w +` | Make the split higher | `heighten_view` |
| `Ctrl-w -` | Make the split lower | `lower_view` |
| `Ctrl-w =` | Make all splits the same size | `equalize_views` |
| `Ctrl-w f` | Go to files in selections (hsplit) | `goto_file_hsplit` |
| `Ctrl-w F` | Go to files in selections (vsplit) | `goto_file_vsplit` |
| `Ctrl-w Ctrl-q`, `Ctrl-w q` | Close split | `wclose` |
| `Ctrl-w Ctrl-o`, `Ctrl-w o` | Close all other splits | `wonly` |
| `Ctrl-w Ctrl-h`, `Ctrl-w h`, `Ctrl-w Left` | Jump to left split | `jump_view_left` |
| `Ctrl-w Ctrl-j`, `Ctrl-w j`, `Ctrl-w Down` | Jump to split below | `jump_view_down` |
| `Ctrl-w Ctrl-k`, `Ctrl-w k`, `Ctrl-w Up` | Jump to split above | `jump_view_up` |
| `Ctrl-w Ctrl-l`, `Ctrl-w l`, `Ctrl-w Right` | Jump to right split | `jump_view_right` |
| `Ctrl-w L` | Swap with right split | `swap_view_right` |
| `Ctrl-w K` | Swap with split above | `swap_view_up` |
| `Ctrl-w H` | Swap with left split | `swap_view_left` |
| `Ctrl-w J` | Swap with split below | `swap_view_down` |
| `Ctrl-w n Ctrl-s`, `Ctrl-w n s` | New buffer in a split below | `hsplit_new` |
| `Ctrl-w n Ctrl-v`, `Ctrl-w n v` | New buffer in a split on the right | `vsplit_new` |
<!-- ANCHOR_END: window -->

<!-- ANCHOR: space -->
| Keys | What it does | Command |
| --- | --- | --- |
| `Space f` | Open file picker | `file_picker` |
| `Space F` | Open file picker at current working directory | `file_picker_in_current_directory` |
| `Space e` | Open, focus or close the file tree | `file_tree` |
| `Space .` | Open file explorer at current buffer's directory | `file_explorer_in_current_buffer_directory` |
| `Space b` | Open buffer picker | `buffer_picker` |
| `Space o` | Open recent file picker | `recent_file_picker` |
| `Space j` | Open jumplist picker | `jumplist_picker` |
| `Space s` | Open symbol picker from LSP or syntax information (**LSP** or **TS**) | `lsp_or_syntax_symbol_picker` |
| `Space S` | Open workspace symbol picker from LSP or syntax information (**LSP** or **TS**) | `lsp_or_syntax_workspace_symbol_picker` |
| `Space d` | Open diagnostic picker (**LSP**) | `diagnostics_picker` |
| `Space D` | Open workspace diagnostic picker (**LSP**) | `workspace_diagnostics_picker` |
| `Space a` | Show code actions (**LSP**) | `code_action` |
| `Space '` | Open last picker | `last_picker` |
| `Space y` | Yank selections to clipboard | `yank_to_clipboard` |
| `Space Y` | Yank main selection to clipboard | `yank_main_selection_to_clipboard` |
| `Space p` | Paste clipboard after selections | `paste_clipboard_after` |
| `Space P` | Paste clipboard before selections | `paste_clipboard_before` |
| `Space R` | Replace selections by clipboard content | `replace_selections_with_clipboard` |
| `Space /` | Global search in workspace folder | `global_search` |
| `Space k` | Show documentation for the symbol under the cursor (**LSP**) | `hover` |
| `Space r` | Rename symbol (**LSP**) | `rename_symbol` |
| `Space h` | Select all references to the symbol in this file (**LSP**) | `select_references_to_symbol_under_cursor` |
| `Space c` | Comment/uncomment selections | `toggle_comments` |
| `Space C` | Block comment/uncomment selections | `toggle_block_comments` |
| `Space Alt-c` | Line comment/uncomment selections | `toggle_line_comments` |
| `Space ?` | Open command palette | `command_palette` |
| `Space ,` | Open settings | `settings_menu` |
<!-- ANCHOR_END: space -->

<!-- ANCHOR: git -->
| Keys | What it does | Command |
| --- | --- | --- |
| `Space g g` | Open changed file picker | `changed_file_picker` |
| `Space g s` | Stage the changes on the selected lines | `stage_changes` |
| `Space g S` | Stage the file | `stage_file` |
| `Space g r` | Unstage the changes on the selected lines | `unstage_changes` |
| `Space g R` | Unstage the file | `unstage_file` |
| `Space g u` | Undo the changes on the selected lines | `undo_change` |
| `Space g b` | Show the commit of the line | `blame_line` |
| `Space g d` | Compare with the last commit | `compare_with_last_commit` |
| `Space g h` | Compare with a commit from the history of the file | `file_history` |
| `Space g o` | Keep our side of the conflict | `keep_ours` |
| `Space g t` | Keep their side of the conflict | `keep_theirs` |
| `Space g a` | Keep both sides of the conflict | `keep_both` |
<!-- ANCHOR_END: git -->

<!-- ANCHOR: debug -->
| Keys | What it does | Command |
| --- | --- | --- |
| `Space G l` | Launch debug target | `dap_launch` |
| `Space G r` | Restart debugging session | `dap_restart` |
| `Space G b` | Toggle breakpoint | `dap_toggle_breakpoint` |
| `Space G c` | Continue program execution | `dap_continue` |
| `Space G h` | Pause program execution | `dap_pause` |
| `Space G i` | Step in | `dap_step_in` |
| `Space G o` | Step out | `dap_step_out` |
| `Space G n` | Step to next | `dap_next` |
| `Space G v` | List variables | `dap_variables` |
| `Space G t` | End debug session | `dap_terminate` |
| `Space G Ctrl-c` | Edit breakpoint condition on current line | `dap_edit_condition` |
| `Space G Ctrl-l` | Edit breakpoint log message on current line | `dap_edit_log` |
| `Space G e` | Enable exception breakpoints | `dap_enable_exceptions` |
| `Space G E` | Disable exception breakpoints | `dap_disable_exceptions` |
| `Space G s t` | Switch current thread | `dap_switch_thread` |
| `Space G s f` | Switch stack frame | `dap_switch_stack_frame` |
<!-- ANCHOR_END: debug -->

<!-- ANCHOR: view -->
| Keys | What it does | Command |
| --- | --- | --- |
| `zz`, `zc` | Scroll the line to the middle | `align_view_center` |
| `zt` | Scroll the line to the top | `align_view_top` |
| `zb` | Scroll the line to the bottom | `align_view_bottom` |
| `zm` | Scroll sideways to center the cursor | `align_view_middle` |
| `zk`, `z Up` | Scroll view up | `scroll_up` |
| `zj`, `z Down` | Scroll view down | `scroll_down` |
| `z Ctrl-b`, `z PageUp` | Move page up | `page_up` |
| `z Ctrl-f`, `z PageDown` | Move page down | `page_down` |
| `z Ctrl-u`, `z Backspace` | Move the cursor and page half a page up | `page_cursor_half_up` |
| `z Ctrl-d`, `z Space` | Move the cursor and page half a page down | `page_cursor_half_down` |
| `zf` | Open the fold at the cursor or close the innermost one around it | `toggle_fold` |
| `zF` | Close all folds | `fold_all` |
| `zO` | Open all folds | `open_all_folds` |
| `z/` | Search for regex pattern | `search` |
| `z?` | Search backward for regex pattern | `rsearch` |
| `zn` | Select next search match | `search_next` |
| `zN` | Select previous search match | `search_prev` |
<!-- ANCHOR_END: view -->

<!-- ANCHOR: select -->
| Keys | What it does | Command |
| --- | --- | --- |
| `h`, `Left` | Extend left | `extend_char_left` |
| `j`, `Down` | Extend down | `extend_visual_line_down` |
| `k`, `Up` | Extend up | `extend_visual_line_up` |
| `l`, `Right` | Extend right | `extend_char_right` |
| `t` | Extend to just before the next given character | `extend_till_char` |
| `f` | Extend to the next given character | `extend_next_char` |
| `T` | Extend back to just after the previous given character | `extend_till_prev_char` |
| `F` | Extend back to the previous given character | `extend_prev_char` |
| `Home` | Extend to line start | `extend_to_line_start` |
| `End` | Extend to line end | `extend_to_line_end` |
| `w` | Extend to start of next word | `extend_next_word_start` |
| `b` | Extend to start of previous word | `extend_prev_word_start` |
| `e` | Extend to end of next word | `extend_next_word_end` |
| `W` | Extend to start of next long word | `extend_next_long_word_start` |
| `B` | Extend to start of previous long word | `extend_prev_long_word_start` |
| `E` | Extend to end of next long word | `extend_next_long_word_end` |
| `v` | Return to normal mode | `normal_mode` |
| `Alt-e` | Extend to end of the parent node | `extend_parent_node_end` |
| `Alt-b` | Extend to beginning of the parent node | `extend_parent_node_start` |
| `n` | Add next search match to selection | `extend_search_next` |
| `N` | Add previous search match to selection | `extend_search_prev` |
| `Esc` | Return to normal mode | `exit_select_mode` |
| `gg` | Extend to line number N, or the start of the file | `extend_to_file_start` |
| `g\|` | Extend to column | `extend_to_column` |
| `ge` | Extend to last line | `extend_to_last_line` |
| `gk` | Extend up | `extend_line_up` |
| `gj` | Extend down | `extend_line_down` |
| `gw` | Extend to a word by its two-letter label | `extend_to_word` |
<!-- ANCHOR_END: select -->

<!-- ANCHOR: insert -->
| Keys | What it does | Command |
| --- | --- | --- |
| `Esc` | Return to normal mode | `normal_mode` |
| `Ctrl-s` | Start a new undo step | `commit_undo_checkpoint` |
| `Ctrl-x` | Invoke completion popup | `completion` |
| `Ctrl-r` | Insert the contents of a register | `insert_register` |
| `Ctrl-w`, `Alt-Backspace` | Delete previous word | `delete_word_backward` |
| `Alt-d`, `Alt-Delete` | Delete next word | `delete_word_forward` |
| `Ctrl-u` | Delete till start of line | `kill_to_line_start` |
| `Ctrl-k` | Delete till end of line | `kill_to_line_end` |
| `Ctrl-h`, `Backspace`, `Shift-Backspace` | Delete previous char | `delete_char_backward` |
| `Ctrl-d`, `Delete` | Delete next char | `delete_char_forward` |
| `Ctrl-j`, `Enter` | Insert a line break | `insert_newline` |
| `Tab` | Insert a tab in the indentation, or else go to the end of the syntax node | `smart_tab` |
| `Shift-Tab` | Insert a tab or spaces | `insert_tab` |
| `Up` | Move up | `move_visual_line_up` |
| `Down` | Move down | `move_visual_line_down` |
| `Left` | Move left | `move_char_left` |
| `Right` | Move right | `move_char_right` |
| `PageUp` | Move page up | `page_up` |
| `PageDown` | Move page down | `page_down` |
| `Home` | Go to line start | `goto_line_start` |
| `End` | Go to newline at line end | `goto_line_end_newline` |
<!-- ANCHOR_END: insert -->

