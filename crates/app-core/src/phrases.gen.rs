// messages/ja.ftl から `mise run gen` で作る。手で直さない
use kernel::{Arg, Message};

pub fn app_name() -> Message {
    Message { key: "app-name".into(), args: [].into() }
}

pub fn activity_bar_label() -> Message {
    Message { key: "activity-bar-label".into(), args: [].into() }
}

pub fn settings_open() -> Message {
    Message { key: "settings-open".into(), args: [].into() }
}

pub fn settings_title() -> Message {
    Message { key: "settings-title".into(), args: [].into() }
}

pub fn settings_pages() -> Message {
    Message { key: "settings-pages".into(), args: [].into() }
}

pub fn settings_page_general() -> Message {
    Message { key: "settings-page-general".into(), args: [].into() }
}

pub fn settings_page_appearance() -> Message {
    Message { key: "settings-page-appearance".into(), args: [].into() }
}

pub fn settings_page_terminal() -> Message {
    Message { key: "settings-page-terminal".into(), args: [].into() }
}

pub fn settings_page_shortcuts() -> Message {
    Message { key: "settings-page-shortcuts".into(), args: [].into() }
}

pub fn settings_page_agents() -> Message {
    Message { key: "settings-page-agents".into(), args: [].into() }
}

pub fn settings_page_approval() -> Message {
    Message { key: "settings-page-approval".into(), args: [].into() }
}

pub fn settings_page_mcp() -> Message {
    Message { key: "settings-page-mcp".into(), args: [].into() }
}

pub fn settings_page_notifications() -> Message {
    Message { key: "settings-page-notifications".into(), args: [].into() }
}

pub fn settings_page_plugins() -> Message {
    Message { key: "settings-page-plugins".into(), args: [].into() }
}

pub fn settings_page_project() -> Message {
    Message { key: "settings-page-project".into(), args: [].into() }
}

pub fn settings_group_app() -> Message {
    Message { key: "settings-group-app".into(), args: [].into() }
}

pub fn settings_group_agents() -> Message {
    Message { key: "settings-group-agents".into(), args: [].into() }
}

pub fn settings_group_more() -> Message {
    Message { key: "settings-group-more".into(), args: [].into() }
}

pub fn settings_group_project() -> Message {
    Message { key: "settings-group-project".into(), args: [].into() }
}

pub fn settings_scope() -> Message {
    Message { key: "settings-scope".into(), args: [].into() }
}

pub fn settings_scope_all() -> Message {
    Message { key: "settings-scope-all".into(), args: [].into() }
}

pub fn settings_per_project() -> Message {
    Message { key: "settings-per-project".into(), args: [].into() }
}

pub fn settings_inherit() -> Message {
    Message { key: "settings-inherit".into(), args: [].into() }
}

pub fn settings_soon() -> Message {
    Message { key: "settings-soon".into(), args: [].into() }
}

pub fn settings_soon_note() -> Message {
    Message { key: "settings-soon-note".into(), args: [].into() }
}

pub fn settings_shortcuts_note() -> Message {
    Message { key: "settings-shortcuts-note".into(), args: [].into() }
}

pub fn settings_project_note(arg_project: Arg) -> Message {
    Message { key: "settings-project-note".into(), args: [("project".into(), arg_project)].into() }
}

pub fn settings_section_language() -> Message {
    Message { key: "settings-section-language".into(), args: [].into() }
}

pub fn settings_section_confirm() -> Message {
    Message { key: "settings-section-confirm".into(), args: [].into() }
}

pub fn settings_section_file() -> Message {
    Message { key: "settings-section-file".into(), args: [].into() }
}

pub fn settings_section_cli() -> Message {
    Message { key: "settings-section-cli".into(), args: [].into() }
}

pub fn settings_section_update() -> Message {
    Message { key: "settings-section-update".into(), args: [].into() }
}

pub fn settings_section_agents() -> Message {
    Message { key: "settings-section-agents".into(), args: [].into() }
}

pub fn settings_section_behavior() -> Message {
    Message { key: "settings-section-behavior".into(), args: [].into() }
}

pub fn settings_section_notify_when() -> Message {
    Message { key: "settings-section-notify-when".into(), args: [].into() }
}

pub fn settings_section_notify_how() -> Message {
    Message { key: "settings-section-notify-how".into(), args: [].into() }
}

pub fn settings_section_plugins() -> Message {
    Message { key: "settings-section-plugins".into(), args: [].into() }
}

pub fn settings_section_start() -> Message {
    Message { key: "settings-section-start".into(), args: [].into() }
}

pub fn settings_section_text() -> Message {
    Message { key: "settings-section-text".into(), args: [].into() }
}

pub fn settings_section_keys() -> Message {
    Message { key: "settings-section-keys".into(), args: [].into() }
}

pub fn settings_section_copy() -> Message {
    Message { key: "settings-section-copy".into(), args: [].into() }
}

pub fn settings_unit_px() -> Message {
    Message { key: "settings-unit-px".into(), args: [].into() }
}

pub fn settings_unit_percent() -> Message {
    Message { key: "settings-unit-percent".into(), args: [].into() }
}

pub fn settings_unit_times() -> Message {
    Message { key: "settings-unit-times".into(), args: [].into() }
}

pub fn settings_unit_lines() -> Message {
    Message { key: "settings-unit-lines".into(), args: [].into() }
}

pub fn settings_language() -> Message {
    Message { key: "settings-language".into(), args: [].into() }
}

pub fn settings_language_detail() -> Message {
    Message { key: "settings-language-detail".into(), args: [].into() }
}

pub fn settings_language_ja() -> Message {
    Message { key: "settings-language-ja".into(), args: [].into() }
}

pub fn settings_version() -> Message {
    Message { key: "settings-version".into(), args: [].into() }
}

pub fn settings_update_detail() -> Message {
    Message { key: "settings-update-detail".into(), args: [].into() }
}

pub fn settings_update_check() -> Message {
    Message { key: "settings-update-check".into(), args: [].into() }
}

pub fn settings_update_auto() -> Message {
    Message { key: "settings-update-auto".into(), args: [].into() }
}

pub fn settings_update_auto_detail() -> Message {
    Message { key: "settings-update-auto-detail".into(), args: [].into() }
}

pub fn settings_confirm_close() -> Message {
    Message { key: "settings-confirm-close".into(), args: [].into() }
}

pub fn settings_confirm_close_detail() -> Message {
    Message { key: "settings-confirm-close-detail".into(), args: [].into() }
}

pub fn settings_file() -> Message {
    Message { key: "settings-file".into(), args: [].into() }
}

pub fn settings_file_detail() -> Message {
    Message { key: "settings-file-detail".into(), args: [].into() }
}

pub fn settings_file_open() -> Message {
    Message { key: "settings-file-open".into(), args: [].into() }
}

pub fn settings_cli() -> Message {
    Message { key: "settings-cli".into(), args: [].into() }
}

pub fn settings_cli_detail() -> Message {
    Message { key: "settings-cli-detail".into(), args: [].into() }
}

pub fn settings_cli_install() -> Message {
    Message { key: "settings-cli-install".into(), args: [].into() }
}

pub fn settings_add() -> Message {
    Message { key: "settings-add".into(), args: [].into() }
}

pub fn settings_project_name() -> Message {
    Message { key: "settings-project-name".into(), args: [].into() }
}

pub fn settings_project_name_detail() -> Message {
    Message { key: "settings-project-name-detail".into(), args: [].into() }
}

pub fn settings_project_name_default() -> Message {
    Message { key: "settings-project-name-default".into(), args: [].into() }
}

pub fn settings_project_icon() -> Message {
    Message { key: "settings-project-icon".into(), args: [].into() }
}

pub fn settings_project_icon_detail() -> Message {
    Message { key: "settings-project-icon-detail".into(), args: [].into() }
}

pub fn settings_project_icon_default() -> Message {
    Message { key: "settings-project-icon-default".into(), args: [].into() }
}

pub fn settings_agent() -> Message {
    Message { key: "settings-agent".into(), args: [].into() }
}

pub fn settings_agent_detail() -> Message {
    Message { key: "settings-agent-detail".into(), args: [].into() }
}

pub fn settings_agent_claude() -> Message {
    Message { key: "settings-agent-claude".into(), args: [].into() }
}

pub fn settings_agent_claude_detail() -> Message {
    Message { key: "settings-agent-claude-detail".into(), args: [].into() }
}

pub fn settings_agent_more() -> Message {
    Message { key: "settings-agent-more".into(), args: [].into() }
}

pub fn settings_agent_more_detail() -> Message {
    Message { key: "settings-agent-more-detail".into(), args: [].into() }
}

pub fn settings_agent_decides() -> Message {
    Message { key: "settings-agent-decides".into(), args: [].into() }
}

pub fn settings_model() -> Message {
    Message { key: "settings-model".into(), args: [].into() }
}

pub fn settings_effort() -> Message {
    Message { key: "settings-effort".into(), args: [].into() }
}

pub fn settings_effort_detail() -> Message {
    Message { key: "settings-effort-detail".into(), args: [].into() }
}

pub fn settings_awake() -> Message {
    Message { key: "settings-awake".into(), args: [].into() }
}

pub fn settings_awake_detail() -> Message {
    Message { key: "settings-awake-detail".into(), args: [].into() }
}

pub fn settings_approval() -> Message {
    Message { key: "settings-approval".into(), args: [].into() }
}

pub fn settings_approval_detail() -> Message {
    Message { key: "settings-approval-detail".into(), args: [].into() }
}

pub fn settings_approval_ask() -> Message {
    Message { key: "settings-approval-ask".into(), args: [].into() }
}

pub fn settings_approval_rules() -> Message {
    Message { key: "settings-approval-rules".into(), args: [].into() }
}

pub fn settings_approval_rules_detail() -> Message {
    Message { key: "settings-approval-rules-detail".into(), args: [].into() }
}

pub fn settings_mcp() -> Message {
    Message { key: "settings-mcp".into(), args: [].into() }
}

pub fn settings_mcp_detail() -> Message {
    Message { key: "settings-mcp-detail".into(), args: [].into() }
}

pub fn settings_notify() -> Message {
    Message { key: "settings-notify".into(), args: [].into() }
}

pub fn settings_notify_approval() -> Message {
    Message { key: "settings-notify-approval".into(), args: [].into() }
}

pub fn settings_notify_done() -> Message {
    Message { key: "settings-notify-done".into(), args: [].into() }
}

pub fn settings_notify_error() -> Message {
    Message { key: "settings-notify-error".into(), args: [].into() }
}

pub fn settings_notify_focused() -> Message {
    Message { key: "settings-notify-focused".into(), args: [].into() }
}

pub fn settings_notify_sound() -> Message {
    Message { key: "settings-notify-sound".into(), args: [].into() }
}

pub fn settings_notify_sound_none() -> Message {
    Message { key: "settings-notify-sound-none".into(), args: [].into() }
}

pub fn settings_notify_badge() -> Message {
    Message { key: "settings-notify-badge".into(), args: [].into() }
}

pub fn settings_plugin_accounts() -> Message {
    Message { key: "settings-plugin-accounts".into(), args: [].into() }
}

pub fn settings_plugin_accounts_detail() -> Message {
    Message { key: "settings-plugin-accounts-detail".into(), args: [].into() }
}

pub fn settings_plugin_worktree() -> Message {
    Message { key: "settings-plugin-worktree".into(), args: [].into() }
}

pub fn settings_plugin_worktree_detail() -> Message {
    Message { key: "settings-plugin-worktree-detail".into(), args: [].into() }
}

pub fn settings_plugin_diff() -> Message {
    Message { key: "settings-plugin-diff".into(), args: [].into() }
}

pub fn settings_plugin_diff_detail() -> Message {
    Message { key: "settings-plugin-diff-detail".into(), args: [].into() }
}

pub fn settings_plugin_codex() -> Message {
    Message { key: "settings-plugin-codex".into(), args: [].into() }
}

pub fn settings_plugin_codex_detail() -> Message {
    Message { key: "settings-plugin-codex-detail".into(), args: [].into() }
}

pub fn settings_plugin_add() -> Message {
    Message { key: "settings-plugin-add".into(), args: [].into() }
}

pub fn settings_plugin_add_detail() -> Message {
    Message { key: "settings-plugin-add-detail".into(), args: [].into() }
}

pub fn settings_plugin_folder() -> Message {
    Message { key: "settings-plugin-folder".into(), args: [].into() }
}

pub fn settings_account() -> Message {
    Message { key: "settings-account".into(), args: [].into() }
}

pub fn settings_account_detail() -> Message {
    Message { key: "settings-account-detail".into(), args: [].into() }
}

pub fn settings_account_usual() -> Message {
    Message { key: "settings-account-usual".into(), args: [].into() }
}

pub fn settings_theme() -> Message {
    Message { key: "settings-theme".into(), args: [].into() }
}

pub fn settings_theme_system() -> Message {
    Message { key: "settings-theme-system".into(), args: [].into() }
}

pub fn settings_theme_light() -> Message {
    Message { key: "settings-theme-light".into(), args: [].into() }
}

pub fn settings_theme_dark() -> Message {
    Message { key: "settings-theme-dark".into(), args: [].into() }
}

pub fn settings_zoom() -> Message {
    Message { key: "settings-zoom".into(), args: [].into() }
}

pub fn settings_zoom_detail() -> Message {
    Message { key: "settings-zoom-detail".into(), args: [].into() }
}

pub fn settings_animation() -> Message {
    Message { key: "settings-animation".into(), args: [].into() }
}

pub fn settings_animation_detail() -> Message {
    Message { key: "settings-animation-detail".into(), args: [].into() }
}

pub fn settings_dim() -> Message {
    Message { key: "settings-dim".into(), args: [].into() }
}

pub fn settings_dim_detail() -> Message {
    Message { key: "settings-dim-detail".into(), args: [].into() }
}

pub fn settings_shell() -> Message {
    Message { key: "settings-shell".into(), args: [].into() }
}

pub fn settings_shell_detail() -> Message {
    Message { key: "settings-shell-detail".into(), args: [].into() }
}

pub fn settings_shell_default() -> Message {
    Message { key: "settings-shell-default".into(), args: [].into() }
}

pub fn settings_font() -> Message {
    Message { key: "settings-font".into(), args: [].into() }
}

pub fn settings_font_detail() -> Message {
    Message { key: "settings-font-detail".into(), args: [].into() }
}

pub fn settings_font_default() -> Message {
    Message { key: "settings-font-default".into(), args: [].into() }
}

pub fn settings_font_size() -> Message {
    Message { key: "settings-font-size".into(), args: [].into() }
}

pub fn settings_line_height() -> Message {
    Message { key: "settings-line-height".into(), args: [].into() }
}

pub fn settings_padding() -> Message {
    Message { key: "settings-padding".into(), args: [].into() }
}

pub fn settings_padding_detail() -> Message {
    Message { key: "settings-padding-detail".into(), args: [].into() }
}

pub fn settings_cursor() -> Message {
    Message { key: "settings-cursor".into(), args: [].into() }
}

pub fn settings_cursor_block() -> Message {
    Message { key: "settings-cursor-block".into(), args: [].into() }
}

pub fn settings_cursor_bar() -> Message {
    Message { key: "settings-cursor-bar".into(), args: [].into() }
}

pub fn settings_cursor_underline() -> Message {
    Message { key: "settings-cursor-underline".into(), args: [].into() }
}

pub fn settings_cursor_blink() -> Message {
    Message { key: "settings-cursor-blink".into(), args: [].into() }
}

pub fn settings_scrollback() -> Message {
    Message { key: "settings-scrollback".into(), args: [].into() }
}

pub fn settings_scrollback_detail() -> Message {
    Message { key: "settings-scrollback-detail".into(), args: [].into() }
}

pub fn settings_shift_enter() -> Message {
    Message { key: "settings-shift-enter".into(), args: [].into() }
}

pub fn settings_shift_enter_detail() -> Message {
    Message { key: "settings-shift-enter-detail".into(), args: [].into() }
}

pub fn settings_option() -> Message {
    Message { key: "settings-option".into(), args: [].into() }
}

pub fn settings_option_detail() -> Message {
    Message { key: "settings-option-detail".into(), args: [].into() }
}

pub fn settings_yen() -> Message {
    Message { key: "settings-yen".into(), args: [].into() }
}

pub fn settings_yen_detail() -> Message {
    Message { key: "settings-yen-detail".into(), args: [].into() }
}

pub fn settings_copy_select() -> Message {
    Message { key: "settings-copy-select".into(), args: [].into() }
}

pub fn settings_copy_select_detail() -> Message {
    Message { key: "settings-copy-select-detail".into(), args: [].into() }
}

pub fn settings_paste_right() -> Message {
    Message { key: "settings-paste-right".into(), args: [].into() }
}

pub fn settings_paste_middle() -> Message {
    Message { key: "settings-paste-middle".into(), args: [].into() }
}

pub fn settings_trim() -> Message {
    Message { key: "settings-trim".into(), args: [].into() }
}

pub fn settings_trim_detail() -> Message {
    Message { key: "settings-trim-detail".into(), args: [].into() }
}

pub fn settings_program_copy() -> Message {
    Message { key: "settings-program-copy".into(), args: [].into() }
}

pub fn settings_program_copy_detail() -> Message {
    Message { key: "settings-program-copy-detail".into(), args: [].into() }
}

pub fn sidebar_label() -> Message {
    Message { key: "sidebar-label".into(), args: [].into() }
}

pub fn sidebar_search() -> Message {
    Message { key: "sidebar-search".into(), args: [].into() }
}

pub fn sidebar_search_none() -> Message {
    Message { key: "sidebar-search-none".into(), args: [].into() }
}

pub fn project_add() -> Message {
    Message { key: "project-add".into(), args: [].into() }
}

pub fn project_add_hint() -> Message {
    Message { key: "project-add-hint".into(), args: [].into() }
}

pub fn task_new() -> Message {
    Message { key: "task-new".into(), args: [].into() }
}

pub fn task_project() -> Message {
    Message { key: "task-project".into(), args: [].into() }
}

pub fn task_title() -> Message {
    Message { key: "task-title".into(), args: [].into() }
}

pub fn task_title_example() -> Message {
    Message { key: "task-title-example".into(), args: [].into() }
}

pub fn task_create() -> Message {
    Message { key: "task-create".into(), args: [].into() }
}

pub fn task_menu(arg_task: Arg) -> Message {
    Message { key: "task-menu".into(), args: [("task".into(), arg_task)].into() }
}

pub fn task_rename() -> Message {
    Message { key: "task-rename".into(), args: [].into() }
}

pub fn task_rename_title() -> Message {
    Message { key: "task-rename-title".into(), args: [].into() }
}

pub fn task_rename_submit() -> Message {
    Message { key: "task-rename-submit".into(), args: [].into() }
}

pub fn task_remove() -> Message {
    Message { key: "task-remove".into(), args: [].into() }
}

pub fn task_remove_title(arg_task: Arg) -> Message {
    Message { key: "task-remove-title".into(), args: [("task".into(), arg_task)].into() }
}

pub fn task_remove_detail() -> Message {
    Message { key: "task-remove-detail".into(), args: [].into() }
}

pub fn task_remove_submit() -> Message {
    Message { key: "task-remove-submit".into(), args: [].into() }
}

pub fn project_fold(arg_project: Arg) -> Message {
    Message { key: "project-fold".into(), args: [("project".into(), arg_project)].into() }
}

pub fn project_unfold(arg_project: Arg) -> Message {
    Message { key: "project-unfold".into(), args: [("project".into(), arg_project)].into() }
}

pub fn project_menu(arg_project: Arg) -> Message {
    Message { key: "project-menu".into(), args: [("project".into(), arg_project)].into() }
}

pub fn project_remove() -> Message {
    Message { key: "project-remove".into(), args: [].into() }
}

pub fn project_remove_title(arg_project: Arg) -> Message {
    Message { key: "project-remove-title".into(), args: [("project".into(), arg_project)].into() }
}

pub fn project_remove_detail(arg_count: Arg) -> Message {
    Message { key: "project-remove-detail".into(), args: [("count".into(), arg_count)].into() }
}

pub fn project_remove_submit() -> Message {
    Message { key: "project-remove-submit".into(), args: [].into() }
}

pub fn dialog_cancel() -> Message {
    Message { key: "dialog-cancel".into(), args: [].into() }
}

pub fn dialog_close() -> Message {
    Message { key: "dialog-close".into(), args: [].into() }
}

pub fn tab_new() -> Message {
    Message { key: "tab-new".into(), args: [].into() }
}

pub fn tab_terminal(arg_number: Arg) -> Message {
    Message { key: "tab-terminal".into(), args: [("number".into(), arg_number)].into() }
}

pub fn tab_command(arg_command: Arg, arg_number: Arg) -> Message {
    Message { key: "tab-command".into(), args: [("command".into(), arg_command), ("number".into(), arg_number)].into() }
}

pub fn tab_close(arg_tab: Arg) -> Message {
    Message { key: "tab-close".into(), args: [("tab".into(), arg_tab)].into() }
}

pub fn tab_list(arg_count: Arg) -> Message {
    Message { key: "tab-list".into(), args: [("count".into(), arg_count)].into() }
}

pub fn tab_menu(arg_tab: Arg) -> Message {
    Message { key: "tab-menu".into(), args: [("tab".into(), arg_tab)].into() }
}

pub fn tab_split() -> Message {
    Message { key: "tab-split".into(), args: [].into() }
}

pub fn group_close() -> Message {
    Message { key: "group-close".into(), args: [].into() }
}

pub fn group_close_title() -> Message {
    Message { key: "group-close-title".into(), args: [].into() }
}

pub fn tab_close_title(arg_tab: Arg) -> Message {
    Message { key: "tab-close-title".into(), args: [("tab".into(), arg_tab)].into() }
}

pub fn tab_close_detail(arg_count: Arg) -> Message {
    Message { key: "tab-close-detail".into(), args: [("count".into(), arg_count)].into() }
}

pub fn tab_close_submit() -> Message {
    Message { key: "tab-close-submit".into(), args: [].into() }
}

pub fn tab_none() -> Message {
    Message { key: "tab-none".into(), args: [].into() }
}

pub fn side_right() -> Message {
    Message { key: "side-right".into(), args: [].into() }
}

pub fn side_left() -> Message {
    Message { key: "side-left".into(), args: [].into() }
}

pub fn side_down() -> Message {
    Message { key: "side-down".into(), args: [].into() }
}

pub fn side_up() -> Message {
    Message { key: "side-up".into(), args: [].into() }
}

pub fn pane_place() -> Message {
    Message { key: "pane-place".into(), args: [].into() }
}

pub fn pane_detach() -> Message {
    Message { key: "pane-detach".into(), args: [].into() }
}

pub fn pane_close() -> Message {
    Message { key: "pane-close".into(), args: [].into() }
}

pub fn pane_close_others() -> Message {
    Message { key: "pane-close-others".into(), args: [].into() }
}

pub fn pane_close_others_title() -> Message {
    Message { key: "pane-close-others-title".into(), args: [].into() }
}

pub fn pane_zoom() -> Message {
    Message { key: "pane-zoom".into(), args: [].into() }
}

pub fn pane_unzoom() -> Message {
    Message { key: "pane-unzoom".into(), args: [].into() }
}

pub fn running_title() -> Message {
    Message { key: "running-title".into(), args: [].into() }
}

pub fn running_none() -> Message {
    Message { key: "running-none".into(), args: [].into() }
}

pub fn running_place(arg_project: Arg, arg_task: Arg) -> Message {
    Message { key: "running-place".into(), args: [("project".into(), arg_project), ("task".into(), arg_task)].into() }
}

pub fn running_busy() -> Message {
    Message { key: "running-busy".into(), args: [].into() }
}

pub fn running_idle() -> Message {
    Message { key: "running-idle".into(), args: [].into() }
}

pub fn running_stop() -> Message {
    Message { key: "running-stop".into(), args: [].into() }
}

pub fn terminal_input() -> Message {
    Message { key: "terminal-input".into(), args: [].into() }
}

pub fn terminal_none() -> Message {
    Message { key: "terminal-none".into(), args: [].into() }
}

pub fn find_label() -> Message {
    Message { key: "find-label".into(), args: [].into() }
}

pub fn find_count(arg_count: Arg, arg_index: Arg) -> Message {
    Message { key: "find-count".into(), args: [("count".into(), arg_count), ("index".into(), arg_index)].into() }
}

pub fn find_many(arg_count: Arg) -> Message {
    Message { key: "find-many".into(), args: [("count".into(), arg_count)].into() }
}

pub fn find_none() -> Message {
    Message { key: "find-none".into(), args: [].into() }
}

pub fn find_older() -> Message {
    Message { key: "find-older".into(), args: [].into() }
}

pub fn find_newer() -> Message {
    Message { key: "find-newer".into(), args: [].into() }
}

pub fn terminal_link(arg_link: Arg) -> Message {
    Message { key: "terminal-link".into(), args: [("link".into(), arg_link)].into() }
}

pub fn terminal_lost() -> Message {
    Message { key: "terminal-lost".into(), args: [].into() }
}

pub fn terminal_reopen() -> Message {
    Message { key: "terminal-reopen".into(), args: [].into() }
}

pub fn terminal_replace() -> Message {
    Message { key: "terminal-replace".into(), args: [].into() }
}

pub fn error_unexpected() -> Message {
    Message { key: "error-unexpected".into(), args: [].into() }
}

pub fn error_close() -> Message {
    Message { key: "error-close".into(), args: [].into() }
}

pub fn error_task_title_blank() -> Message {
    Message { key: "error-task-title-blank".into(), args: [].into() }
}

pub fn error_task_unknown() -> Message {
    Message { key: "error-task-unknown".into(), args: [].into() }
}

pub fn error_store_in_use() -> Message {
    Message { key: "error-store-in-use".into(), args: [].into() }
}

pub fn error_store_newer() -> Message {
    Message { key: "error-store-newer".into(), args: [].into() }
}

pub fn error_settings(arg_path: Arg) -> Message {
    Message { key: "error-settings".into(), args: [("path".into(), arg_path)].into() }
}

pub fn error_store_failed() -> Message {
    Message { key: "error-store-failed".into(), args: [].into() }
}

pub fn error_folder_missing(arg_path: Arg) -> Message {
    Message { key: "error-folder-missing".into(), args: [("path".into(), arg_path)].into() }
}

pub fn error_link() -> Message {
    Message { key: "error-link".into(), args: [].into() }
}

pub fn error_shell_missing(arg_path: Arg) -> Message {
    Message { key: "error-shell-missing".into(), args: [("path".into(), arg_path)].into() }
}

pub fn error_terminal_failed() -> Message {
    Message { key: "error-terminal-failed".into(), args: [].into() }
}

pub fn error_terminal_lost() -> Message {
    Message { key: "error-terminal-lost".into(), args: [].into() }
}

pub fn error_terminal_version(arg_count: Arg) -> Message {
    Message { key: "error-terminal-version".into(), args: [("count".into(), arg_count)].into() }
}

pub fn error_terminal_stop() -> Message {
    Message { key: "error-terminal-stop".into(), args: [].into() }
}

pub fn menu_about() -> Message {
    Message { key: "menu-about".into(), args: [].into() }
}

pub fn menu_settings() -> Message {
    Message { key: "menu-settings".into(), args: [].into() }
}

pub fn menu_hide() -> Message {
    Message { key: "menu-hide".into(), args: [].into() }
}

pub fn menu_hide_others() -> Message {
    Message { key: "menu-hide-others".into(), args: [].into() }
}

pub fn menu_show_all() -> Message {
    Message { key: "menu-show-all".into(), args: [].into() }
}

pub fn menu_quit() -> Message {
    Message { key: "menu-quit".into(), args: [].into() }
}

pub fn menu_quit_all() -> Message {
    Message { key: "menu-quit-all".into(), args: [].into() }
}

pub fn menu_file() -> Message {
    Message { key: "menu-file".into(), args: [].into() }
}

pub fn menu_tab_new() -> Message {
    Message { key: "menu-tab-new".into(), args: [].into() }
}

pub fn menu_pane_close() -> Message {
    Message { key: "menu-pane-close".into(), args: [].into() }
}

pub fn menu_edit() -> Message {
    Message { key: "menu-edit".into(), args: [].into() }
}

pub fn menu_undo() -> Message {
    Message { key: "menu-undo".into(), args: [].into() }
}

pub fn menu_redo() -> Message {
    Message { key: "menu-redo".into(), args: [].into() }
}

pub fn menu_cut() -> Message {
    Message { key: "menu-cut".into(), args: [].into() }
}

pub fn menu_copy() -> Message {
    Message { key: "menu-copy".into(), args: [].into() }
}

pub fn menu_paste() -> Message {
    Message { key: "menu-paste".into(), args: [].into() }
}

pub fn menu_select_all() -> Message {
    Message { key: "menu-select-all".into(), args: [].into() }
}

pub fn menu_find() -> Message {
    Message { key: "menu-find".into(), args: [].into() }
}

pub fn menu_pane() -> Message {
    Message { key: "menu-pane".into(), args: [].into() }
}

pub fn menu_pane_zoom() -> Message {
    Message { key: "menu-pane-zoom".into(), args: [].into() }
}

pub fn menu_pane_equalize() -> Message {
    Message { key: "menu-pane-equalize".into(), args: [].into() }
}

pub fn menu_window() -> Message {
    Message { key: "menu-window".into(), args: [].into() }
}

pub fn menu_minimize() -> Message {
    Message { key: "menu-minimize".into(), args: [].into() }
}

pub fn menu_fullscreen() -> Message {
    Message { key: "menu-fullscreen".into(), args: [].into() }
}

pub fn menu_terminals() -> Message {
    Message { key: "menu-terminals".into(), args: [].into() }
}

pub fn quit_all_title(arg_count: Arg) -> Message {
    Message { key: "quit-all-title".into(), args: [("count".into(), arg_count)].into() }
}

pub fn quit_all_detail() -> Message {
    Message { key: "quit-all-detail".into(), args: [].into() }
}

pub fn quit_all_submit() -> Message {
    Message { key: "quit-all-submit".into(), args: [].into() }
}
