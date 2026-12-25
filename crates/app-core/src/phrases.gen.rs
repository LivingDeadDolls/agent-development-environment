// messages/ja.ftl から `mise run gen` で作る。手で直さない
use kernel::{Arg, Message};

pub fn app_name() -> Message {
    Message { key: "app-name".into(), args: [].into() }
}

pub fn command_name() -> Message {
    Message { key: "command-name".into(), args: [].into() }
}

pub fn activity_bar_label() -> Message {
    Message { key: "activity-bar-label".into(), args: [].into() }
}

pub fn help_menu() -> Message {
    Message { key: "help-menu".into(), args: [].into() }
}

pub fn help_shortcuts() -> Message {
    Message { key: "help-shortcuts".into(), args: [].into() }
}

pub fn help_update() -> Message {
    Message { key: "help-update".into(), args: [].into() }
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

pub fn settings_search() -> Message {
    Message { key: "settings-search".into(), args: [].into() }
}

pub fn settings_place(arg_page: Arg, arg_part: Arg) -> Message {
    Message { key: "settings-place".into(), args: [("page".into(), arg_page), ("part".into(), arg_part)].into() }
}

pub fn settings_search_none() -> Message {
    Message { key: "settings-search-none".into(), args: [].into() }
}

pub fn settings_language_words() -> Message {
    Message { key: "settings-language-words".into(), args: [].into() }
}

pub fn settings_confirm_close_words() -> Message {
    Message { key: "settings-confirm-close-words".into(), args: [].into() }
}

pub fn settings_quit_twice_words() -> Message {
    Message { key: "settings-quit-twice-words".into(), args: [].into() }
}

pub fn settings_file_words() -> Message {
    Message { key: "settings-file-words".into(), args: [].into() }
}

pub fn settings_cli_words() -> Message {
    Message { key: "settings-cli-words".into(), args: [].into() }
}

pub fn settings_version_words() -> Message {
    Message { key: "settings-version-words".into(), args: [].into() }
}

pub fn settings_archive_after_words() -> Message {
    Message { key: "settings-archive-after-words".into(), args: [].into() }
}

pub fn settings_states_words() -> Message {
    Message { key: "settings-states-words".into(), args: [].into() }
}

pub fn settings_theme_words() -> Message {
    Message { key: "settings-theme-words".into(), args: [].into() }
}

pub fn settings_background_words() -> Message {
    Message { key: "settings-background-words".into(), args: [].into() }
}

pub fn settings_transparency_words() -> Message {
    Message { key: "settings-transparency-words".into(), args: [].into() }
}

pub fn settings_zoom_words() -> Message {
    Message { key: "settings-zoom-words".into(), args: [].into() }
}

pub fn settings_marks_words() -> Message {
    Message { key: "settings-marks-words".into(), args: [].into() }
}

pub fn settings_tab_names_words() -> Message {
    Message { key: "settings-tab-names-words".into(), args: [].into() }
}

pub fn settings_dim_words() -> Message {
    Message { key: "settings-dim-words".into(), args: [].into() }
}

pub fn settings_shell_words() -> Message {
    Message { key: "settings-shell-words".into(), args: [].into() }
}

pub fn settings_font_words() -> Message {
    Message { key: "settings-font-words".into(), args: [].into() }
}

pub fn settings_font_size_words() -> Message {
    Message { key: "settings-font-size-words".into(), args: [].into() }
}

pub fn settings_line_height_words() -> Message {
    Message { key: "settings-line-height-words".into(), args: [].into() }
}

pub fn settings_padding_words() -> Message {
    Message { key: "settings-padding-words".into(), args: [].into() }
}

pub fn settings_scrollback_words() -> Message {
    Message { key: "settings-scrollback-words".into(), args: [].into() }
}

pub fn settings_yen_words() -> Message {
    Message { key: "settings-yen-words".into(), args: [].into() }
}

pub fn settings_option_words() -> Message {
    Message { key: "settings-option-words".into(), args: [].into() }
}

pub fn settings_copy_words() -> Message {
    Message { key: "settings-copy-words".into(), args: [].into() }
}

pub fn settings_paste_words() -> Message {
    Message { key: "settings-paste-words".into(), args: [].into() }
}

pub fn settings_trim_words() -> Message {
    Message { key: "settings-trim-words".into(), args: [].into() }
}

pub fn settings_writer_words() -> Message {
    Message { key: "settings-writer-words".into(), args: [].into() }
}

pub fn settings_diff_colors_words() -> Message {
    Message { key: "settings-diff-colors-words".into(), args: [].into() }
}

pub fn settings_fetch_words() -> Message {
    Message { key: "settings-fetch-words".into(), args: [].into() }
}

pub fn settings_autosave_words() -> Message {
    Message { key: "settings-autosave-words".into(), args: [].into() }
}

pub fn settings_wrap_words() -> Message {
    Message { key: "settings-wrap-words".into(), args: [].into() }
}

pub fn settings_whitespace_words() -> Message {
    Message { key: "settings-whitespace-words".into(), args: [].into() }
}

pub fn file_show_words() -> Message {
    Message { key: "file-show-words".into(), args: [].into() }
}

pub fn settings_markdown_words() -> Message {
    Message { key: "settings-markdown-words".into(), args: [].into() }
}

pub fn settings_final_newline_words() -> Message {
    Message { key: "settings-final-newline-words".into(), args: [].into() }
}

pub fn settings_format_words() -> Message {
    Message { key: "settings-format-words".into(), args: [].into() }
}

pub fn settings_minimap_words() -> Message {
    Message { key: "settings-minimap-words".into(), args: [].into() }
}

pub fn settings_vim_words() -> Message {
    Message { key: "settings-vim-words".into(), args: [].into() }
}

pub fn settings_notice_words() -> Message {
    Message { key: "settings-notice-words".into(), args: [].into() }
}

pub fn settings_chat_follow_up_words() -> Message {
    Message { key: "settings-chat-follow-up-words".into(), args: [].into() }
}

pub fn settings_chat_continue_words() -> Message {
    Message { key: "settings-chat-continue-words".into(), args: [].into() }
}

pub fn settings_chat_suggest_words() -> Message {
    Message { key: "settings-chat-suggest-words".into(), args: [].into() }
}

pub fn settings_notice_sound_words() -> Message {
    Message { key: "settings-notice-sound-words".into(), args: [].into() }
}

pub fn settings_project_name_words() -> Message {
    Message { key: "settings-project-name-words".into(), args: [].into() }
}

pub fn settings_project_icon_words() -> Message {
    Message { key: "settings-project-icon-words".into(), args: [].into() }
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

pub fn settings_page_changes() -> Message {
    Message { key: "settings-page-changes".into(), args: [].into() }
}

pub fn settings_page_editor() -> Message {
    Message { key: "settings-page-editor".into(), args: [].into() }
}

pub fn settings_page_shortcuts() -> Message {
    Message { key: "settings-page-shortcuts".into(), args: [].into() }
}

pub fn settings_page_browser() -> Message {
    Message { key: "settings-page-browser".into(), args: [].into() }
}

pub fn settings_page_notifications() -> Message {
    Message { key: "settings-page-notifications".into(), args: [].into() }
}

pub fn settings_page_chat() -> Message {
    Message { key: "settings-page-chat".into(), args: [].into() }
}

pub fn settings_page_quick() -> Message {
    Message { key: "settings-page-quick".into(), args: [].into() }
}

pub fn settings_page_plugins() -> Message {
    Message { key: "settings-page-plugins".into(), args: [].into() }
}

pub fn settings_page_worktree() -> Message {
    Message { key: "settings-page-worktree".into(), args: [].into() }
}

pub fn settings_page_environment() -> Message {
    Message { key: "settings-page-environment".into(), args: [].into() }
}

pub fn settings_page_project() -> Message {
    Message { key: "settings-page-project".into(), args: [].into() }
}

pub fn settings_group_app() -> Message {
    Message { key: "settings-group-app".into(), args: [].into() }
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

pub fn settings_inherit_value(arg_value: Arg) -> Message {
    Message { key: "settings-inherit-value".into(), args: [("value".into(), arg_value)].into() }
}

pub fn settings_secret_kept() -> Message {
    Message { key: "settings-secret-kept".into(), args: [].into() }
}

pub fn settings_secret_remove() -> Message {
    Message { key: "settings-secret-remove".into(), args: [].into() }
}

pub fn settings_section_diff() -> Message {
    Message { key: "settings-section-diff".into(), args: [].into() }
}

pub fn settings_diff_colors() -> Message {
    Message { key: "settings-diff-colors".into(), args: [].into() }
}

pub fn settings_diff_green_red() -> Message {
    Message { key: "settings-diff-green-red".into(), args: [].into() }
}

pub fn settings_diff_blue_orange() -> Message {
    Message { key: "settings-diff-blue-orange".into(), args: [].into() }
}

pub fn settings_section_remote() -> Message {
    Message { key: "settings-section-remote".into(), args: [].into() }
}

pub fn settings_fetch() -> Message {
    Message { key: "settings-fetch".into(), args: [].into() }
}

pub fn settings_fetch_detail() -> Message {
    Message { key: "settings-fetch-detail".into(), args: [].into() }
}

pub fn settings_section_writing() -> Message {
    Message { key: "settings-section-writing".into(), args: [].into() }
}

pub fn settings_writer() -> Message {
    Message { key: "settings-writer".into(), args: [].into() }
}

pub fn settings_writer_detail(arg_name: Arg) -> Message {
    Message { key: "settings-writer-detail".into(), args: [("name".into(), arg_name)].into() }
}

pub fn settings_writer_none() -> Message {
    Message { key: "settings-writer-none".into(), args: [].into() }
}

pub fn settings_writer_auto(arg_name: Arg) -> Message {
    Message { key: "settings-writer-auto".into(), args: [("name".into(), arg_name)].into() }
}

pub fn settings_writer_try() -> Message {
    Message { key: "settings-writer-try".into(), args: [].into() }
}

pub fn settings_writer_trying() -> Message {
    Message { key: "settings-writer-trying".into(), args: [].into() }
}

pub fn settings_writer_answer(arg_name: Arg, arg_text: Arg) -> Message {
    Message { key: "settings-writer-answer".into(), args: [("name".into(), arg_name), ("text".into(), arg_text)].into() }
}

pub fn settings_message_style() -> Message {
    Message { key: "settings-message-style".into(), args: [].into() }
}

pub fn settings_message_recent() -> Message {
    Message { key: "settings-message-recent".into(), args: [].into() }
}

pub fn settings_message_conventional() -> Message {
    Message { key: "settings-message-conventional".into(), args: [].into() }
}

pub fn settings_message_plain() -> Message {
    Message { key: "settings-message-plain".into(), args: [].into() }
}

pub fn settings_message_note() -> Message {
    Message { key: "settings-message-note".into(), args: [].into() }
}

pub fn settings_message_note_detail() -> Message {
    Message { key: "settings-message-note-detail".into(), args: [].into() }
}

pub fn settings_project_message() -> Message {
    Message { key: "settings-project-message".into(), args: [].into() }
}

pub fn settings_none() -> Message {
    Message { key: "settings-none".into(), args: [].into() }
}

pub fn settings_on() -> Message {
    Message { key: "settings-on".into(), args: [].into() }
}

pub fn settings_off() -> Message {
    Message { key: "settings-off".into(), args: [].into() }
}

pub fn settings_shortcuts_note() -> Message {
    Message { key: "settings-shortcuts-note".into(), args: [].into() }
}

pub fn settings_shortcut_press() -> Message {
    Message { key: "settings-shortcut-press".into(), args: [].into() }
}

pub fn settings_shortcut_none() -> Message {
    Message { key: "settings-shortcut-none".into(), args: [].into() }
}

pub fn settings_shortcut_clear(arg_title: Arg) -> Message {
    Message { key: "settings-shortcut-clear".into(), args: [("title".into(), arg_title)].into() }
}

pub fn settings_shortcut_reset(arg_title: Arg) -> Message {
    Message { key: "settings-shortcut-reset".into(), args: [("title".into(), arg_title)].into() }
}

pub fn settings_shortcut_taken(arg_keys: Arg, arg_title: Arg) -> Message {
    Message { key: "settings-shortcut-taken".into(), args: [("keys".into(), arg_keys), ("title".into(), arg_title)].into() }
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

pub fn settings_section_tasks() -> Message {
    Message { key: "settings-section-tasks".into(), args: [].into() }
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

pub fn settings_section_plugins() -> Message {
    Message { key: "settings-section-plugins".into(), args: [].into() }
}

pub fn settings_section_plugins_builtin() -> Message {
    Message { key: "settings-section-plugins-builtin".into(), args: [].into() }
}

pub fn settings_section_plugin_settings() -> Message {
    Message { key: "settings-section-plugin-settings".into(), args: [].into() }
}

pub fn settings_section_plugin_commands() -> Message {
    Message { key: "settings-section-plugin-commands".into(), args: [].into() }
}

pub fn settings_section_plugin_themes() -> Message {
    Message { key: "settings-section-plugin-themes".into(), args: [].into() }
}

pub fn settings_section_plugin_agents() -> Message {
    Message { key: "settings-section-plugin-agents".into(), args: [].into() }
}

pub fn settings_plugin_look() -> Message {
    Message { key: "settings-plugin-look".into(), args: [].into() }
}

pub fn settings_plugin_look_detail() -> Message {
    Message { key: "settings-plugin-look-detail".into(), args: [].into() }
}

pub fn settings_plugin_look_again() -> Message {
    Message { key: "settings-plugin-look-again".into(), args: [].into() }
}

pub fn settings_section_links() -> Message {
    Message { key: "settings-section-links".into(), args: [].into() }
}

pub fn settings_section_profiles() -> Message {
    Message { key: "settings-section-profiles".into(), args: [].into() }
}

pub fn settings_section_automation() -> Message {
    Message { key: "settings-section-automation".into(), args: [].into() }
}

pub fn settings_section_sites() -> Message {
    Message { key: "settings-section-sites".into(), args: [].into() }
}

pub fn search_google() -> Message {
    Message { key: "search-google".into(), args: [].into() }
}

pub fn search_bing() -> Message {
    Message { key: "search-bing".into(), args: [].into() }
}

pub fn search_duckduckgo() -> Message {
    Message { key: "search-duckduckgo".into(), args: [].into() }
}

pub fn search_yahoo_japan() -> Message {
    Message { key: "search-yahoo-japan".into(), args: [].into() }
}

pub fn search_brave() -> Message {
    Message { key: "search-brave".into(), args: [].into() }
}

pub fn search_ecosia() -> Message {
    Message { key: "search-ecosia".into(), args: [].into() }
}

pub fn settings_browser_search() -> Message {
    Message { key: "settings-browser-search".into(), args: [].into() }
}

pub fn settings_browser_search_words() -> Message {
    Message { key: "settings-browser-search-words".into(), args: [].into() }
}

pub fn settings_browser_search_other() -> Message {
    Message { key: "settings-browser-search-other".into(), args: [].into() }
}

pub fn settings_browser_search_url() -> Message {
    Message { key: "settings-browser-search-url".into(), args: [].into() }
}

pub fn settings_browser_home() -> Message {
    Message { key: "settings-browser-home".into(), args: [].into() }
}

pub fn settings_browser_home_words() -> Message {
    Message { key: "settings-browser-home-words".into(), args: [].into() }
}

pub fn settings_browser_home_default() -> Message {
    Message { key: "settings-browser-home-default".into(), args: [].into() }
}

pub fn settings_browser_zoom() -> Message {
    Message { key: "settings-browser-zoom".into(), args: [].into() }
}

pub fn settings_browser_zoom_detail() -> Message {
    Message { key: "settings-browser-zoom-detail".into(), args: [].into() }
}

pub fn settings_browser_links() -> Message {
    Message { key: "settings-browser-links".into(), args: [].into() }
}

pub fn settings_browser_links_detail() -> Message {
    Message { key: "settings-browser-links-detail".into(), args: [].into() }
}

pub fn settings_browser_links_words() -> Message {
    Message { key: "settings-browser-links-words".into(), args: [].into() }
}

pub fn settings_browser_links_outside() -> Message {
    Message { key: "settings-browser-links-outside".into(), args: [].into() }
}

pub fn settings_browser_links_tab() -> Message {
    Message { key: "settings-browser-links-tab".into(), args: [].into() }
}

pub fn settings_browser_links_split() -> Message {
    Message { key: "settings-browser-links-split".into(), args: [].into() }
}

pub fn settings_browser_link_menu() -> Message {
    Message { key: "settings-browser-link-menu".into(), args: [].into() }
}

pub fn settings_browser_link_menu_detail() -> Message {
    Message { key: "settings-browser-link-menu-detail".into(), args: [].into() }
}

pub fn settings_browser_link_preview() -> Message {
    Message { key: "settings-browser-link-preview".into(), args: [].into() }
}

pub fn settings_browser_link_preview_detail() -> Message {
    Message { key: "settings-browser-link-preview-detail".into(), args: [].into() }
}

pub fn settings_browser_profile() -> Message {
    Message { key: "settings-browser-profile".into(), args: [].into() }
}

pub fn settings_browser_profile_words() -> Message {
    Message { key: "settings-browser-profile-words".into(), args: [].into() }
}

pub fn settings_browser_profile_usual() -> Message {
    Message { key: "settings-browser-profile-usual".into(), args: [].into() }
}

pub fn settings_browser_profile_add() -> Message {
    Message { key: "settings-browser-profile-add".into(), args: [].into() }
}

pub fn settings_browser_profile_add_detail() -> Message {
    Message { key: "settings-browser-profile-add-detail".into(), args: [].into() }
}

pub fn settings_browser_profile_add_submit() -> Message {
    Message { key: "settings-browser-profile-add-submit".into(), args: [].into() }
}

pub fn settings_browser_profile_new(arg_number: Arg) -> Message {
    Message { key: "settings-browser-profile-new".into(), args: [("number".into(), arg_number)].into() }
}

pub fn settings_browser_profile_name() -> Message {
    Message { key: "settings-browser-profile-name".into(), args: [].into() }
}

pub fn settings_browser_profile_remove() -> Message {
    Message { key: "settings-browser-profile-remove".into(), args: [].into() }
}

pub fn settings_browser_profile_remove_title(arg_name: Arg) -> Message {
    Message { key: "settings-browser-profile-remove-title".into(), args: [("name".into(), arg_name)].into() }
}

pub fn settings_browser_clear() -> Message {
    Message { key: "settings-browser-clear".into(), args: [].into() }
}

pub fn settings_browser_clear_detail() -> Message {
    Message { key: "settings-browser-clear-detail".into(), args: [].into() }
}

pub fn settings_browser_clear_words() -> Message {
    Message { key: "settings-browser-clear-words".into(), args: [].into() }
}

pub fn settings_browser_clear_submit() -> Message {
    Message { key: "settings-browser-clear-submit".into(), args: [].into() }
}

pub fn settings_browser_clear_title(arg_name: Arg) -> Message {
    Message { key: "settings-browser-clear-title".into(), args: [("name".into(), arg_name)].into() }
}

pub fn settings_browser_clear_warning() -> Message {
    Message { key: "settings-browser-clear-warning".into(), args: [].into() }
}

pub fn settings_browser_automation() -> Message {
    Message { key: "settings-browser-automation".into(), args: [].into() }
}

pub fn settings_browser_automation_detail() -> Message {
    Message { key: "settings-browser-automation-detail".into(), args: [].into() }
}

pub fn settings_browser_automation_words() -> Message {
    Message { key: "settings-browser-automation-words".into(), args: [].into() }
}

pub fn settings_browser_site_forget() -> Message {
    Message { key: "settings-browser-site-forget".into(), args: [].into() }
}

pub fn settings_project_profile() -> Message {
    Message { key: "settings-project-profile".into(), args: [].into() }
}

pub fn settings_project_profile_detail() -> Message {
    Message { key: "settings-project-profile-detail".into(), args: [].into() }
}

pub fn settings_project_automation() -> Message {
    Message { key: "settings-project-automation".into(), args: [].into() }
}

pub fn settings_section_start() -> Message {
    Message { key: "settings-section-start".into(), args: [].into() }
}

pub fn settings_section_save() -> Message {
    Message { key: "settings-section-save".into(), args: [].into() }
}

pub fn settings_section_text() -> Message {
    Message { key: "settings-section-text".into(), args: [].into() }
}

pub fn settings_section_files() -> Message {
    Message { key: "settings-section-files".into(), args: [].into() }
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

pub fn settings_unit_ms() -> Message {
    Message { key: "settings-unit-ms".into(), args: [].into() }
}

pub fn settings_language() -> Message {
    Message { key: "settings-language".into(), args: [].into() }
}

pub fn settings_language_detail() -> Message {
    Message { key: "settings-language-detail".into(), args: [].into() }
}

pub fn settings_language_system() -> Message {
    Message { key: "settings-language-system".into(), args: [].into() }
}

pub fn settings_language_ja() -> Message {
    Message { key: "settings-language-ja".into(), args: [].into() }
}

pub fn settings_language_en() -> Message {
    Message { key: "settings-language-en".into(), args: [].into() }
}

pub fn settings_version() -> Message {
    Message { key: "settings-version".into(), args: [].into() }
}

pub fn settings_update_unavailable() -> Message {
    Message { key: "settings-update-unavailable".into(), args: [].into() }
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

pub fn update_checking() -> Message {
    Message { key: "update-checking".into(), args: [].into() }
}

pub fn update_latest() -> Message {
    Message { key: "update-latest".into(), args: [].into() }
}

pub fn update_found(arg_version: Arg) -> Message {
    Message { key: "update-found".into(), args: [("version".into(), arg_version)].into() }
}

pub fn update_open() -> Message {
    Message { key: "update-open".into(), args: [].into() }
}

pub fn update_title(arg_version: Arg) -> Message {
    Message { key: "update-title".into(), args: [("version".into(), arg_version)].into() }
}

pub fn update_detail() -> Message {
    Message { key: "update-detail".into(), args: [].into() }
}

pub fn update_submit() -> Message {
    Message { key: "update-submit".into(), args: [].into() }
}

pub fn update_downloading(arg_percent: Arg) -> Message {
    Message { key: "update-downloading".into(), args: [("percent".into(), arg_percent)].into() }
}

pub fn settings_confirm_close() -> Message {
    Message { key: "settings-confirm-close".into(), args: [].into() }
}

pub fn settings_archive_after() -> Message {
    Message { key: "settings-archive-after".into(), args: [].into() }
}

pub fn settings_archive_after_detail() -> Message {
    Message { key: "settings-archive-after-detail".into(), args: [].into() }
}

pub fn settings_archive_after_off() -> Message {
    Message { key: "settings-archive-after-off".into(), args: [].into() }
}

pub fn settings_archive_after_days(arg_days: Arg) -> Message {
    Message { key: "settings-archive-after-days".into(), args: [("days".into(), arg_days)].into() }
}

pub fn settings_states() -> Message {
    Message { key: "settings-states".into(), args: [].into() }
}

pub fn settings_states_detail() -> Message {
    Message { key: "settings-states-detail".into(), args: [].into() }
}

pub fn settings_quit_twice() -> Message {
    Message { key: "settings-quit-twice".into(), args: [].into() }
}

pub fn settings_quit_twice_detail() -> Message {
    Message { key: "settings-quit-twice-detail".into(), args: [].into() }
}

pub fn settings_reset(arg_name: Arg) -> Message {
    Message { key: "settings-reset".into(), args: [("name".into(), arg_name)].into() }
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

pub fn settings_cli_help() -> Message {
    Message { key: "settings-cli-help".into(), args: [].into() }
}

pub fn settings_cli_outside() -> Message {
    Message { key: "settings-cli-outside".into(), args: [].into() }
}

pub fn settings_cli_outside_detail(arg_path: Arg) -> Message {
    Message { key: "settings-cli-outside-detail".into(), args: [("path".into(), arg_path)].into() }
}

pub fn settings_cli_outside_ready(arg_path: Arg) -> Message {
    Message { key: "settings-cli-outside-ready".into(), args: [("path".into(), arg_path)].into() }
}

pub fn settings_cli_outside_taken(arg_path: Arg) -> Message {
    Message { key: "settings-cli-outside-taken".into(), args: [("path".into(), arg_path)].into() }
}

pub fn settings_cli_add() -> Message {
    Message { key: "settings-cli-add".into(), args: [].into() }
}

pub fn settings_cli_remove() -> Message {
    Message { key: "settings-cli-remove".into(), args: [].into() }
}

pub fn error_command_link(arg_path: Arg) -> Message {
    Message { key: "error-command-link".into(), args: [("path".into(), arg_path)].into() }
}

pub fn settings_project_name() -> Message {
    Message { key: "settings-project-name".into(), args: [].into() }
}

pub fn settings_project_folder() -> Message {
    Message { key: "settings-project-folder".into(), args: [].into() }
}

pub fn settings_project_folder_choose() -> Message {
    Message { key: "settings-project-folder-choose".into(), args: [].into() }
}

pub fn settings_project_folder_words() -> Message {
    Message { key: "settings-project-folder-words".into(), args: [].into() }
}

pub fn settings_project_icon() -> Message {
    Message { key: "settings-project-icon".into(), args: [].into() }
}

pub fn settings_project_icon_none() -> Message {
    Message { key: "settings-project-icon-none".into(), args: [].into() }
}

pub fn settings_project_icon_choose() -> Message {
    Message { key: "settings-project-icon-choose".into(), args: [].into() }
}

pub fn settings_project_icon_remove() -> Message {
    Message { key: "settings-project-icon-remove".into(), args: [].into() }
}

pub fn settings_quick_words() -> Message {
    Message { key: "settings-quick-words".into(), args: [].into() }
}

pub fn settings_quick_add() -> Message {
    Message { key: "settings-quick-add".into(), args: [].into() }
}

pub fn settings_quick_add_detail() -> Message {
    Message { key: "settings-quick-add-detail".into(), args: [].into() }
}

pub fn settings_quick_add_open() -> Message {
    Message { key: "settings-quick-add-open".into(), args: [].into() }
}

pub fn settings_quick_menu(arg_name: Arg) -> Message {
    Message { key: "settings-quick-menu".into(), args: [("name".into(), arg_name)].into() }
}

pub fn settings_quick_edit() -> Message {
    Message { key: "settings-quick-edit".into(), args: [].into() }
}

pub fn settings_quick_copy() -> Message {
    Message { key: "settings-quick-copy".into(), args: [].into() }
}

pub fn settings_quick_remove() -> Message {
    Message { key: "settings-quick-remove".into(), args: [].into() }
}

pub fn settings_quick_remove_title(arg_name: Arg) -> Message {
    Message { key: "settings-quick-remove-title".into(), args: [("name".into(), arg_name)].into() }
}

pub fn settings_quick_remove_detail() -> Message {
    Message { key: "settings-quick-remove-detail".into(), args: [].into() }
}

pub fn settings_quick_remove_submit() -> Message {
    Message { key: "settings-quick-remove-submit".into(), args: [].into() }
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

pub fn settings_plugin_problem(arg_problem: Arg) -> Message {
    Message { key: "settings-plugin-problem".into(), args: [("problem".into(), arg_problem)].into() }
}

pub fn settings_plugins_none() -> Message {
    Message { key: "settings-plugins-none".into(), args: [].into() }
}

pub fn settings_plugin_back() -> Message {
    Message { key: "settings-plugin-back".into(), args: [].into() }
}

pub fn settings_plugin_version(arg_version: Arg) -> Message {
    Message { key: "settings-plugin-version".into(), args: [("version".into(), arg_version)].into() }
}

pub fn settings_plugin_author(arg_author: Arg) -> Message {
    Message { key: "settings-plugin-author".into(), args: [("author".into(), arg_author)].into() }
}

pub fn settings_plugin_command(arg_command: Arg, arg_plugin: Arg) -> Message {
    Message { key: "settings-plugin-command".into(), args: [("command".into(), arg_command), ("plugin".into(), arg_plugin)].into() }
}

pub fn settings_plugin_files() -> Message {
    Message { key: "settings-plugin-files".into(), args: [].into() }
}

pub fn settings_plugin_files_detail() -> Message {
    Message { key: "settings-plugin-files-detail".into(), args: [].into() }
}

pub fn settings_section_notice_what() -> Message {
    Message { key: "settings-section-notice-what".into(), args: [].into() }
}

pub fn settings_section_notice_how() -> Message {
    Message { key: "settings-section-notice-how".into(), args: [].into() }
}

pub fn settings_notice_active() -> Message {
    Message { key: "settings-notice-active".into(), args: [].into() }
}

pub fn settings_notice_inactive() -> Message {
    Message { key: "settings-notice-inactive".into(), args: [].into() }
}

pub fn settings_notice_in_app() -> Message {
    Message { key: "settings-notice-in-app".into(), args: [].into() }
}

pub fn settings_notice_system() -> Message {
    Message { key: "settings-notice-system".into(), args: [].into() }
}

pub fn settings_notice_both() -> Message {
    Message { key: "settings-notice-both".into(), args: [].into() }
}

pub fn settings_notice_off() -> Message {
    Message { key: "settings-notice-off".into(), args: [].into() }
}

pub fn settings_notice_sound() -> Message {
    Message { key: "settings-notice-sound".into(), args: [].into() }
}

pub fn settings_notice_content() -> Message {
    Message { key: "settings-notice-content".into(), args: [].into() }
}

pub fn settings_notice_content_detail() -> Message {
    Message { key: "settings-notice-content-detail".into(), args: [].into() }
}

pub fn settings_notice_badge() -> Message {
    Message { key: "settings-notice-badge".into(), args: [].into() }
}

pub fn settings_notice_allow() -> Message {
    Message { key: "settings-notice-allow".into(), args: [].into() }
}

pub fn settings_notice_allow_open() -> Message {
    Message { key: "settings-notice-allow-open".into(), args: [].into() }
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

pub fn settings_theme_for_light() -> Message {
    Message { key: "settings-theme-for-light".into(), args: [].into() }
}

pub fn settings_theme_for_dark() -> Message {
    Message { key: "settings-theme-for-dark".into(), args: [].into() }
}

pub fn settings_section_themes() -> Message {
    Message { key: "settings-section-themes".into(), args: [].into() }
}

pub fn settings_section_background() -> Message {
    Message { key: "settings-section-background".into(), args: [].into() }
}

pub fn settings_theme_custom(arg_number: Arg) -> Message {
    Message { key: "settings-theme-custom".into(), args: [("number".into(), arg_number)].into() }
}

pub fn settings_theme_create() -> Message {
    Message { key: "settings-theme-create".into(), args: [].into() }
}

pub fn settings_theme_create_detail() -> Message {
    Message { key: "settings-theme-create-detail".into(), args: [].into() }
}

pub fn settings_theme_create_submit() -> Message {
    Message { key: "settings-theme-create-submit".into(), args: [].into() }
}

pub fn settings_theme_edit() -> Message {
    Message { key: "settings-theme-edit".into(), args: [].into() }
}

pub fn settings_theme_edit_name(arg_theme: Arg) -> Message {
    Message { key: "settings-theme-edit-name".into(), args: [("theme".into(), arg_theme)].into() }
}

pub fn settings_theme_back() -> Message {
    Message { key: "settings-theme-back".into(), args: [].into() }
}

pub fn settings_theme_name() -> Message {
    Message { key: "settings-theme-name".into(), args: [].into() }
}

pub fn settings_theme_remove() -> Message {
    Message { key: "settings-theme-remove".into(), args: [].into() }
}

pub fn settings_theme_remove_submit() -> Message {
    Message { key: "settings-theme-remove-submit".into(), args: [].into() }
}

pub fn settings_theme_remove_title(arg_theme: Arg) -> Message {
    Message { key: "settings-theme-remove-title".into(), args: [("theme".into(), arg_theme)].into() }
}

pub fn settings_theme_remove_detail() -> Message {
    Message { key: "settings-theme-remove-detail".into(), args: [].into() }
}

pub fn settings_section_colors_app() -> Message {
    Message { key: "settings-section-colors-app".into(), args: [].into() }
}

pub fn settings_section_colors_terminal() -> Message {
    Message { key: "settings-section-colors-terminal".into(), args: [].into() }
}

pub fn settings_color_background() -> Message {
    Message { key: "settings-color-background".into(), args: [].into() }
}

pub fn settings_color_panel() -> Message {
    Message { key: "settings-color-panel".into(), args: [].into() }
}

pub fn settings_color_raised() -> Message {
    Message { key: "settings-color-raised".into(), args: [].into() }
}

pub fn settings_color_text() -> Message {
    Message { key: "settings-color-text".into(), args: [].into() }
}

pub fn settings_color_muted() -> Message {
    Message { key: "settings-color-muted".into(), args: [].into() }
}

pub fn settings_color_line() -> Message {
    Message { key: "settings-color-line".into(), args: [].into() }
}

pub fn settings_color_accent() -> Message {
    Message { key: "settings-color-accent".into(), args: [].into() }
}

pub fn settings_color_on_accent() -> Message {
    Message { key: "settings-color-on-accent".into(), args: [].into() }
}

pub fn settings_color_focus() -> Message {
    Message { key: "settings-color-focus".into(), args: [].into() }
}

pub fn settings_color_blocked() -> Message {
    Message { key: "settings-color-blocked".into(), args: [].into() }
}

pub fn settings_color_done() -> Message {
    Message { key: "settings-color-done".into(), args: [].into() }
}

pub fn settings_color_error() -> Message {
    Message { key: "settings-color-error".into(), args: [].into() }
}

pub fn settings_color_match() -> Message {
    Message { key: "settings-color-match".into(), args: [].into() }
}

pub fn settings_color_match_current() -> Message {
    Message { key: "settings-color-match-current".into(), args: [].into() }
}

pub fn settings_color_black() -> Message {
    Message { key: "settings-color-black".into(), args: [].into() }
}

pub fn settings_color_red() -> Message {
    Message { key: "settings-color-red".into(), args: [].into() }
}

pub fn settings_color_green() -> Message {
    Message { key: "settings-color-green".into(), args: [].into() }
}

pub fn settings_color_yellow() -> Message {
    Message { key: "settings-color-yellow".into(), args: [].into() }
}

pub fn settings_color_blue() -> Message {
    Message { key: "settings-color-blue".into(), args: [].into() }
}

pub fn settings_color_magenta() -> Message {
    Message { key: "settings-color-magenta".into(), args: [].into() }
}

pub fn settings_color_cyan() -> Message {
    Message { key: "settings-color-cyan".into(), args: [].into() }
}

pub fn settings_color_white() -> Message {
    Message { key: "settings-color-white".into(), args: [].into() }
}

pub fn settings_color_bright_black() -> Message {
    Message { key: "settings-color-bright-black".into(), args: [].into() }
}

pub fn settings_color_bright_red() -> Message {
    Message { key: "settings-color-bright-red".into(), args: [].into() }
}

pub fn settings_color_bright_green() -> Message {
    Message { key: "settings-color-bright-green".into(), args: [].into() }
}

pub fn settings_color_bright_yellow() -> Message {
    Message { key: "settings-color-bright-yellow".into(), args: [].into() }
}

pub fn settings_color_bright_blue() -> Message {
    Message { key: "settings-color-bright-blue".into(), args: [].into() }
}

pub fn settings_color_bright_magenta() -> Message {
    Message { key: "settings-color-bright-magenta".into(), args: [].into() }
}

pub fn settings_color_bright_cyan() -> Message {
    Message { key: "settings-color-bright-cyan".into(), args: [].into() }
}

pub fn settings_color_bright_white() -> Message {
    Message { key: "settings-color-bright-white".into(), args: [].into() }
}

pub fn settings_background() -> Message {
    Message { key: "settings-background".into(), args: [].into() }
}

pub fn settings_background_none() -> Message {
    Message { key: "settings-background-none".into(), args: [].into() }
}

pub fn settings_background_choose() -> Message {
    Message { key: "settings-background-choose".into(), args: [].into() }
}

pub fn settings_background_remove() -> Message {
    Message { key: "settings-background-remove".into(), args: [].into() }
}

pub fn settings_background_strength() -> Message {
    Message { key: "settings-background-strength".into(), args: [].into() }
}

pub fn settings_transparency() -> Message {
    Message { key: "settings-transparency".into(), args: [].into() }
}

pub fn settings_transparency_detail() -> Message {
    Message { key: "settings-transparency-detail".into(), args: [].into() }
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

pub fn settings_marks() -> Message {
    Message { key: "settings-marks".into(), args: [].into() }
}

pub fn settings_marks_dot() -> Message {
    Message { key: "settings-marks-dot".into(), args: [].into() }
}

pub fn settings_marks_symbol() -> Message {
    Message { key: "settings-marks-symbol".into(), args: [].into() }
}

pub fn settings_tab_names() -> Message {
    Message { key: "settings-tab-names".into(), args: [].into() }
}

pub fn settings_tab_names_detail() -> Message {
    Message { key: "settings-tab-names-detail".into(), args: [].into() }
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

pub fn settings_shell_args() -> Message {
    Message { key: "settings-shell-args".into(), args: [].into() }
}

pub fn settings_shell_args_detail() -> Message {
    Message { key: "settings-shell-args-detail".into(), args: [].into() }
}

pub fn settings_shell_args_example() -> Message {
    Message { key: "settings-shell-args-example".into(), args: [].into() }
}

pub fn settings_restore() -> Message {
    Message { key: "settings-restore".into(), args: [].into() }
}

pub fn settings_restore_detail() -> Message {
    Message { key: "settings-restore-detail".into(), args: [].into() }
}

pub fn settings_restore_words() -> Message {
    Message { key: "settings-restore-words".into(), args: [].into() }
}

pub fn settings_access() -> Message {
    Message { key: "settings-access".into(), args: [].into() }
}

pub fn settings_access_detail() -> Message {
    Message { key: "settings-access-detail".into(), args: [].into() }
}

pub fn settings_access_words() -> Message {
    Message { key: "settings-access-words".into(), args: [].into() }
}

pub fn settings_hide_pointer() -> Message {
    Message { key: "settings-hide-pointer".into(), args: [].into() }
}

pub fn settings_hide_pointer_words() -> Message {
    Message { key: "settings-hide-pointer-words".into(), args: [].into() }
}

pub fn settings_separators() -> Message {
    Message { key: "settings-separators".into(), args: [].into() }
}

pub fn settings_separators_detail() -> Message {
    Message { key: "settings-separators-detail".into(), args: [].into() }
}

pub fn settings_separators_words() -> Message {
    Message { key: "settings-separators-words".into(), args: [].into() }
}

pub fn settings_import() -> Message {
    Message { key: "settings-import".into(), args: [].into() }
}

pub fn settings_import_none() -> Message {
    Message { key: "settings-import-none".into(), args: [].into() }
}

pub fn settings_import_title(arg_app: Arg) -> Message {
    Message { key: "settings-import-title".into(), args: [("app".into(), arg_app)].into() }
}

pub fn settings_import_submit() -> Message {
    Message { key: "settings-import-submit".into(), args: [].into() }
}

pub fn settings_import_words() -> Message {
    Message { key: "settings-import-words".into(), args: [].into() }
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

pub fn settings_font_weight() -> Message {
    Message { key: "settings-font-weight".into(), args: [].into() }
}

pub fn settings_bold_weight() -> Message {
    Message { key: "settings-bold-weight".into(), args: [].into() }
}

pub fn settings_font_weight_words() -> Message {
    Message { key: "settings-font-weight-words".into(), args: [].into() }
}

pub fn settings_ligatures() -> Message {
    Message { key: "settings-ligatures".into(), args: [].into() }
}

pub fn settings_ligatures_detail() -> Message {
    Message { key: "settings-ligatures-detail".into(), args: [].into() }
}

pub fn settings_ligatures_words() -> Message {
    Message { key: "settings-ligatures-words".into(), args: [].into() }
}

pub fn settings_contrast() -> Message {
    Message { key: "settings-contrast".into(), args: [].into() }
}

pub fn settings_contrast_detail() -> Message {
    Message { key: "settings-contrast-detail".into(), args: [].into() }
}

pub fn settings_contrast_auto() -> Message {
    Message { key: "settings-contrast-auto".into(), args: [].into() }
}

pub fn settings_contrast_ratio(arg_ratio: Arg) -> Message {
    Message { key: "settings-contrast-ratio".into(), args: [("ratio".into(), arg_ratio)].into() }
}

pub fn settings_contrast_words() -> Message {
    Message { key: "settings-contrast-words".into(), args: [].into() }
}

pub fn settings_bright_bold() -> Message {
    Message { key: "settings-bright-bold".into(), args: [].into() }
}

pub fn settings_images() -> Message {
    Message { key: "settings-images".into(), args: [].into() }
}

pub fn settings_images_detail() -> Message {
    Message { key: "settings-images-detail".into(), args: [].into() }
}

pub fn settings_images_words() -> Message {
    Message { key: "settings-images-words".into(), args: [].into() }
}

pub fn settings_section_screen() -> Message {
    Message { key: "settings-section-screen".into(), args: [].into() }
}

pub fn settings_section_scroll() -> Message {
    Message { key: "settings-section-scroll".into(), args: [].into() }
}

pub fn settings_scroll_speed() -> Message {
    Message { key: "settings-scroll-speed".into(), args: [].into() }
}

pub fn settings_scroll_fast() -> Message {
    Message { key: "settings-scroll-fast".into(), args: [].into() }
}

pub fn settings_scroll_fast_detail() -> Message {
    Message { key: "settings-scroll-fast-detail".into(), args: [].into() }
}

pub fn settings_scroll_programs() -> Message {
    Message { key: "settings-scroll-programs".into(), args: [].into() }
}

pub fn settings_scroll_programs_detail() -> Message {
    Message { key: "settings-scroll-programs-detail".into(), args: [].into() }
}

pub fn settings_scroll_words() -> Message {
    Message { key: "settings-scroll-words".into(), args: [].into() }
}

pub fn settings_scroll_input() -> Message {
    Message { key: "settings-scroll-input".into(), args: [].into() }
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

pub fn settings_autosave() -> Message {
    Message { key: "settings-autosave".into(), args: [].into() }
}

pub fn settings_autosave_detail() -> Message {
    Message { key: "settings-autosave-detail".into(), args: [].into() }
}

pub fn settings_autosave_delay() -> Message {
    Message { key: "settings-autosave-delay".into(), args: [].into() }
}

pub fn settings_editor_font_detail() -> Message {
    Message { key: "settings-editor-font-detail".into(), args: [].into() }
}

pub fn settings_wrap() -> Message {
    Message { key: "settings-wrap".into(), args: [].into() }
}

pub fn settings_final_newline() -> Message {
    Message { key: "settings-final-newline".into(), args: [].into() }
}

pub fn settings_format() -> Message {
    Message { key: "settings-format".into(), args: [].into() }
}

pub fn settings_format_hint() -> Message {
    Message { key: "settings-format-hint".into(), args: [].into() }
}

pub fn settings_format_note() -> Message {
    Message { key: "settings-format-note".into(), args: [].into() }
}

pub fn settings_minimap() -> Message {
    Message { key: "settings-minimap".into(), args: [].into() }
}

pub fn settings_vim() -> Message {
    Message { key: "settings-vim".into(), args: [].into() }
}

pub fn settings_markdown() -> Message {
    Message { key: "settings-markdown".into(), args: [].into() }
}

pub fn settings_whitespace() -> Message {
    Message { key: "settings-whitespace".into(), args: [].into() }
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

pub fn settings_env_add() -> Message {
    Message { key: "settings-env-add".into(), args: [].into() }
}

pub fn settings_env_detail() -> Message {
    Message { key: "settings-env-detail".into(), args: [].into() }
}

pub fn settings_env_name() -> Message {
    Message { key: "settings-env-name".into(), args: [].into() }
}

pub fn settings_env_exists(arg_name: Arg) -> Message {
    Message { key: "settings-env-exists".into(), args: [("name".into(), arg_name)].into() }
}

pub fn settings_env_name_example() -> Message {
    Message { key: "settings-env-name-example".into(), args: [].into() }
}

pub fn settings_env_kind(arg_name: Arg) -> Message {
    Message { key: "settings-env-kind".into(), args: [("name".into(), arg_name)].into() }
}

pub fn settings_env_text() -> Message {
    Message { key: "settings-env-text".into(), args: [].into() }
}

pub fn settings_env_run() -> Message {
    Message { key: "settings-env-run".into(), args: [].into() }
}

pub fn settings_env_run_example() -> Message {
    Message { key: "settings-env-run-example".into(), args: [].into() }
}

pub fn settings_env_value(arg_name: Arg) -> Message {
    Message { key: "settings-env-value".into(), args: [("name".into(), arg_name)].into() }
}

pub fn settings_env_check() -> Message {
    Message { key: "settings-env-check".into(), args: [].into() }
}

pub fn settings_env_checked() -> Message {
    Message { key: "settings-env-checked".into(), args: [].into() }
}

pub fn settings_env_remove(arg_name: Arg) -> Message {
    Message { key: "settings-env-remove".into(), args: [("name".into(), arg_name)].into() }
}

pub fn settings_env_paste() -> Message {
    Message { key: "settings-env-paste".into(), args: [].into() }
}

pub fn settings_env_paste_example() -> Message {
    Message { key: "settings-env-paste-example".into(), args: [].into() }
}

pub fn settings_env_take() -> Message {
    Message { key: "settings-env-take".into(), args: [].into() }
}

pub fn settings_env_words() -> Message {
    Message { key: "settings-env-words".into(), args: [].into() }
}

pub fn settings_worktree_create() -> Message {
    Message { key: "settings-worktree-create".into(), args: [].into() }
}

pub fn settings_worktree_base() -> Message {
    Message { key: "settings-worktree-base".into(), args: [].into() }
}

pub fn settings_worktree_base_usual() -> Message {
    Message { key: "settings-worktree-base-usual".into(), args: [].into() }
}

pub fn settings_worktree_place() -> Message {
    Message { key: "settings-worktree-place".into(), args: [].into() }
}

pub fn settings_worktree_place_detail() -> Message {
    Message { key: "settings-worktree-place-detail".into(), args: [].into() }
}

pub fn settings_worktree_place_usual() -> Message {
    Message { key: "settings-worktree-place-usual".into(), args: [].into() }
}

pub fn settings_worktree_prefix() -> Message {
    Message { key: "settings-worktree-prefix".into(), args: [].into() }
}

pub fn settings_worktree_prefix_detail() -> Message {
    Message { key: "settings-worktree-prefix-detail".into(), args: [].into() }
}

pub fn settings_worktree_prefix_usual() -> Message {
    Message { key: "settings-worktree-prefix-usual".into(), args: [].into() }
}

pub fn settings_worktree_tidy() -> Message {
    Message { key: "settings-worktree-tidy".into(), args: [].into() }
}

pub fn settings_worktree_tidy_detail() -> Message {
    Message { key: "settings-worktree-tidy-detail".into(), args: [].into() }
}

pub fn settings_worktree_tidy_days(arg_days: Arg) -> Message {
    Message { key: "settings-worktree-tidy-days".into(), args: [("days".into(), arg_days)].into() }
}

pub fn settings_worktree_tidy_count(arg_count: Arg, arg_days: Arg) -> Message {
    Message { key: "settings-worktree-tidy-count".into(), args: [("count".into(), arg_count), ("days".into(), arg_days)].into() }
}

pub fn settings_worktree_words() -> Message {
    Message { key: "settings-worktree-words".into(), args: [].into() }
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

pub fn sidebar_show() -> Message {
    Message { key: "sidebar-show".into(), args: [].into() }
}

pub fn sidebar_hide() -> Message {
    Message { key: "sidebar-hide".into(), args: [].into() }
}

pub fn sidebar_pinned() -> Message {
    Message { key: "sidebar-pinned".into(), args: [].into() }
}

pub fn sidebar_snoozed() -> Message {
    Message { key: "sidebar-snoozed".into(), args: [].into() }
}

pub fn sidebar_archived() -> Message {
    Message { key: "sidebar-archived".into(), args: [].into() }
}

pub fn sidebar_more(arg_count: Arg) -> Message {
    Message { key: "sidebar-more".into(), args: [("count".into(), arg_count)].into() }
}

pub fn sidebar_all() -> Message {
    Message { key: "sidebar-all".into(), args: [].into() }
}

pub fn sidebar_no_state() -> Message {
    Message { key: "sidebar-no-state".into(), args: [].into() }
}

pub fn view_menu() -> Message {
    Message { key: "view-menu".into(), args: [].into() }
}

pub fn view_group() -> Message {
    Message { key: "view-group".into(), args: [].into() }
}

pub fn view_group_project() -> Message {
    Message { key: "view-group-project".into(), args: [].into() }
}

pub fn view_group_state() -> Message {
    Message { key: "view-group-state".into(), args: [].into() }
}

pub fn view_group_none() -> Message {
    Message { key: "view-group-none".into(), args: [].into() }
}

pub fn view_sort() -> Message {
    Message { key: "view-sort".into(), args: [].into() }
}

pub fn view_sort_manual() -> Message {
    Message { key: "view-sort-manual".into(), args: [].into() }
}

pub fn view_sort_name() -> Message {
    Message { key: "view-sort-name".into(), args: [].into() }
}

pub fn view_sort_recent() -> Message {
    Message { key: "view-sort-recent".into(), args: [].into() }
}

pub fn view_sort_attention() -> Message {
    Message { key: "view-sort-attention".into(), args: [].into() }
}

pub fn view_projects_sort() -> Message {
    Message { key: "view-projects-sort".into(), args: [].into() }
}

pub fn view_filter() -> Message {
    Message { key: "view-filter".into(), args: [].into() }
}

pub fn view_filter_attention() -> Message {
    Message { key: "view-filter-attention".into(), args: [].into() }
}

pub fn view_filter_running() -> Message {
    Message { key: "view-filter-running".into(), args: [].into() }
}

pub fn view_filter_worktree() -> Message {
    Message { key: "view-filter-worktree".into(), args: [].into() }
}

pub fn view_filter_mine() -> Message {
    Message { key: "view-filter-mine".into(), args: [].into() }
}

pub fn view_projects() -> Message {
    Message { key: "view-projects".into(), args: [].into() }
}

pub fn view_items() -> Message {
    Message { key: "view-items".into(), args: [].into() }
}

pub fn view_item_agents() -> Message {
    Message { key: "view-item-agents".into(), args: [].into() }
}

pub fn view_item_plugins() -> Message {
    Message { key: "view-item-plugins".into(), args: [].into() }
}

pub fn view_item_branch() -> Message {
    Message { key: "view-item-branch".into(), args: [].into() }
}

pub fn view_item_ports() -> Message {
    Message { key: "view-item-ports".into(), args: [].into() }
}

pub fn view_item_time() -> Message {
    Message { key: "view-item-time".into(), args: [].into() }
}

pub fn view_compact() -> Message {
    Message { key: "view-compact".into(), args: [].into() }
}

pub fn view_fold_all() -> Message {
    Message { key: "view-fold-all".into(), args: [].into() }
}

pub fn view_unfold_all() -> Message {
    Message { key: "view-unfold-all".into(), args: [].into() }
}

pub fn view_filtering(arg_count: Arg) -> Message {
    Message { key: "view-filtering".into(), args: [("count".into(), arg_count)].into() }
}

pub fn view_filter_clear() -> Message {
    Message { key: "view-filter-clear".into(), args: [].into() }
}

pub fn agents_idle(arg_count: Arg) -> Message {
    Message { key: "agents-idle".into(), args: [("count".into(), arg_count)].into() }
}

pub fn task_children(arg_count: Arg) -> Message {
    Message { key: "task-children".into(), args: [("count".into(), arg_count)].into() }
}

pub fn task_look() -> Message {
    Message { key: "task-look".into(), args: [].into() }
}

pub fn task_folder() -> Message {
    Message { key: "task-folder".into(), args: [].into() }
}

pub fn task_copy_branch() -> Message {
    Message { key: "task-copy-branch".into(), args: [].into() }
}

pub fn task_parent() -> Message {
    Message { key: "task-parent".into(), args: [].into() }
}

pub fn task_parent_none() -> Message {
    Message { key: "task-parent-none".into(), args: [].into() }
}

pub fn task_choose_children() -> Message {
    Message { key: "task-choose-children".into(), args: [].into() }
}

pub fn time_now() -> Message {
    Message { key: "time-now".into(), args: [].into() }
}

pub fn project_group() -> Message {
    Message { key: "project-group".into(), args: [].into() }
}

pub fn project_group_new() -> Message {
    Message { key: "project-group-new".into(), args: [].into() }
}

pub fn project_group_leave() -> Message {
    Message { key: "project-group-leave".into(), args: [].into() }
}

pub fn project_group_title() -> Message {
    Message { key: "project-group-title".into(), args: [].into() }
}

pub fn project_group_label() -> Message {
    Message { key: "project-group-label".into(), args: [].into() }
}

pub fn project_group_submit() -> Message {
    Message { key: "project-group-submit".into(), args: [].into() }
}

pub fn project_group_rename() -> Message {
    Message { key: "project-group-rename".into(), args: [].into() }
}

pub fn project_group_dissolve() -> Message {
    Message { key: "project-group-dissolve".into(), args: [].into() }
}

pub fn project_hide() -> Message {
    Message { key: "project-hide".into(), args: [].into() }
}

pub fn port_open(arg_port: Arg) -> Message {
    Message { key: "port-open".into(), args: [("port".into(), arg_port)].into() }
}

pub fn port_copy() -> Message {
    Message { key: "port-copy".into(), args: [].into() }
}

pub fn port_stop(arg_program: Arg) -> Message {
    Message { key: "port-stop".into(), args: [("program".into(), arg_program)].into() }
}

pub fn port_stop_title(arg_port: Arg, arg_program: Arg) -> Message {
    Message { key: "port-stop-title".into(), args: [("port".into(), arg_port), ("program".into(), arg_program)].into() }
}

pub fn port_stop_detail() -> Message {
    Message { key: "port-stop-detail".into(), args: [].into() }
}

pub fn port_stop_submit() -> Message {
    Message { key: "port-stop-submit".into(), args: [].into() }
}

pub fn sidebar_rows_failed() -> Message {
    Message { key: "sidebar-rows-failed".into(), args: [].into() }
}

pub fn project_add() -> Message {
    Message { key: "project-add".into(), args: [].into() }
}

pub fn project_add_hint() -> Message {
    Message { key: "project-add-hint".into(), args: [].into() }
}

pub fn project_add_folder() -> Message {
    Message { key: "project-add-folder".into(), args: [].into() }
}

pub fn project_add_submit() -> Message {
    Message { key: "project-add-submit".into(), args: [].into() }
}

pub fn project_drop() -> Message {
    Message { key: "project-drop".into(), args: [].into() }
}

pub fn project_clone() -> Message {
    Message { key: "project-clone".into(), args: [].into() }
}

pub fn project_clone_submit() -> Message {
    Message { key: "project-clone-submit".into(), args: [].into() }
}

pub fn project_clone_stop(arg_project: Arg) -> Message {
    Message { key: "project-clone-stop".into(), args: [("project".into(), arg_project)].into() }
}

pub fn project_cloning(arg_percent: Arg) -> Message {
    Message { key: "project-cloning".into(), args: [("percent".into(), arg_percent)].into() }
}

pub fn project_new() -> Message {
    Message { key: "project-new".into(), args: [].into() }
}

pub fn project_scratch() -> Message {
    Message { key: "project-scratch".into(), args: [].into() }
}

pub fn project_none() -> Message {
    Message { key: "project-none".into(), args: [].into() }
}

pub fn project_url() -> Message {
    Message { key: "project-url".into(), args: [].into() }
}

pub fn project_url_example() -> Message {
    Message { key: "project-url-example".into(), args: [].into() }
}

pub fn project_place() -> Message {
    Message { key: "project-place".into(), args: [].into() }
}

pub fn project_place_choose() -> Message {
    Message { key: "project-place-choose".into(), args: [].into() }
}

pub fn project_folder_name() -> Message {
    Message { key: "project-folder-name".into(), args: [].into() }
}

pub fn project_folder_name_example() -> Message {
    Message { key: "project-folder-name-example".into(), args: [].into() }
}

pub fn project_folder_name_usual() -> Message {
    Message { key: "project-folder-name-usual".into(), args: [].into() }
}

pub fn project_repository() -> Message {
    Message { key: "project-repository".into(), args: [].into() }
}

pub fn project_inside_separate(arg_count: Arg) -> Message {
    Message { key: "project-inside-separate".into(), args: [("count".into(), arg_count)].into() }
}

pub fn project_inside_one(arg_folder: Arg) -> Message {
    Message { key: "project-inside-one".into(), args: [("folder".into(), arg_folder)].into() }
}

pub fn project_inside_all() -> Message {
    Message { key: "project-inside-all".into(), args: [].into() }
}

pub fn project_inside_none() -> Message {
    Message { key: "project-inside-none".into(), args: [].into() }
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

pub fn task_untitled() -> Message {
    Message { key: "task-untitled".into(), args: [].into() }
}

pub fn task_worktree() -> Message {
    Message { key: "task-worktree".into(), args: [].into() }
}

pub fn task_branch() -> Message {
    Message { key: "task-branch".into(), args: [].into() }
}

pub fn task_branch_example() -> Message {
    Message { key: "task-branch-example".into(), args: [].into() }
}

pub fn task_create() -> Message {
    Message { key: "task-create".into(), args: [].into() }
}

pub fn task_creating() -> Message {
    Message { key: "task-creating".into(), args: [].into() }
}

pub fn task_open() -> Message {
    Message { key: "task-open".into(), args: [].into() }
}

pub fn task_title_from_prompt() -> Message {
    Message { key: "task-title-from-prompt".into(), args: [].into() }
}

pub fn task_agent() -> Message {
    Message { key: "task-agent".into(), args: [].into() }
}

pub fn task_agent_none() -> Message {
    Message { key: "task-agent-none".into(), args: [].into() }
}

pub fn task_agent_chat(arg_agent: Arg) -> Message {
    Message { key: "task-agent-chat".into(), args: [("agent".into(), arg_agent)].into() }
}

pub fn task_agent_options() -> Message {
    Message { key: "task-agent-options".into(), args: [].into() }
}

pub fn task_option_usual(arg_value: Arg) -> Message {
    Message { key: "task-option-usual".into(), args: [("value".into(), arg_value)].into() }
}

pub fn task_prompt() -> Message {
    Message { key: "task-prompt".into(), args: [].into() }
}

pub fn task_prompt_example() -> Message {
    Message { key: "task-prompt-example".into(), args: [].into() }
}

pub fn task_details() -> Message {
    Message { key: "task-details".into(), args: [].into() }
}

pub fn task_base() -> Message {
    Message { key: "task-base".into(), args: [].into() }
}

pub fn task_base_example() -> Message {
    Message { key: "task-base-example".into(), args: [].into() }
}

pub fn task_repositories() -> Message {
    Message { key: "task-repositories".into(), args: [].into() }
}

pub fn task_branch_new() -> Message {
    Message { key: "task-branch-new".into(), args: [].into() }
}

pub fn task_branch_used(arg_task: Arg) -> Message {
    Message { key: "task-branch-used".into(), args: [("task".into(), arg_task)].into() }
}

pub fn task_branch_ready(arg_folder: Arg) -> Message {
    Message { key: "task-branch-ready".into(), args: [("folder".into(), arg_folder)].into() }
}

pub fn task_making(arg_task: Arg) -> Message {
    Message { key: "task-making".into(), args: [("task".into(), arg_task)].into() }
}

pub fn task_making_stopped(arg_task: Arg) -> Message {
    Message { key: "task-making-stopped".into(), args: [("task".into(), arg_task)].into() }
}

pub fn task_making_interrupted() -> Message {
    Message { key: "task-making-interrupted".into(), args: [].into() }
}

pub fn task_step_fetch() -> Message {
    Message { key: "task-step-fetch".into(), args: [].into() }
}

pub fn task_step_create() -> Message {
    Message { key: "task-step-create".into(), args: [].into() }
}

pub fn task_step_start(arg_agent: Arg) -> Message {
    Message { key: "task-step-start".into(), args: [("agent".into(), arg_agent)].into() }
}

pub fn task_retry() -> Message {
    Message { key: "task-retry".into(), args: [].into() }
}

pub fn task_skip_worktree() -> Message {
    Message { key: "task-skip-worktree".into(), args: [].into() }
}

pub fn task_skip_start() -> Message {
    Message { key: "task-skip-start".into(), args: [].into() }
}

pub fn task_worktree_incomplete() -> Message {
    Message { key: "task-worktree-incomplete".into(), args: [].into() }
}

pub fn task_worktree_stale() -> Message {
    Message { key: "task-worktree-stale".into(), args: [].into() }
}

pub fn task_menu(arg_task: Arg) -> Message {
    Message { key: "task-menu".into(), args: [("task".into(), arg_task)].into() }
}

pub fn task_rename() -> Message {
    Message { key: "task-rename".into(), args: [].into() }
}

pub fn task_pin() -> Message {
    Message { key: "task-pin".into(), args: [].into() }
}

pub fn task_unpin() -> Message {
    Message { key: "task-unpin".into(), args: [].into() }
}

pub fn task_archive() -> Message {
    Message { key: "task-archive".into(), args: [].into() }
}

pub fn task_restore() -> Message {
    Message { key: "task-restore".into(), args: [].into() }
}

pub fn task_archive_named(arg_task: Arg) -> Message {
    Message { key: "task-archive-named".into(), args: [("task".into(), arg_task)].into() }
}

pub fn task_restore_named(arg_task: Arg) -> Message {
    Message { key: "task-restore-named".into(), args: [("task".into(), arg_task)].into() }
}

pub fn task_running(arg_programs: Arg) -> Message {
    Message { key: "task-running".into(), args: [("programs".into(), arg_programs)].into() }
}

pub fn task_unread() -> Message {
    Message { key: "task-unread".into(), args: [].into() }
}

pub fn task_read() -> Message {
    Message { key: "task-read".into(), args: [].into() }
}

pub fn task_unread_mark() -> Message {
    Message { key: "task-unread-mark".into(), args: [].into() }
}

pub fn task_mute() -> Message {
    Message { key: "task-mute".into(), args: [].into() }
}

pub fn task_unmute() -> Message {
    Message { key: "task-unmute".into(), args: [].into() }
}

pub fn task_muted_mark() -> Message {
    Message { key: "task-muted-mark".into(), args: [].into() }
}

pub fn task_snooze() -> Message {
    Message { key: "task-snooze".into(), args: [].into() }
}

pub fn task_snooze_hour() -> Message {
    Message { key: "task-snooze-hour".into(), args: [].into() }
}

pub fn task_snooze_hours() -> Message {
    Message { key: "task-snooze-hours".into(), args: [].into() }
}

pub fn task_snooze_evening() -> Message {
    Message { key: "task-snooze-evening".into(), args: [].into() }
}

pub fn task_snooze_tomorrow() -> Message {
    Message { key: "task-snooze-tomorrow".into(), args: [].into() }
}

pub fn task_snooze_monday() -> Message {
    Message { key: "task-snooze-monday".into(), args: [].into() }
}

pub fn task_snooze_pick() -> Message {
    Message { key: "task-snooze-pick".into(), args: [].into() }
}

pub fn task_snooze_open() -> Message {
    Message { key: "task-snooze-open".into(), args: [].into() }
}

pub fn task_snooze_title() -> Message {
    Message { key: "task-snooze-title".into(), args: [].into() }
}

pub fn task_snooze_time() -> Message {
    Message { key: "task-snooze-time".into(), args: [].into() }
}

pub fn task_snoozed_until(arg_time: Arg) -> Message {
    Message { key: "task-snoozed-until".into(), args: [("time".into(), arg_time)].into() }
}

pub fn task_snoozed_open() -> Message {
    Message { key: "task-snoozed-open".into(), args: [].into() }
}

pub fn task_wake() -> Message {
    Message { key: "task-wake".into(), args: [].into() }
}

pub fn task_state() -> Message {
    Message { key: "task-state".into(), args: [].into() }
}

pub fn task_state_none() -> Message {
    Message { key: "task-state-none".into(), args: [].into() }
}

pub fn task_state_todo() -> Message {
    Message { key: "task-state-todo".into(), args: [].into() }
}

pub fn task_state_in_progress() -> Message {
    Message { key: "task-state-in-progress".into(), args: [].into() }
}

pub fn task_state_in_review() -> Message {
    Message { key: "task-state-in-review".into(), args: [].into() }
}

pub fn task_state_done() -> Message {
    Message { key: "task-state-done".into(), args: [].into() }
}

pub fn task_note() -> Message {
    Message { key: "task-note".into(), args: [].into() }
}

pub fn task_note_title(arg_task: Arg) -> Message {
    Message { key: "task-note-title".into(), args: [("task".into(), arg_task)].into() }
}

pub fn task_note_label() -> Message {
    Message { key: "task-note-label".into(), args: [].into() }
}

pub fn task_note_submit() -> Message {
    Message { key: "task-note-submit".into(), args: [].into() }
}

pub fn task_note_changed() -> Message {
    Message { key: "task-note-changed".into(), args: [].into() }
}

pub fn task_note_unsaved() -> Message {
    Message { key: "task-note-unsaved".into(), args: [].into() }
}

pub fn task_copy() -> Message {
    Message { key: "task-copy".into(), args: [].into() }
}

pub fn task_copy_path() -> Message {
    Message { key: "task-copy-path".into(), args: [].into() }
}

pub fn task_copy_name() -> Message {
    Message { key: "task-copy-name".into(), args: [].into() }
}

pub fn task_copy_number() -> Message {
    Message { key: "task-copy-number".into(), args: [].into() }
}

pub fn task_stop() -> Message {
    Message { key: "task-stop".into(), args: [].into() }
}

pub fn task_stop_title(arg_count: Arg, arg_task: Arg) -> Message {
    Message { key: "task-stop-title".into(), args: [("count".into(), arg_count), ("task".into(), arg_task)].into() }
}

pub fn task_stop_detail() -> Message {
    Message { key: "task-stop-detail".into(), args: [].into() }
}

pub fn task_stop_submit() -> Message {
    Message { key: "task-stop-submit".into(), args: [].into() }
}

pub fn undo_archive(arg_count: Arg) -> Message {
    Message { key: "undo-archive".into(), args: [("count".into(), arg_count)].into() }
}

pub fn undo_restore(arg_count: Arg) -> Message {
    Message { key: "undo-restore".into(), args: [("count".into(), arg_count)].into() }
}

pub fn undo_pin(arg_count: Arg) -> Message {
    Message { key: "undo-pin".into(), args: [("count".into(), arg_count)].into() }
}

pub fn undo_unpin(arg_count: Arg) -> Message {
    Message { key: "undo-unpin".into(), args: [("count".into(), arg_count)].into() }
}

pub fn undo_move(arg_count: Arg) -> Message {
    Message { key: "undo-move".into(), args: [("count".into(), arg_count)].into() }
}

pub fn undo_snooze(arg_count: Arg) -> Message {
    Message { key: "undo-snooze".into(), args: [("count".into(), arg_count)].into() }
}

pub fn undo_state(arg_count: Arg) -> Message {
    Message { key: "undo-state".into(), args: [("count".into(), arg_count)].into() }
}

pub fn undo_parent(arg_count: Arg) -> Message {
    Message { key: "undo-parent".into(), args: [("count".into(), arg_count)].into() }
}

pub fn undo_running(arg_programs: Arg) -> Message {
    Message { key: "undo-running".into(), args: [("programs".into(), arg_programs)].into() }
}

pub fn undo_submit() -> Message {
    Message { key: "undo-submit".into(), args: [].into() }
}

pub fn task_move_out() -> Message {
    Message { key: "task-move-out".into(), args: [].into() }
}

pub fn task_move_out_title(arg_task: Arg) -> Message {
    Message { key: "task-move-out-title".into(), args: [("task".into(), arg_task)].into() }
}

pub fn task_move_out_detail() -> Message {
    Message { key: "task-move-out-detail".into(), args: [].into() }
}

pub fn task_move_out_submit() -> Message {
    Message { key: "task-move-out-submit".into(), args: [].into() }
}

pub fn task_promote() -> Message {
    Message { key: "task-promote".into(), args: [].into() }
}

pub fn task_remove() -> Message {
    Message { key: "task-remove".into(), args: [].into() }
}

pub fn task_remove_title(arg_count: Arg, arg_task: Arg) -> Message {
    Message { key: "task-remove-title".into(), args: [("count".into(), arg_count), ("task".into(), arg_task)].into() }
}

pub fn task_remove_detail() -> Message {
    Message { key: "task-remove-detail".into(), args: [].into() }
}

pub fn task_remove_worktree() -> Message {
    Message { key: "task-remove-worktree".into(), args: [].into() }
}

pub fn task_remove_unsaved(arg_count: Arg) -> Message {
    Message { key: "task-remove-unsaved".into(), args: [("count".into(), arg_count)].into() }
}

pub fn task_remove_worktree_detail() -> Message {
    Message { key: "task-remove-worktree-detail".into(), args: [].into() }
}

pub fn task_remove_submit() -> Message {
    Message { key: "task-remove-submit".into(), args: [].into() }
}

pub fn task_removing() -> Message {
    Message { key: "task-removing".into(), args: [].into() }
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

pub fn welcome_title() -> Message {
    Message { key: "welcome-title".into(), args: [].into() }
}

pub fn welcome_done() -> Message {
    Message { key: "welcome-done".into(), args: [].into() }
}

pub fn welcome_project() -> Message {
    Message { key: "welcome-project".into(), args: [].into() }
}

pub fn welcome_project_detail() -> Message {
    Message { key: "welcome-project-detail".into(), args: [].into() }
}

pub fn welcome_project_choose() -> Message {
    Message { key: "welcome-project-choose".into(), args: [].into() }
}

pub fn welcome_agent() -> Message {
    Message { key: "welcome-agent".into(), args: [].into() }
}

pub fn welcome_agent_detail() -> Message {
    Message { key: "welcome-agent-detail".into(), args: [].into() }
}

pub fn welcome_task() -> Message {
    Message { key: "welcome-task".into(), args: [].into() }
}

pub fn welcome_skip() -> Message {
    Message { key: "welcome-skip".into(), args: [].into() }
}

pub fn quick_title() -> Message {
    Message { key: "quick-title".into(), args: [].into() }
}

pub fn quick_add_title() -> Message {
    Message { key: "quick-add-title".into(), args: [].into() }
}

pub fn quick_edit_title() -> Message {
    Message { key: "quick-edit-title".into(), args: [].into() }
}

pub fn quick_name() -> Message {
    Message { key: "quick-name".into(), args: [].into() }
}

pub fn quick_name_example() -> Message {
    Message { key: "quick-name-example".into(), args: [].into() }
}

pub fn quick_taken() -> Message {
    Message { key: "quick-taken".into(), args: [].into() }
}

pub fn quick_run() -> Message {
    Message { key: "quick-run".into(), args: [].into() }
}

pub fn quick_run_example() -> Message {
    Message { key: "quick-run-example".into(), args: [].into() }
}

pub fn quick_prompt() -> Message {
    Message { key: "quick-prompt".into(), args: [].into() }
}

pub fn quick_prompt_example() -> Message {
    Message { key: "quick-prompt-example".into(), args: [].into() }
}

pub fn quick_to() -> Message {
    Message { key: "quick-to".into(), args: [].into() }
}

pub fn quick_to_tab() -> Message {
    Message { key: "quick-to-tab".into(), args: [].into() }
}

pub fn quick_to_insert() -> Message {
    Message { key: "quick-to-insert".into(), args: [].into() }
}

pub fn quick_to_prompt(arg_title: Arg) -> Message {
    Message { key: "quick-to-prompt".into(), args: [("title".into(), arg_title)].into() }
}

pub fn quick_save() -> Message {
    Message { key: "quick-save".into(), args: [].into() }
}

pub fn quick_allow_title(arg_name: Arg) -> Message {
    Message { key: "quick-allow-title".into(), args: [("name".into(), arg_name)].into() }
}

pub fn quick_allow_detail() -> Message {
    Message { key: "quick-allow-detail".into(), args: [].into() }
}

pub fn quick_allow_more() -> Message {
    Message { key: "quick-allow-more".into(), args: [].into() }
}

pub fn quick_allow_submit() -> Message {
    Message { key: "quick-allow-submit".into(), args: [].into() }
}

pub fn palette_search() -> Message {
    Message { key: "palette-search".into(), args: [].into() }
}

pub fn palette_none() -> Message {
    Message { key: "palette-none".into(), args: [].into() }
}

pub fn palette_back() -> Message {
    Message { key: "palette-back".into(), args: [].into() }
}

pub fn palette_tasks() -> Message {
    Message { key: "palette-tasks".into(), args: [].into() }
}

pub fn palette_tabs() -> Message {
    Message { key: "palette-tabs".into(), args: [].into() }
}

pub fn palette_projects() -> Message {
    Message { key: "palette-projects".into(), args: [].into() }
}

pub fn palette_operations() -> Message {
    Message { key: "palette-operations".into(), args: [].into() }
}

pub fn palette_settings() -> Message {
    Message { key: "palette-settings".into(), args: [].into() }
}

pub fn palette_theme() -> Message {
    Message { key: "palette-theme".into(), args: [].into() }
}

pub fn palette_more(arg_count: Arg) -> Message {
    Message { key: "palette-more".into(), args: [("count".into(), arg_count)].into() }
}

pub fn palette_page_open(arg_text: Arg) -> Message {
    Message { key: "palette-page-open".into(), args: [("text".into(), arg_text)].into() }
}

pub fn palette_task_new(arg_title: Arg) -> Message {
    Message { key: "palette-task-new".into(), args: [("title".into(), arg_title)].into() }
}

pub fn tab_new() -> Message {
    Message { key: "tab-new".into(), args: [].into() }
}

pub fn tab_new_other() -> Message {
    Message { key: "tab-new-other".into(), args: [].into() }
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

pub fn notice_place(arg_project: Arg, arg_task: Arg) -> Message {
    Message { key: "notice-place".into(), args: [("project".into(), arg_project), ("task".into(), arg_task)].into() }
}

pub fn notice_open() -> Message {
    Message { key: "notice-open".into(), args: [].into() }
}

pub fn tab_working() -> Message {
    Message { key: "tab-working".into(), args: [].into() }
}

pub fn tab_blocked() -> Message {
    Message { key: "tab-blocked".into(), args: [].into() }
}

pub fn tab_done() -> Message {
    Message { key: "tab-done".into(), args: [].into() }
}

pub fn tab_error() -> Message {
    Message { key: "tab-error".into(), args: [].into() }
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

pub fn save_title(arg_file: Arg) -> Message {
    Message { key: "save-title".into(), args: [("file".into(), arg_file)].into() }
}

pub fn save_title_many(arg_count: Arg) -> Message {
    Message { key: "save-title-many".into(), args: [("count".into(), arg_count)].into() }
}

pub fn save_detail() -> Message {
    Message { key: "save-detail".into(), args: [].into() }
}

pub fn save_discard() -> Message {
    Message { key: "save-discard".into(), args: [].into() }
}

pub fn save_failed() -> Message {
    Message { key: "save-failed".into(), args: [].into() }
}

pub fn tab_none() -> Message {
    Message { key: "tab-none".into(), args: [].into() }
}

pub fn chat_asks_permission(arg_number: Arg, arg_what: Arg) -> Message {
    Message { key: "chat-asks-permission".into(), args: [("number".into(), arg_number), ("what".into(), arg_what)].into() }
}

pub fn chat_asks_question(arg_number: Arg, arg_what: Arg) -> Message {
    Message { key: "chat-asks-question".into(), args: [("number".into(), arg_number), ("what".into(), arg_what)].into() }
}

pub fn chat_failed(arg_detail: Arg) -> Message {
    Message { key: "chat-failed".into(), args: [("detail".into(), arg_detail)].into() }
}

pub fn chat_new() -> Message {
    Message { key: "chat-new".into(), args: [].into() }
}

pub fn tab_chat(arg_number: Arg) -> Message {
    Message { key: "tab-chat".into(), args: [("number".into(), arg_number)].into() }
}

pub fn chat_missing() -> Message {
    Message { key: "chat-missing".into(), args: [].into() }
}

pub fn chat_welcome(arg_agent: Arg) -> Message {
    Message { key: "chat-welcome".into(), args: [("agent".into(), arg_agent)].into() }
}

pub fn chat_past() -> Message {
    Message { key: "chat-past".into(), args: [].into() }
}

pub fn chat_timeline() -> Message {
    Message { key: "chat-timeline".into(), args: [].into() }
}

pub fn chat_copy() -> Message {
    Message { key: "chat-copy".into(), args: [].into() }
}

pub fn chat_copy_reply() -> Message {
    Message { key: "chat-copy-reply".into(), args: [].into() }
}

pub fn chat_copy_said() -> Message {
    Message { key: "chat-copy-said".into(), args: [].into() }
}

pub fn chat_copy_chosen() -> Message {
    Message { key: "chat-copy-chosen".into(), args: [].into() }
}

pub fn chat_said_menu() -> Message {
    Message { key: "chat-said-menu".into(), args: [].into() }
}

pub fn chat_link_open() -> Message {
    Message { key: "chat-link-open".into(), args: [].into() }
}

pub fn chat_find() -> Message {
    Message { key: "chat-find".into(), args: [].into() }
}

pub fn chat_to_end() -> Message {
    Message { key: "chat-to-end".into(), args: [].into() }
}

pub fn chat_to_end_new() -> Message {
    Message { key: "chat-to-end-new".into(), args: [].into() }
}

pub fn chat_context() -> Message {
    Message { key: "chat-context".into(), args: [].into() }
}

pub fn chat_context_used(arg_percent: Arg, arg_size: Arg, arg_used: Arg) -> Message {
    Message { key: "chat-context-used".into(), args: [("percent".into(), arg_percent), ("size".into(), arg_size), ("used".into(), arg_used)].into() }
}

pub fn chat_context_cost(arg_cost: Arg) -> Message {
    Message { key: "chat-context-cost".into(), args: [("cost".into(), arg_cost)].into() }
}

pub fn picture_label() -> Message {
    Message { key: "picture-label".into(), args: [].into() }
}

pub fn picture_place(arg_count: Arg, arg_index: Arg) -> Message {
    Message { key: "picture-place".into(), args: [("count".into(), arg_count), ("index".into(), arg_index)].into() }
}

pub fn chat_input() -> Message {
    Message { key: "chat-input".into(), args: [].into() }
}

pub fn chat_input_example() -> Message {
    Message { key: "chat-input-example".into(), args: [].into() }
}

pub fn chat_attach() -> Message {
    Message { key: "chat-attach".into(), args: [].into() }
}

pub fn chat_attach_files() -> Message {
    Message { key: "chat-attach-files".into(), args: [].into() }
}

pub fn chat_attach_secret() -> Message {
    Message { key: "chat-attach-secret".into(), args: [].into() }
}

pub fn chat_attaching() -> Message {
    Message { key: "chat-attaching".into(), args: [].into() }
}

pub fn chat_excerpt_note() -> Message {
    Message { key: "chat-excerpt-note".into(), args: [].into() }
}

pub fn chat_excerpt_note_example() -> Message {
    Message { key: "chat-excerpt-note-example".into(), args: [].into() }
}

pub fn chat_excerpt_save() -> Message {
    Message { key: "chat-excerpt-save".into(), args: [].into() }
}

pub fn chat_attachments() -> Message {
    Message { key: "chat-attachments".into(), args: [].into() }
}

pub fn chat_detach(arg_name: Arg) -> Message {
    Message { key: "chat-detach".into(), args: [("name".into(), arg_name)].into() }
}

pub fn chat_draft() -> Message {
    Message { key: "chat-draft".into(), args: [].into() }
}

pub fn chat_drop() -> Message {
    Message { key: "chat-drop".into(), args: [].into() }
}

pub fn chat_mention_text(arg_chat: Arg, arg_title: Arg) -> Message {
    Message { key: "chat-mention-text".into(), args: [("chat".into(), arg_chat), ("title".into(), arg_title)].into() }
}

pub fn chat_pasted(arg_count: Arg) -> Message {
    Message { key: "chat-pasted".into(), args: [("count".into(), arg_count)].into() }
}

pub fn chat_again() -> Message {
    Message { key: "chat-again".into(), args: [].into() }
}

pub fn chat_again_detail() -> Message {
    Message { key: "chat-again-detail".into(), args: [].into() }
}

pub fn chat_quote() -> Message {
    Message { key: "chat-quote".into(), args: [].into() }
}

pub fn chat_quote_terminal(arg_tab: Arg) -> Message {
    Message { key: "chat-quote-terminal".into(), args: [("tab".into(), arg_tab)].into() }
}

pub fn chat_shelve() -> Message {
    Message { key: "chat-shelve".into(), args: [].into() }
}

pub fn chat_shelf() -> Message {
    Message { key: "chat-shelf".into(), args: [].into() }
}

pub fn chat_suggestion() -> Message {
    Message { key: "chat-suggestion".into(), args: [].into() }
}

pub fn chat_many() -> Message {
    Message { key: "chat-many".into(), args: [].into() }
}

pub fn chat_many_title() -> Message {
    Message { key: "chat-many-title".into(), args: [].into() }
}

pub fn chat_many_detail() -> Message {
    Message { key: "chat-many-detail".into(), args: [].into() }
}

pub fn chat_many_submit() -> Message {
    Message { key: "chat-many-submit".into(), args: [].into() }
}

pub fn chat_many_task(arg_agent: Arg, arg_title: Arg) -> Message {
    Message { key: "chat-many-task".into(), args: [("agent".into(), arg_agent), ("title".into(), arg_title)].into() }
}

pub fn chat_branch(arg_branch: Arg) -> Message {
    Message { key: "chat-branch".into(), args: [("branch".into(), arg_branch)].into() }
}

pub fn chat_secret_title() -> Message {
    Message { key: "chat-secret-title".into(), args: [].into() }
}

pub fn chat_secret_detail() -> Message {
    Message { key: "chat-secret-detail".into(), args: [].into() }
}

pub fn chat_secret_name() -> Message {
    Message { key: "chat-secret-name".into(), args: [].into() }
}

pub fn chat_secret_value() -> Message {
    Message { key: "chat-secret-value".into(), args: [].into() }
}

pub fn chat_secret_submit() -> Message {
    Message { key: "chat-secret-submit".into(), args: [].into() }
}

pub fn chat_secret_guarded(arg_names: Arg) -> Message {
    Message { key: "chat-secret-guarded".into(), args: [("names".into(), arg_names)].into() }
}

pub fn chat_secret_plain() -> Message {
    Message { key: "chat-secret-plain".into(), args: [].into() }
}

pub fn chat_secret_ask(arg_name: Arg) -> Message {
    Message { key: "chat-secret-ask".into(), args: [("name".into(), arg_name)].into() }
}

pub fn chat_secret_give() -> Message {
    Message { key: "chat-secret-give".into(), args: [].into() }
}

pub fn chat_secret_refuse() -> Message {
    Message { key: "chat-secret-refuse".into(), args: [].into() }
}

pub fn chat_secret_text(arg_name: Arg, arg_path: Arg) -> Message {
    Message { key: "chat-secret-text".into(), args: [("name".into(), arg_name), ("path".into(), arg_path)].into() }
}

pub fn chat_suggest_commands() -> Message {
    Message { key: "chat-suggest-commands".into(), args: [].into() }
}

pub fn chat_suggest_files() -> Message {
    Message { key: "chat-suggest-files".into(), args: [].into() }
}

pub fn chat_agent() -> Message {
    Message { key: "chat-agent".into(), args: [].into() }
}

pub fn chat_mode() -> Message {
    Message { key: "chat-mode".into(), args: [].into() }
}

pub fn chat_send() -> Message {
    Message { key: "chat-send".into(), args: [].into() }
}

pub fn chat_send_later() -> Message {
    Message { key: "chat-send-later".into(), args: [].into() }
}

pub fn chat_stop() -> Message {
    Message { key: "chat-stop".into(), args: [].into() }
}

pub fn chat_stop_force() -> Message {
    Message { key: "chat-stop-force".into(), args: [].into() }
}

pub fn chat_queue() -> Message {
    Message { key: "chat-queue".into(), args: [].into() }
}

pub fn chat_queue_back() -> Message {
    Message { key: "chat-queue-back".into(), args: [].into() }
}

pub fn chat_queue_resume() -> Message {
    Message { key: "chat-queue-resume".into(), args: [].into() }
}

pub fn chat_queue_now() -> Message {
    Message { key: "chat-queue-now".into(), args: [].into() }
}

pub fn chat_queue_edit() -> Message {
    Message { key: "chat-queue-edit".into(), args: [].into() }
}

pub fn chat_queue_save() -> Message {
    Message { key: "chat-queue-save".into(), args: [].into() }
}

pub fn chat_queue_cancel() -> Message {
    Message { key: "chat-queue-cancel".into(), args: [].into() }
}

pub fn chat_queue_remove() -> Message {
    Message { key: "chat-queue-remove".into(), args: [].into() }
}

pub fn chat_queue_move() -> Message {
    Message { key: "chat-queue-move".into(), args: [].into() }
}

pub fn chat_queue_text() -> Message {
    Message { key: "chat-queue-text".into(), args: [].into() }
}

pub fn chat_send_now() -> Message {
    Message { key: "chat-send-now".into(), args: [].into() }
}

pub fn chat_send_instead() -> Message {
    Message { key: "chat-send-instead".into(), args: [].into() }
}

pub fn chat_instead_example() -> Message {
    Message { key: "chat-instead-example".into(), args: [].into() }
}

pub fn chat_continue() -> Message {
    Message { key: "chat-continue".into(), args: [].into() }
}

pub fn chat_fork() -> Message {
    Message { key: "chat-fork".into(), args: [].into() }
}

pub fn chat_origin() -> Message {
    Message { key: "chat-origin".into(), args: [].into() }
}

pub fn chat_origin_open() -> Message {
    Message { key: "chat-origin-open".into(), args: [].into() }
}

pub fn chat_origin_handed() -> Message {
    Message { key: "chat-origin-handed".into(), args: [].into() }
}

pub fn chat_origin_bring() -> Message {
    Message { key: "chat-origin-bring".into(), args: [].into() }
}

pub fn chat_origin_briefing() -> Message {
    Message { key: "chat-origin-briefing".into(), args: [].into() }
}

pub fn chat_switch() -> Message {
    Message { key: "chat-switch".into(), args: [].into() }
}

pub fn chat_hand() -> Message {
    Message { key: "chat-hand".into(), args: [].into() }
}

pub fn chat_next(arg_agent: Arg) -> Message {
    Message { key: "chat-next".into(), args: [("agent".into(), arg_agent)].into() }
}

pub fn chat_next_cancel() -> Message {
    Message { key: "chat-next-cancel".into(), args: [].into() }
}

pub fn chat_note_switched(arg_agent: Arg) -> Message {
    Message { key: "chat-note-switched".into(), args: [("agent".into(), arg_agent)].into() }
}

pub fn chat_brief(arg_chat: Arg) -> Message {
    Message { key: "chat-brief".into(), args: [("chat".into(), arg_chat)].into() }
}

pub fn chat_more() -> Message {
    Message { key: "chat-more".into(), args: [].into() }
}

pub fn chat_compact() -> Message {
    Message { key: "chat-compact".into(), args: [].into() }
}

pub fn chat_restart() -> Message {
    Message { key: "chat-restart".into(), args: [].into() }
}

pub fn chat_clear() -> Message {
    Message { key: "chat-clear".into(), args: [].into() }
}

pub fn chat_remove() -> Message {
    Message { key: "chat-remove".into(), args: [].into() }
}

pub fn chat_remove_title(arg_title: Arg) -> Message {
    Message { key: "chat-remove-title".into(), args: [("title".into(), arg_title)].into() }
}

pub fn chat_remove_detail() -> Message {
    Message { key: "chat-remove-detail".into(), args: [].into() }
}

pub fn chat_remove_submit() -> Message {
    Message { key: "chat-remove-submit".into(), args: [].into() }
}

pub fn chat_compacting() -> Message {
    Message { key: "chat-compacting".into(), args: [].into() }
}

pub fn chat_compacted() -> Message {
    Message { key: "chat-compacted".into(), args: [].into() }
}

pub fn chat_compacted_size(arg_after: Arg, arg_before: Arg) -> Message {
    Message { key: "chat-compacted-size".into(), args: [("after".into(), arg_after), ("before".into(), arg_before)].into() }
}

pub fn chat_compact_failed() -> Message {
    Message { key: "chat-compact-failed".into(), args: [].into() }
}

pub fn chat_compact_cancelled() -> Message {
    Message { key: "chat-compact-cancelled".into(), args: [].into() }
}

pub fn settings_chat_follow_up() -> Message {
    Message { key: "settings-chat-follow-up".into(), args: [].into() }
}

pub fn settings_chat_follow_up_detail() -> Message {
    Message { key: "settings-chat-follow-up-detail".into(), args: [].into() }
}

pub fn settings_chat_follow_up_queue() -> Message {
    Message { key: "settings-chat-follow-up-queue".into(), args: [].into() }
}

pub fn settings_chat_follow_up_steer() -> Message {
    Message { key: "settings-chat-follow-up-steer".into(), args: [].into() }
}

pub fn settings_chat_after_limit() -> Message {
    Message { key: "settings-chat-after-limit".into(), args: [].into() }
}

pub fn settings_chat_after_restart() -> Message {
    Message { key: "settings-chat-after-restart".into(), args: [].into() }
}

pub fn settings_chat_suggest() -> Message {
    Message { key: "settings-chat-suggest".into(), args: [].into() }
}

pub fn settings_chat_suggest_detail() -> Message {
    Message { key: "settings-chat-suggest-detail".into(), args: [].into() }
}

pub fn chat_queue_merge() -> Message {
    Message { key: "chat-queue-merge".into(), args: [].into() }
}

pub fn chat_side() -> Message {
    Message { key: "chat-side".into(), args: [].into() }
}

pub fn chat_origin_side() -> Message {
    Message { key: "chat-origin-side".into(), args: [].into() }
}

pub fn chat_background() -> Message {
    Message { key: "chat-background".into(), args: [].into() }
}

pub fn chat_end_quota() -> Message {
    Message { key: "chat-end-quota".into(), args: [].into() }
}

pub fn chat_quota() -> Message {
    Message { key: "chat-quota".into(), args: [].into() }
}

pub fn chat_quota_resets(arg_time: Arg) -> Message {
    Message { key: "chat-quota-resets".into(), args: [("time".into(), arg_time)].into() }
}

pub fn chat_quota_wait() -> Message {
    Message { key: "chat-quota-wait".into(), args: [].into() }
}

pub fn chat_quota_waiting(arg_time: Arg) -> Message {
    Message { key: "chat-quota-waiting".into(), args: [("time".into(), arg_time)].into() }
}

pub fn chat_quota_cancel() -> Message {
    Message { key: "chat-quota-cancel".into(), args: [].into() }
}

pub fn chat_note_unrecorded() -> Message {
    Message { key: "chat-note-unrecorded".into(), args: [].into() }
}

pub fn chat_changed(arg_added: Arg, arg_count: Arg, arg_deleted: Arg) -> Message {
    Message { key: "chat-changed".into(), args: [("added".into(), arg_added), ("count".into(), arg_count), ("deleted".into(), arg_deleted)].into() }
}

pub fn chat_rewind() -> Message {
    Message { key: "chat-rewind".into(), args: [].into() }
}

pub fn chat_rewound(arg_count: Arg) -> Message {
    Message { key: "chat-rewound".into(), args: [("count".into(), arg_count)].into() }
}

pub fn chat_undo() -> Message {
    Message { key: "chat-undo".into(), args: [].into() }
}

pub fn chat_rewind_title() -> Message {
    Message { key: "chat-rewind-title".into(), args: [].into() }
}

pub fn chat_undo_title() -> Message {
    Message { key: "chat-undo-title".into(), args: [].into() }
}

pub fn chat_rewind_detail() -> Message {
    Message { key: "chat-rewind-detail".into(), args: [].into() }
}

pub fn chat_rewind_submit() -> Message {
    Message { key: "chat-rewind-submit".into(), args: [].into() }
}

pub fn chat_rewind_files() -> Message {
    Message { key: "chat-rewind-files".into(), args: [].into() }
}

pub fn chat_rewind_none() -> Message {
    Message { key: "chat-rewind-none".into(), args: [].into() }
}

pub fn chat_rewind_unrecorded() -> Message {
    Message { key: "chat-rewind-unrecorded".into(), args: [].into() }
}

pub fn chat_rewind_committed() -> Message {
    Message { key: "chat-rewind-committed".into(), args: [].into() }
}

pub fn chat_rewind_outside() -> Message {
    Message { key: "chat-rewind-outside".into(), args: [].into() }
}

pub fn chat_rewind_left(arg_files: Arg) -> Message {
    Message { key: "chat-rewind-left".into(), args: [("files".into(), arg_files)].into() }
}

pub fn chat_rewind_how_added() -> Message {
    Message { key: "chat-rewind-how-added".into(), args: [].into() }
}

pub fn chat_rewind_how_changed() -> Message {
    Message { key: "chat-rewind-how-changed".into(), args: [].into() }
}

pub fn chat_rewind_how_deleted() -> Message {
    Message { key: "chat-rewind-how-deleted".into(), args: [].into() }
}

pub fn chat_rewind_unsaved(arg_files: Arg) -> Message {
    Message { key: "chat-rewind-unsaved".into(), args: [("files".into(), arg_files)].into() }
}

pub fn diff_scope_trees() -> Message {
    Message { key: "diff-scope-trees".into(), args: [].into() }
}

pub fn chat_note_cleared() -> Message {
    Message { key: "chat-note-cleared".into(), args: [].into() }
}

pub fn chat_starting() -> Message {
    Message { key: "chat-starting".into(), args: [].into() }
}

pub fn chat_stopping() -> Message {
    Message { key: "chat-stopping".into(), args: [].into() }
}

pub fn chat_took(arg_minutes: Arg, arg_seconds: Arg) -> Message {
    Message { key: "chat-took".into(), args: [("minutes".into(), arg_minutes), ("seconds".into(), arg_seconds)].into() }
}

pub fn chat_work(arg_count: Arg) -> Message {
    Message { key: "chat-work".into(), args: [("count".into(), arg_count)].into() }
}

pub fn chat_thought() -> Message {
    Message { key: "chat-thought".into(), args: [].into() }
}

pub fn chat_work_execute() -> Message {
    Message { key: "chat-work-execute".into(), args: [].into() }
}

pub fn chat_work_edit() -> Message {
    Message { key: "chat-work-edit".into(), args: [].into() }
}

pub fn chat_work_read() -> Message {
    Message { key: "chat-work-read".into(), args: [].into() }
}

pub fn chat_work_search() -> Message {
    Message { key: "chat-work-search".into(), args: [].into() }
}

pub fn chat_work_agent() -> Message {
    Message { key: "chat-work-agent".into(), args: [].into() }
}

pub fn chat_work_other() -> Message {
    Message { key: "chat-work-other".into(), args: [].into() }
}

pub fn chat_subagent() -> Message {
    Message { key: "chat-subagent".into(), args: [].into() }
}

pub fn chat_subagent_line(arg_number: Arg, arg_title: Arg) -> Message {
    Message { key: "chat-subagent-line".into(), args: [("number".into(), arg_number), ("title".into(), arg_title)].into() }
}

pub fn chat_subagents() -> Message {
    Message { key: "chat-subagents".into(), args: [].into() }
}

pub fn chat_subagent_stop(arg_title: Arg) -> Message {
    Message { key: "chat-subagent-stop".into(), args: [("title".into(), arg_title)].into() }
}

pub fn chat_subagent_back() -> Message {
    Message { key: "chat-subagent-back".into(), args: [].into() }
}

pub fn chat_subagent_done() -> Message {
    Message { key: "chat-subagent-done".into(), args: [].into() }
}

pub fn chat_plan(arg_count: Arg, arg_done: Arg) -> Message {
    Message { key: "chat-plan".into(), args: [("count".into(), arg_count), ("done".into(), arg_done)].into() }
}

pub fn chat_tool_failed() -> Message {
    Message { key: "chat-tool-failed".into(), args: [].into() }
}

pub fn chat_tool_cancelled() -> Message {
    Message { key: "chat-tool-cancelled".into(), args: [].into() }
}

pub fn chat_content_other(arg_kind: Arg) -> Message {
    Message { key: "chat-content-other".into(), args: [("kind".into(), arg_kind)].into() }
}

pub fn chat_open_file() -> Message {
    Message { key: "chat-open-file".into(), args: [].into() }
}

pub fn chat_permission_title() -> Message {
    Message { key: "chat-permission-title".into(), args: [].into() }
}

pub fn chat_permission_plan() -> Message {
    Message { key: "chat-permission-plan".into(), args: [].into() }
}

pub fn chat_permission_waiting() -> Message {
    Message { key: "chat-permission-waiting".into(), args: [].into() }
}

pub fn chat_permission_none() -> Message {
    Message { key: "chat-permission-none".into(), args: [].into() }
}

pub fn chat_permission_allowed(arg_choice: Arg) -> Message {
    Message { key: "chat-permission-allowed".into(), args: [("choice".into(), arg_choice)].into() }
}

pub fn chat_permission_rejected(arg_choice: Arg) -> Message {
    Message { key: "chat-permission-rejected".into(), args: [("choice".into(), arg_choice)].into() }
}

pub fn chat_allow_once() -> Message {
    Message { key: "chat-allow-once".into(), args: [].into() }
}

pub fn chat_allow_always() -> Message {
    Message { key: "chat-allow-always".into(), args: [].into() }
}

pub fn chat_reject_once() -> Message {
    Message { key: "chat-reject-once".into(), args: [].into() }
}

pub fn chat_reject_always() -> Message {
    Message { key: "chat-reject-always".into(), args: [].into() }
}

pub fn chat_ask_more(arg_count: Arg) -> Message {
    Message { key: "chat-ask-more".into(), args: [("count".into(), arg_count)].into() }
}

pub fn chat_question_submit() -> Message {
    Message { key: "chat-question-submit".into(), args: [].into() }
}

pub fn chat_question_skip() -> Message {
    Message { key: "chat-question-skip".into(), args: [].into() }
}

pub fn chat_question_skipped() -> Message {
    Message { key: "chat-question-skipped".into(), args: [].into() }
}

pub fn chat_end_stopped() -> Message {
    Message { key: "chat-end-stopped".into(), args: [].into() }
}

pub fn chat_end_limit() -> Message {
    Message { key: "chat-end-limit".into(), args: [].into() }
}

pub fn chat_end_refused() -> Message {
    Message { key: "chat-end-refused".into(), args: [].into() }
}

pub fn chat_end_failed() -> Message {
    Message { key: "chat-end-failed".into(), args: [].into() }
}

pub fn chat_end_closed() -> Message {
    Message { key: "chat-end-closed".into(), args: [].into() }
}

pub fn chat_continue_prompt() -> Message {
    Message { key: "chat-continue-prompt".into(), args: [].into() }
}

pub fn chat_note_fresh() -> Message {
    Message { key: "chat-note-fresh".into(), args: [].into() }
}

pub fn chat_note_unset(arg_name: Arg, arg_value: Arg) -> Message {
    Message { key: "chat-note-unset".into(), args: [("name".into(), arg_name), ("value".into(), arg_value)].into() }
}

pub fn chat_note_no_images() -> Message {
    Message { key: "chat-note-no-images".into(), args: [].into() }
}

pub fn chat_note_lost() -> Message {
    Message { key: "chat-note-lost".into(), args: [].into() }
}

pub fn chat_setup_title(arg_agent: Arg) -> Message {
    Message { key: "chat-setup-title".into(), args: [("agent".into(), arg_agent)].into() }
}

pub fn chat_setup_submit() -> Message {
    Message { key: "chat-setup-submit".into(), args: [].into() }
}

pub fn chat_setup_busy() -> Message {
    Message { key: "chat-setup-busy".into(), args: [].into() }
}

pub fn chat_auth_title(arg_agent: Arg) -> Message {
    Message { key: "chat-auth-title".into(), args: [("agent".into(), arg_agent)].into() }
}

pub fn chat_auth_detail(arg_agent: Arg) -> Message {
    Message { key: "chat-auth-detail".into(), args: [("agent".into(), arg_agent)].into() }
}

pub fn chat_version_title(arg_agent: Arg) -> Message {
    Message { key: "chat-version-title".into(), args: [("agent".into(), arg_agent)].into() }
}

pub fn chat_problem_title(arg_agent: Arg) -> Message {
    Message { key: "chat-problem-title".into(), args: [("agent".into(), arg_agent)].into() }
}

pub fn chat_retry() -> Message {
    Message { key: "chat-retry".into(), args: [].into() }
}

pub fn page_missing(arg_page: Arg) -> Message {
    Message { key: "page-missing".into(), args: [("page".into(), arg_page)].into() }
}

pub fn browser_title() -> Message {
    Message { key: "browser-title".into(), args: [].into() }
}

pub fn menu_browser_new() -> Message {
    Message { key: "menu-browser-new".into(), args: [].into() }
}

pub fn menu_browser_split() -> Message {
    Message { key: "menu-browser-split".into(), args: [].into() }
}

pub fn menu_page_address() -> Message {
    Message { key: "menu-page-address".into(), args: [].into() }
}

pub fn browser_back() -> Message {
    Message { key: "browser-back".into(), args: [].into() }
}

pub fn browser_forward() -> Message {
    Message { key: "browser-forward".into(), args: [].into() }
}

pub fn browser_reload() -> Message {
    Message { key: "browser-reload".into(), args: [].into() }
}

pub fn browser_stop() -> Message {
    Message { key: "browser-stop".into(), args: [].into() }
}

pub fn browser_address() -> Message {
    Message { key: "browser-address".into(), args: [].into() }
}

pub fn browser_address_example() -> Message {
    Message { key: "browser-address-example".into(), args: [].into() }
}

pub fn browser_problem_address() -> Message {
    Message { key: "browser-problem-address".into(), args: [].into() }
}

pub fn browser_problem_unknown() -> Message {
    Message { key: "browser-problem-unknown".into(), args: [].into() }
}

pub fn browser_problem_refused() -> Message {
    Message { key: "browser-problem-refused".into(), args: [].into() }
}

pub fn browser_problem_offline() -> Message {
    Message { key: "browser-problem-offline".into(), args: [].into() }
}

pub fn browser_problem_timeout() -> Message {
    Message { key: "browser-problem-timeout".into(), args: [].into() }
}

pub fn browser_problem_certificate() -> Message {
    Message { key: "browser-problem-certificate".into(), args: [].into() }
}

pub fn browser_problem_crashed() -> Message {
    Message { key: "browser-problem-crashed".into(), args: [].into() }
}

pub fn browser_problem_failed() -> Message {
    Message { key: "browser-problem-failed".into(), args: [].into() }
}

pub fn browser_asking(arg_site: Arg) -> Message {
    Message { key: "browser-asking".into(), args: [("site".into(), arg_site)].into() }
}

pub fn browser_asking_ok() -> Message {
    Message { key: "browser-asking-ok".into(), args: [].into() }
}

pub fn browser_downloaded() -> Message {
    Message { key: "browser-downloaded".into(), args: [].into() }
}

pub fn browser_download_failed() -> Message {
    Message { key: "browser-download-failed".into(), args: [].into() }
}

pub fn browser_suggestions() -> Message {
    Message { key: "browser-suggestions".into(), args: [].into() }
}

pub fn start_servers() -> Message {
    Message { key: "start-servers".into(), args: [].into() }
}

pub fn start_frequent() -> Message {
    Message { key: "start-frequent".into(), args: [].into() }
}

pub fn history_open() -> Message {
    Message { key: "history-open".into(), args: [].into() }
}

pub fn history_search() -> Message {
    Message { key: "history-search".into(), args: [].into() }
}

pub fn history_none() -> Message {
    Message { key: "history-none".into(), args: [].into() }
}

pub fn history_forget() -> Message {
    Message { key: "history-forget".into(), args: [].into() }
}

pub fn history_forget_hour() -> Message {
    Message { key: "history-forget-hour".into(), args: [].into() }
}

pub fn history_forget_day() -> Message {
    Message { key: "history-forget-day".into(), args: [].into() }
}

pub fn history_forget_all() -> Message {
    Message { key: "history-forget-all".into(), args: [].into() }
}

pub fn download_title() -> Message {
    Message { key: "download-title".into(), args: [].into() }
}

pub fn download_count(arg_count: Arg) -> Message {
    Message { key: "download-count".into(), args: [("count".into(), arg_count)].into() }
}

pub fn download_going() -> Message {
    Message { key: "download-going".into(), args: [].into() }
}

pub fn download_percent(arg_percent: Arg) -> Message {
    Message { key: "download-percent".into(), args: [("percent".into(), arg_percent)].into() }
}

pub fn download_done() -> Message {
    Message { key: "download-done".into(), args: [].into() }
}

pub fn download_failed() -> Message {
    Message { key: "download-failed".into(), args: [].into() }
}

pub fn download_stopped() -> Message {
    Message { key: "download-stopped".into(), args: [].into() }
}

pub fn download_stop() -> Message {
    Message { key: "download-stop".into(), args: [].into() }
}

pub fn download_forget() -> Message {
    Message { key: "download-forget".into(), args: [].into() }
}

pub fn page_asks_login(arg_site: Arg) -> Message {
    Message { key: "page-asks-login".into(), args: [("site".into(), arg_site)].into() }
}

pub fn page_asks_app(arg_app: Arg) -> Message {
    Message { key: "page-asks-app".into(), args: [("app".into(), arg_app)].into() }
}

pub fn page_asks_camera() -> Message {
    Message { key: "page-asks-camera".into(), args: [].into() }
}

pub fn page_asks_microphone() -> Message {
    Message { key: "page-asks-microphone".into(), args: [].into() }
}

pub fn page_asks_both() -> Message {
    Message { key: "page-asks-both".into(), args: [].into() }
}

pub fn page_asks_always() -> Message {
    Message { key: "page-asks-always".into(), args: [].into() }
}

pub fn page_asks_allow() -> Message {
    Message { key: "page-asks-allow".into(), args: [].into() }
}

pub fn page_asks_refuse() -> Message {
    Message { key: "page-asks-refuse".into(), args: [].into() }
}

pub fn page_login_user() -> Message {
    Message { key: "page-login-user".into(), args: [].into() }
}

pub fn page_login_password() -> Message {
    Message { key: "page-login-password".into(), args: [].into() }
}

pub fn page_trust() -> Message {
    Message { key: "page-trust".into(), args: [].into() }
}

pub fn page_apart() -> Message {
    Message { key: "page-apart".into(), args: [].into() }
}

pub fn page_apart_now() -> Message {
    Message { key: "page-apart-now".into(), args: [].into() }
}

pub fn page_together() -> Message {
    Message { key: "page-together".into(), args: [].into() }
}

pub fn page_profile() -> Message {
    Message { key: "page-profile".into(), args: [].into() }
}

pub fn page_private() -> Message {
    Message { key: "page-private".into(), args: [].into() }
}

pub fn page_record() -> Message {
    Message { key: "page-record".into(), args: [].into() }
}

pub fn page_record_stop() -> Message {
    Message { key: "page-record-stop".into(), args: [].into() }
}

pub fn page_recorded() -> Message {
    Message { key: "page-recorded".into(), args: [].into() }
}

pub fn page_allowed(arg_what: Arg) -> Message {
    Message { key: "page-allowed".into(), args: [("what".into(), arg_what)].into() }
}

pub fn page_refused(arg_what: Arg) -> Message {
    Message { key: "page-refused".into(), args: [("what".into(), arg_what)].into() }
}

pub fn page_menu() -> Message {
    Message { key: "page-menu".into(), args: [].into() }
}

pub fn page_find() -> Message {
    Message { key: "page-find".into(), args: [].into() }
}

pub fn page_find_open() -> Message {
    Message { key: "page-find-open".into(), args: [].into() }
}

pub fn page_find_previous() -> Message {
    Message { key: "page-find-previous".into(), args: [].into() }
}

pub fn page_find_next() -> Message {
    Message { key: "page-find-next".into(), args: [].into() }
}

pub fn page_size() -> Message {
    Message { key: "page-size".into(), args: [].into() }
}

pub fn page_size_full() -> Message {
    Message { key: "page-size-full".into(), args: [].into() }
}

pub fn page_size_phone_small() -> Message {
    Message { key: "page-size-phone-small".into(), args: [].into() }
}

pub fn page_size_phone() -> Message {
    Message { key: "page-size-phone".into(), args: [].into() }
}

pub fn page_size_phone_large() -> Message {
    Message { key: "page-size-phone-large".into(), args: [].into() }
}

pub fn page_size_tablet() -> Message {
    Message { key: "page-size-tablet".into(), args: [].into() }
}

pub fn page_size_laptop() -> Message {
    Message { key: "page-size-laptop".into(), args: [].into() }
}

pub fn page_size_desktop() -> Message {
    Message { key: "page-size-desktop".into(), args: [].into() }
}

pub fn page_size_turn() -> Message {
    Message { key: "page-size-turn".into(), args: [].into() }
}

pub fn page_size_other() -> Message {
    Message { key: "page-size-other".into(), args: [].into() }
}

pub fn page_size_title() -> Message {
    Message { key: "page-size-title".into(), args: [].into() }
}

pub fn page_size_width() -> Message {
    Message { key: "page-size-width".into(), args: [].into() }
}

pub fn page_size_height() -> Message {
    Message { key: "page-size-height".into(), args: [].into() }
}

pub fn page_size_mobile() -> Message {
    Message { key: "page-size-mobile".into(), args: [].into() }
}

pub fn page_size_submit() -> Message {
    Message { key: "page-size-submit".into(), args: [].into() }
}

pub fn page_size_reset() -> Message {
    Message { key: "page-size-reset".into(), args: [].into() }
}

pub fn page_zoom(arg_zoom: Arg) -> Message {
    Message { key: "page-zoom".into(), args: [("zoom".into(), arg_zoom)].into() }
}

pub fn page_zoom_now(arg_zoom: Arg) -> Message {
    Message { key: "page-zoom-now".into(), args: [("zoom".into(), arg_zoom)].into() }
}

pub fn page_zoom_in() -> Message {
    Message { key: "page-zoom-in".into(), args: [].into() }
}

pub fn page_zoom_out() -> Message {
    Message { key: "page-zoom-out".into(), args: [].into() }
}

pub fn page_zoom_fit() -> Message {
    Message { key: "page-zoom-fit".into(), args: [].into() }
}

pub fn page_zoom_reset() -> Message {
    Message { key: "page-zoom-reset".into(), args: [].into() }
}

pub fn page_scheme() -> Message {
    Message { key: "page-scheme".into(), args: [].into() }
}

pub fn page_scheme_system() -> Message {
    Message { key: "page-scheme-system".into(), args: [].into() }
}

pub fn page_scheme_light() -> Message {
    Message { key: "page-scheme-light".into(), args: [].into() }
}

pub fn page_scheme_dark() -> Message {
    Message { key: "page-scheme-dark".into(), args: [].into() }
}

pub fn page_mute() -> Message {
    Message { key: "page-mute".into(), args: [].into() }
}

pub fn page_unmute() -> Message {
    Message { key: "page-unmute".into(), args: [].into() }
}

pub fn page_refresh() -> Message {
    Message { key: "page-refresh".into(), args: [].into() }
}

pub fn page_duplicate() -> Message {
    Message { key: "page-duplicate".into(), args: [].into() }
}

pub fn page_outside() -> Message {
    Message { key: "page-outside".into(), args: [].into() }
}

pub fn page_copy_url() -> Message {
    Message { key: "page-copy-url".into(), args: [].into() }
}

pub fn page_print() -> Message {
    Message { key: "page-print".into(), args: [].into() }
}

pub fn page_devtools() -> Message {
    Message { key: "page-devtools".into(), args: [].into() }
}

pub fn page_pick() -> Message {
    Message { key: "page-pick".into(), args: [].into() }
}

pub fn page_pick_hint() -> Message {
    Message { key: "page-pick-hint".into(), args: [].into() }
}

pub fn page_shot() -> Message {
    Message { key: "page-shot".into(), args: [].into() }
}

pub fn page_shot_taken() -> Message {
    Message { key: "page-shot-taken".into(), args: [].into() }
}

pub fn page_shot_remove() -> Message {
    Message { key: "page-shot-remove".into(), args: [].into() }
}

pub fn page_note_text() -> Message {
    Message { key: "page-note-text".into(), args: [].into() }
}

pub fn page_note_example() -> Message {
    Message { key: "page-note-example".into(), args: [].into() }
}

pub fn page_note_kind() -> Message {
    Message { key: "page-note-kind".into(), args: [].into() }
}

pub fn page_note_add() -> Message {
    Message { key: "page-note-add".into(), args: [].into() }
}

pub fn page_note_remove() -> Message {
    Message { key: "page-note-remove".into(), args: [].into() }
}

pub fn page_give_title() -> Message {
    Message { key: "page-give-title".into(), args: [].into() }
}

pub fn page_give() -> Message {
    Message { key: "page-give".into(), args: [].into() }
}

pub fn page_give_text() -> Message {
    Message { key: "page-give-text".into(), args: [].into() }
}

pub fn page_give_example() -> Message {
    Message { key: "page-give-example".into(), args: [].into() }
}

pub fn page_give_copy() -> Message {
    Message { key: "page-give-copy".into(), args: [].into() }
}

pub fn page_copied() -> Message {
    Message { key: "page-copied".into(), args: [].into() }
}

pub fn page_acting() -> Message {
    Message { key: "page-acting".into(), args: [].into() }
}

pub fn page_sketch() -> Message {
    Message { key: "page-sketch".into(), args: [].into() }
}

pub fn page_sketch_pen() -> Message {
    Message { key: "page-sketch-pen".into(), args: [].into() }
}

pub fn page_sketch_arrow() -> Message {
    Message { key: "page-sketch-arrow".into(), args: [].into() }
}

pub fn page_sketch_box() -> Message {
    Message { key: "page-sketch-box".into(), args: [].into() }
}

pub fn page_sketch_text() -> Message {
    Message { key: "page-sketch-text".into(), args: [].into() }
}

pub fn page_sketch_eraser() -> Message {
    Message { key: "page-sketch-eraser".into(), args: [].into() }
}

pub fn page_sketch_done() -> Message {
    Message { key: "page-sketch-done".into(), args: [].into() }
}

pub fn page_quoted() -> Message {
    Message { key: "page-quoted".into(), args: [].into() }
}

pub fn page_cut() -> Message {
    Message { key: "page-cut".into(), args: [].into() }
}

pub fn page_note_change() -> Message {
    Message { key: "page-note-change".into(), args: [].into() }
}

pub fn page_note_ask() -> Message {
    Message { key: "page-note-ask".into(), args: [].into() }
}

pub fn page_picture(arg_path: Arg) -> Message {
    Message { key: "page-picture".into(), args: [("path".into(), arg_path)].into() }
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

pub fn ports_here() -> Message {
    Message { key: "ports-here".into(), args: [].into() }
}

pub fn ports_tasks() -> Message {
    Message { key: "ports-tasks".into(), args: [].into() }
}

pub fn ports_apps() -> Message {
    Message { key: "ports-apps".into(), args: [].into() }
}

pub fn ports_none() -> Message {
    Message { key: "ports-none".into(), args: [].into() }
}

pub fn ports_open(arg_url: Arg) -> Message {
    Message { key: "ports-open".into(), args: [("url".into(), arg_url)].into() }
}

pub fn ports_open_outside() -> Message {
    Message { key: "ports-open-outside".into(), args: [].into() }
}

pub fn ports_shared() -> Message {
    Message { key: "ports-shared".into(), args: [].into() }
}

pub fn ports_tab() -> Message {
    Message { key: "ports-tab".into(), args: [].into() }
}

pub fn ports_stop(arg_command: Arg) -> Message {
    Message { key: "ports-stop".into(), args: [("command".into(), arg_command)].into() }
}

pub fn ports_stop_detail() -> Message {
    Message { key: "ports-stop-detail".into(), args: [].into() }
}

pub fn worktrees_title() -> Message {
    Message { key: "worktrees-title".into(), args: [].into() }
}

pub fn worktrees_loading() -> Message {
    Message { key: "worktrees-loading".into(), args: [].into() }
}

pub fn worktrees_none() -> Message {
    Message { key: "worktrees-none".into(), args: [].into() }
}

pub fn worktrees_pick(arg_count: Arg) -> Message {
    Message { key: "worktrees-pick".into(), args: [("count".into(), arg_count)].into() }
}

pub fn worktrees_remove() -> Message {
    Message { key: "worktrees-remove".into(), args: [].into() }
}

pub fn worktrees_save() -> Message {
    Message { key: "worktrees-save".into(), args: [].into() }
}

pub fn worktrees_chosen(arg_count: Arg, arg_size: Arg) -> Message {
    Message { key: "worktrees-chosen".into(), args: [("count".into(), arg_count), ("size".into(), arg_size)].into() }
}

pub fn worktrees_chosen_tasks(arg_count: Arg, arg_size: Arg) -> Message {
    Message { key: "worktrees-chosen-tasks".into(), args: [("count".into(), arg_count), ("size".into(), arg_size)].into() }
}

pub fn worktrees_merged() -> Message {
    Message { key: "worktrees-merged".into(), args: [].into() }
}

pub fn worktrees_ahead() -> Message {
    Message { key: "worktrees-ahead".into(), args: [].into() }
}

pub fn worktrees_changed() -> Message {
    Message { key: "worktrees-changed".into(), args: [].into() }
}

pub fn worktrees_busy() -> Message {
    Message { key: "worktrees-busy".into(), args: [].into() }
}

pub fn worktrees_used(arg_days: Arg) -> Message {
    Message { key: "worktrees-used".into(), args: [("days".into(), arg_days)].into() }
}

pub fn size_gb(arg_value: Arg) -> Message {
    Message { key: "size-gb".into(), args: [("value".into(), arg_value)].into() }
}

pub fn size_mb(arg_value: Arg) -> Message {
    Message { key: "size-mb".into(), args: [("value".into(), arg_value)].into() }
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

pub fn running_memory(arg_size: Arg) -> Message {
    Message { key: "running-memory".into(), args: [("size".into(), arg_size)].into() }
}

pub fn running_cpu(arg_percent: Arg) -> Message {
    Message { key: "running-cpu".into(), args: [("percent".into(), arg_percent)].into() }
}

pub fn running_stop() -> Message {
    Message { key: "running-stop".into(), args: [].into() }
}

pub fn panel_label() -> Message {
    Message { key: "panel-label".into(), args: [].into() }
}

pub fn panel_open() -> Message {
    Message { key: "panel-open".into(), args: [].into() }
}

pub fn panel_choose() -> Message {
    Message { key: "panel-choose".into(), args: [].into() }
}

pub fn panel_close() -> Message {
    Message { key: "panel-close".into(), args: [].into() }
}

pub fn panel_files() -> Message {
    Message { key: "panel-files".into(), args: [].into() }
}

pub fn panel_outline() -> Message {
    Message { key: "panel-outline".into(), args: [].into() }
}

pub fn panel_search() -> Message {
    Message { key: "panel-search".into(), args: [].into() }
}

pub fn panel_changes() -> Message {
    Message { key: "panel-changes".into(), args: [].into() }
}

pub fn panel_ports() -> Message {
    Message { key: "panel-ports".into(), args: [].into() }
}

pub fn panel_no_task() -> Message {
    Message { key: "panel-no-task".into(), args: [].into() }
}

pub fn panel_making() -> Message {
    Message { key: "panel-making".into(), args: [].into() }
}

pub fn file_tree() -> Message {
    Message { key: "file-tree".into(), args: [].into() }
}

pub fn file_tree_empty() -> Message {
    Message { key: "file-tree-empty".into(), args: [].into() }
}

pub fn file_tree_more(arg_count: Arg) -> Message {
    Message { key: "file-tree-more".into(), args: [("count".into(), arg_count)].into() }
}

pub fn file_mark_changed() -> Message {
    Message { key: "file-mark-changed".into(), args: [].into() }
}

pub fn file_mark_added() -> Message {
    Message { key: "file-mark-added".into(), args: [].into() }
}

pub fn file_mark_conflicted() -> Message {
    Message { key: "file-mark-conflicted".into(), args: [].into() }
}

pub fn file_mark_letter_changed() -> Message {
    Message { key: "file-mark-letter-changed".into(), args: [].into() }
}

pub fn file_mark_letter_added() -> Message {
    Message { key: "file-mark-letter-added".into(), args: [].into() }
}

pub fn file_mark_letter_conflicted() -> Message {
    Message { key: "file-mark-letter-conflicted".into(), args: [].into() }
}

pub fn file_menu(arg_file: Arg) -> Message {
    Message { key: "file-menu".into(), args: [("file".into(), arg_file)].into() }
}

pub fn file_open() -> Message {
    Message { key: "file-open".into(), args: [].into() }
}

pub fn file_reveal() -> Message {
    Message { key: "file-reveal".into(), args: [].into() }
}

pub fn file_none() -> Message {
    Message { key: "file-none".into(), args: [].into() }
}

pub fn file_binary() -> Message {
    Message { key: "file-binary".into(), args: [].into() }
}

pub fn file_open_outside() -> Message {
    Message { key: "file-open-outside".into(), args: [].into() }
}

pub fn file_save() -> Message {
    Message { key: "file-save".into(), args: [].into() }
}

pub fn file_changes() -> Message {
    Message { key: "file-changes".into(), args: [].into() }
}

pub fn file_revert() -> Message {
    Message { key: "file-revert".into(), args: [].into() }
}

pub fn file_conflict_changed() -> Message {
    Message { key: "file-conflict-changed".into(), args: [].into() }
}

pub fn file_conflict_gone() -> Message {
    Message { key: "file-conflict-gone".into(), args: [].into() }
}

pub fn file_compare() -> Message {
    Message { key: "file-compare".into(), args: [].into() }
}

pub fn file_reload() -> Message {
    Message { key: "file-reload".into(), args: [].into() }
}

pub fn file_overwrite() -> Message {
    Message { key: "file-overwrite".into(), args: [].into() }
}

pub fn file_recreate() -> Message {
    Message { key: "file-recreate".into(), args: [].into() }
}

pub fn file_later() -> Message {
    Message { key: "file-later".into(), args: [].into() }
}

pub fn file_comparing() -> Message {
    Message { key: "file-comparing".into(), args: [].into() }
}

pub fn file_compare_close() -> Message {
    Message { key: "file-compare-close".into(), args: [].into() }
}

pub fn file_keep_mine() -> Message {
    Message { key: "file-keep-mine".into(), args: [].into() }
}

pub fn file_take_theirs() -> Message {
    Message { key: "file-take-theirs".into(), args: [].into() }
}

pub fn file_locked_outside() -> Message {
    Message { key: "file-locked-outside".into(), args: [].into() }
}

pub fn file_locked_packed() -> Message {
    Message { key: "file-locked-packed".into(), args: [].into() }
}

pub fn file_locked_denied() -> Message {
    Message { key: "file-locked-denied".into(), args: [].into() }
}

pub fn file_locked_encoding() -> Message {
    Message { key: "file-locked-encoding".into(), args: [].into() }
}

pub fn file_bom(arg_encoding: Arg) -> Message {
    Message { key: "file-bom".into(), args: [("encoding".into(), arg_encoding)].into() }
}

pub fn file_crlf() -> Message {
    Message { key: "file-crlf".into(), args: [].into() }
}

pub fn file_cursor(arg_column: Arg, arg_line: Arg) -> Message {
    Message { key: "file-cursor".into(), args: [("column".into(), arg_column), ("line".into(), arg_line)].into() }
}

pub fn file_selected(arg_count: Arg) -> Message {
    Message { key: "file-selected".into(), args: [("count".into(), arg_count)].into() }
}

pub fn file_find() -> Message {
    Message { key: "file-find".into(), args: [].into() }
}

pub fn file_search_in() -> Message {
    Message { key: "file-search-in".into(), args: [].into() }
}

pub fn quick_open() -> Message {
    Message { key: "quick-open".into(), args: [].into() }
}

pub fn quick_open_hint() -> Message {
    Message { key: "quick-open-hint".into(), args: [].into() }
}

pub fn quick_open_wait() -> Message {
    Message { key: "quick-open-wait".into(), args: [].into() }
}

pub fn symbol_letter_function() -> Message {
    Message { key: "symbol-letter-function".into(), args: [].into() }
}

pub fn symbol_letter_type() -> Message {
    Message { key: "symbol-letter-type".into(), args: [].into() }
}

pub fn symbol_letter_value() -> Message {
    Message { key: "symbol-letter-value".into(), args: [].into() }
}

pub fn search_contents() -> Message {
    Message { key: "search-contents".into(), args: [].into() }
}

pub fn search_results() -> Message {
    Message { key: "search-results".into(), args: [].into() }
}

pub fn search_names() -> Message {
    Message { key: "search-names".into(), args: [].into() }
}

pub fn search_count(arg_files: Arg, arg_lines: Arg) -> Message {
    Message { key: "search-count".into(), args: [("files".into(), arg_files), ("lines".into(), arg_lines)].into() }
}

pub fn search_running() -> Message {
    Message { key: "search-running".into(), args: [].into() }
}

pub fn search_more() -> Message {
    Message { key: "search-more".into(), args: [].into() }
}

pub fn search_narrow() -> Message {
    Message { key: "search-narrow".into(), args: [].into() }
}

pub fn search_include() -> Message {
    Message { key: "search-include".into(), args: [].into() }
}

pub fn search_exclude() -> Message {
    Message { key: "search-exclude".into(), args: [].into() }
}

pub fn search_ignored() -> Message {
    Message { key: "search-ignored".into(), args: [].into() }
}

pub fn search_folder(arg_folder: Arg) -> Message {
    Message { key: "search-folder".into(), args: [("folder".into(), arg_folder)].into() }
}

pub fn search_folder_clear() -> Message {
    Message { key: "search-folder-clear".into(), args: [].into() }
}

pub fn editor_menu() -> Message {
    Message { key: "editor-menu".into(), args: [].into() }
}

pub fn editor_define() -> Message {
    Message { key: "editor-define".into(), args: [].into() }
}

pub fn editor_use() -> Message {
    Message { key: "editor-use".into(), args: [].into() }
}

pub fn editor_cut() -> Message {
    Message { key: "editor-cut".into(), args: [].into() }
}

pub fn editor_copy() -> Message {
    Message { key: "editor-copy".into(), args: [].into() }
}

pub fn editor_copy_place() -> Message {
    Message { key: "editor-copy-place".into(), args: [].into() }
}

pub fn editor_copy_line() -> Message {
    Message { key: "editor-copy-line".into(), args: [].into() }
}

pub fn editor_note() -> Message {
    Message { key: "editor-note".into(), args: [].into() }
}

pub fn editor_paste() -> Message {
    Message { key: "editor-paste".into(), args: [].into() }
}

pub fn definition_choose() -> Message {
    Message { key: "definition-choose".into(), args: [].into() }
}

pub fn blame_line(arg_author: Arg, arg_summary: Arg, arg_when: Arg) -> Message {
    Message { key: "blame-line".into(), args: [("author".into(), arg_author), ("summary".into(), arg_summary), ("when".into(), arg_when)].into() }
}

pub fn view_modes() -> Message {
    Message { key: "view-modes".into(), args: [].into() }
}

pub fn view_rich() -> Message {
    Message { key: "view-rich".into(), args: [].into() }
}

pub fn view_source() -> Message {
    Message { key: "view-source".into(), args: [].into() }
}

pub fn view_both() -> Message {
    Message { key: "view-both".into(), args: [].into() }
}

pub fn view_view() -> Message {
    Message { key: "view-view".into(), args: [].into() }
}

pub fn zoom_in() -> Message {
    Message { key: "zoom-in".into(), args: [].into() }
}

pub fn zoom_out() -> Message {
    Message { key: "zoom-out".into(), args: [].into() }
}

pub fn zoom_fit() -> Message {
    Message { key: "zoom-fit".into(), args: [].into() }
}

pub fn zoom_actual() -> Message {
    Message { key: "zoom-actual".into(), args: [].into() }
}

pub fn zoom_scale(arg_percent: Arg) -> Message {
    Message { key: "zoom-scale".into(), args: [("percent".into(), arg_percent)].into() }
}

pub fn zoom_size(arg_height: Arg, arg_width: Arg) -> Message {
    Message { key: "zoom-size".into(), args: [("height".into(), arg_height), ("width".into(), arg_width)].into() }
}

pub fn pdf_page(arg_count: Arg, arg_page: Arg) -> Message {
    Message { key: "pdf-page".into(), args: [("count".into(), arg_count), ("page".into(), arg_page)].into() }
}

pub fn pdf_fit() -> Message {
    Message { key: "pdf-fit".into(), args: [].into() }
}

pub fn pdf_failed() -> Message {
    Message { key: "pdf-failed".into(), args: [].into() }
}

pub fn image_copy() -> Message {
    Message { key: "image-copy".into(), args: [].into() }
}

pub fn diagram_label() -> Message {
    Message { key: "diagram-label".into(), args: [].into() }
}

pub fn diagram_problem(arg_detail: Arg) -> Message {
    Message { key: "diagram-problem".into(), args: [("detail".into(), arg_detail)].into() }
}

pub fn notebook_output() -> Message {
    Message { key: "notebook-output".into(), args: [].into() }
}

pub fn notebook_failed() -> Message {
    Message { key: "notebook-failed".into(), args: [].into() }
}

pub fn outline_none() -> Message {
    Message { key: "outline-none".into(), args: [].into() }
}

pub fn outline_no_file() -> Message {
    Message { key: "outline-no-file".into(), args: [].into() }
}

pub fn outline_fold() -> Message {
    Message { key: "outline-fold".into(), args: [].into() }
}

pub fn media_failed() -> Message {
    Message { key: "media-failed".into(), args: [].into() }
}

pub fn office_wait() -> Message {
    Message { key: "office-wait".into(), args: [].into() }
}

pub fn archive_filter() -> Message {
    Message { key: "archive-filter".into(), args: [].into() }
}

pub fn archive_count(arg_count: Arg) -> Message {
    Message { key: "archive-count".into(), args: [("count".into(), arg_count)].into() }
}

pub fn archive_more(arg_count: Arg) -> Message {
    Message { key: "archive-more".into(), args: [("count".into(), arg_count)].into() }
}

pub fn archive_locked() -> Message {
    Message { key: "archive-locked".into(), args: [].into() }
}

pub fn archive_password_title() -> Message {
    Message { key: "archive-password-title".into(), args: [].into() }
}

pub fn archive_password_submit() -> Message {
    Message { key: "archive-password-submit".into(), args: [].into() }
}

pub fn archive_password() -> Message {
    Message { key: "archive-password".into(), args: [].into() }
}

pub fn book_before() -> Message {
    Message { key: "book-before".into(), args: [].into() }
}

pub fn book_after() -> Message {
    Message { key: "book-after".into(), args: [].into() }
}

pub fn book_place(arg_all: Arg, arg_at: Arg) -> Message {
    Message { key: "book-place".into(), args: [("all".into(), arg_all), ("at".into(), arg_at)].into() }
}

pub fn database_table() -> Message {
    Message { key: "database-table".into(), args: [].into() }
}

pub fn database_view(arg_name: Arg) -> Message {
    Message { key: "database-view".into(), args: [("name".into(), arg_name)].into() }
}

pub fn database_empty() -> Message {
    Message { key: "database-empty".into(), args: [].into() }
}

pub fn database_none() -> Message {
    Message { key: "database-none".into(), args: [].into() }
}

pub fn database_rows(arg_from: Arg, arg_to: Arg) -> Message {
    Message { key: "database-rows".into(), args: [("from".into(), arg_from), ("to".into(), arg_to)].into() }
}

pub fn database_before() -> Message {
    Message { key: "database-before".into(), args: [].into() }
}

pub fn database_after() -> Message {
    Message { key: "database-after".into(), args: [].into() }
}

pub fn database_null() -> Message {
    Message { key: "database-null".into(), args: [].into() }
}

pub fn database_bytes(arg_size: Arg) -> Message {
    Message { key: "database-bytes".into(), args: [("size".into(), arg_size)].into() }
}

pub fn page_offline() -> Message {
    Message { key: "page-offline".into(), args: [].into() }
}

pub fn page_online() -> Message {
    Message { key: "page-online".into(), args: [].into() }
}

pub fn font_sample() -> Message {
    Message { key: "font-sample".into(), args: [].into() }
}

pub fn font_letters() -> Message {
    Message { key: "font-letters".into(), args: [].into() }
}

pub fn font_failed() -> Message {
    Message { key: "font-failed".into(), args: [].into() }
}

pub fn link_open_title() -> Message {
    Message { key: "link-open-title".into(), args: [].into() }
}

pub fn link_open() -> Message {
    Message { key: "link-open".into(), args: [].into() }
}

pub fn error_view_large() -> Message {
    Message { key: "error-view-large".into(), args: [].into() }
}

pub fn error_view_convert() -> Message {
    Message { key: "error-view-convert".into(), args: [].into() }
}

pub fn error_view_password() -> Message {
    Message { key: "error-view-password".into(), args: [].into() }
}

pub fn error_view_archive() -> Message {
    Message { key: "error-view-archive".into(), args: [].into() }
}

pub fn error_view_database() -> Message {
    Message { key: "error-view-database".into(), args: [].into() }
}

pub fn error_format_rule(arg_detail: Arg) -> Message {
    Message { key: "error-format-rule".into(), args: [("detail".into(), arg_detail)].into() }
}

pub fn error_format_failed(arg_detail: Arg) -> Message {
    Message { key: "error-format-failed".into(), args: [("detail".into(), arg_detail)].into() }
}

pub fn error_view_image() -> Message {
    Message { key: "error-view-image".into(), args: [].into() }
}

pub fn md_bold() -> Message {
    Message { key: "md-bold".into(), args: [].into() }
}

pub fn md_italic() -> Message {
    Message { key: "md-italic".into(), args: [].into() }
}

pub fn md_strike() -> Message {
    Message { key: "md-strike".into(), args: [].into() }
}

pub fn md_code() -> Message {
    Message { key: "md-code".into(), args: [].into() }
}

pub fn md_link() -> Message {
    Message { key: "md-link".into(), args: [].into() }
}

pub fn md_lines() -> Message {
    Message { key: "md-lines".into(), args: [].into() }
}

pub fn md_check() -> Message {
    Message { key: "md-check".into(), args: [].into() }
}

pub fn md_h1() -> Message {
    Message { key: "md-h1".into(), args: [].into() }
}

pub fn md_h2() -> Message {
    Message { key: "md-h2".into(), args: [].into() }
}

pub fn md_h3() -> Message {
    Message { key: "md-h3".into(), args: [].into() }
}

pub fn md_list() -> Message {
    Message { key: "md-list".into(), args: [].into() }
}

pub fn md_numbers() -> Message {
    Message { key: "md-numbers".into(), args: [].into() }
}

pub fn md_checks() -> Message {
    Message { key: "md-checks".into(), args: [].into() }
}

pub fn md_quote() -> Message {
    Message { key: "md-quote".into(), args: [].into() }
}

pub fn md_code_block() -> Message {
    Message { key: "md-code-block".into(), args: [].into() }
}

pub fn md_table() -> Message {
    Message { key: "md-table".into(), args: [].into() }
}

pub fn md_diagram() -> Message {
    Message { key: "md-diagram".into(), args: [].into() }
}

pub fn md_math() -> Message {
    Message { key: "md-math".into(), args: [].into() }
}

pub fn md_fold() -> Message {
    Message { key: "md-fold".into(), args: [].into() }
}

pub fn md_rule() -> Message {
    Message { key: "md-rule".into(), args: [].into() }
}

pub fn table_filter() -> Message {
    Message { key: "table-filter".into(), args: [].into() }
}

pub fn table_rows(arg_count: Arg) -> Message {
    Message { key: "table-rows".into(), args: [("count".into(), arg_count)].into() }
}

pub fn table_found(arg_all: Arg, arg_count: Arg) -> Message {
    Message { key: "table-found".into(), args: [("all".into(), arg_all), ("count".into(), arg_count)].into() }
}

pub fn table_columns(arg_count: Arg) -> Message {
    Message { key: "table-columns".into(), args: [("count".into(), arg_count)].into() }
}

pub fn table_large() -> Message {
    Message { key: "table-large".into(), args: [].into() }
}

pub fn table_menu() -> Message {
    Message { key: "table-menu".into(), args: [].into() }
}

pub fn table_cell() -> Message {
    Message { key: "table-cell".into(), args: [].into() }
}

pub fn table_sort() -> Message {
    Message { key: "table-sort".into(), args: [].into() }
}

pub fn table_row_above() -> Message {
    Message { key: "table-row-above".into(), args: [].into() }
}

pub fn table_row_below() -> Message {
    Message { key: "table-row-below".into(), args: [].into() }
}

pub fn table_row_remove() -> Message {
    Message { key: "table-row-remove".into(), args: [].into() }
}

pub fn table_column_left() -> Message {
    Message { key: "table-column-left".into(), args: [].into() }
}

pub fn table_column_right() -> Message {
    Message { key: "table-column-right".into(), args: [].into() }
}

pub fn table_column_remove() -> Message {
    Message { key: "table-column-remove".into(), args: [].into() }
}

pub fn error_search_regex(arg_detail: Arg) -> Message {
    Message { key: "error-search-regex".into(), args: [("detail".into(), arg_detail)].into() }
}

pub fn error_search_glob(arg_detail: Arg) -> Message {
    Message { key: "error-search-glob".into(), args: [("detail".into(), arg_detail)].into() }
}

pub fn file_unsaved(arg_file: Arg) -> Message {
    Message { key: "file-unsaved".into(), args: [("file".into(), arg_file)].into() }
}

pub fn file_show_hidden() -> Message {
    Message { key: "file-show-hidden".into(), args: [].into() }
}

pub fn file_show_ignored() -> Message {
    Message { key: "file-show-ignored".into(), args: [].into() }
}

pub fn file_collapse() -> Message {
    Message { key: "file-collapse".into(), args: [].into() }
}

pub fn file_tools() -> Message {
    Message { key: "file-tools".into(), args: [].into() }
}

pub fn file_new() -> Message {
    Message { key: "file-new".into(), args: [].into() }
}

pub fn folder_new() -> Message {
    Message { key: "folder-new".into(), args: [].into() }
}

pub fn file_new_title() -> Message {
    Message { key: "file-new-title".into(), args: [].into() }
}

pub fn folder_new_title() -> Message {
    Message { key: "folder-new-title".into(), args: [].into() }
}

pub fn file_new_submit() -> Message {
    Message { key: "file-new-submit".into(), args: [].into() }
}

pub fn file_name() -> Message {
    Message { key: "file-name".into(), args: [].into() }
}

pub fn file_name_in(arg_folder: Arg) -> Message {
    Message { key: "file-name-in".into(), args: [("folder".into(), arg_folder)].into() }
}

pub fn file_rename() -> Message {
    Message { key: "file-rename".into(), args: [].into() }
}

pub fn file_rename_title() -> Message {
    Message { key: "file-rename-title".into(), args: [].into() }
}

pub fn file_rename_submit() -> Message {
    Message { key: "file-rename-submit".into(), args: [].into() }
}

pub fn file_duplicate() -> Message {
    Message { key: "file-duplicate".into(), args: [].into() }
}

pub fn file_trash() -> Message {
    Message { key: "file-trash".into(), args: [].into() }
}

pub fn file_copy() -> Message {
    Message { key: "file-copy".into(), args: [].into() }
}

pub fn file_paste() -> Message {
    Message { key: "file-paste".into(), args: [].into() }
}

pub fn file_copy_path() -> Message {
    Message { key: "file-copy-path".into(), args: [].into() }
}

pub fn file_copy_relative() -> Message {
    Message { key: "file-copy-relative".into(), args: [].into() }
}

pub fn change_list() -> Message {
    Message { key: "change-list".into(), args: [].into() }
}

pub fn change_none() -> Message {
    Message { key: "change-none".into(), args: [].into() }
}

pub fn change_filter() -> Message {
    Message { key: "change-filter".into(), args: [].into() }
}

pub fn change_filter_none() -> Message {
    Message { key: "change-filter-none".into(), args: [].into() }
}

pub fn change_menu() -> Message {
    Message { key: "change-menu".into(), args: [].into() }
}

pub fn change_repository() -> Message {
    Message { key: "change-repository".into(), args: [].into() }
}

pub fn change_unmanaged() -> Message {
    Message { key: "change-unmanaged".into(), args: [].into() }
}

pub fn change_start() -> Message {
    Message { key: "change-start".into(), args: [].into() }
}

pub fn change_as_tree() -> Message {
    Message { key: "change-as-tree".into(), args: [].into() }
}

pub fn change_as_list() -> Message {
    Message { key: "change-as-list".into(), args: [].into() }
}

pub fn change_area_conflicted() -> Message {
    Message { key: "change-area-conflicted".into(), args: [].into() }
}

pub fn change_area_staged() -> Message {
    Message { key: "change-area-staged".into(), args: [].into() }
}

pub fn change_area_unstaged() -> Message {
    Message { key: "change-area-unstaged".into(), args: [].into() }
}

pub fn change_area_untracked() -> Message {
    Message { key: "change-area-untracked".into(), args: [].into() }
}

pub fn change_area_committed() -> Message {
    Message { key: "change-area-committed".into(), args: [].into() }
}

pub fn change_kind_added() -> Message {
    Message { key: "change-kind-added".into(), args: [].into() }
}

pub fn change_kind_changed() -> Message {
    Message { key: "change-kind-changed".into(), args: [].into() }
}

pub fn change_kind_deleted() -> Message {
    Message { key: "change-kind-deleted".into(), args: [].into() }
}

pub fn change_kind_renamed(arg_old: Arg) -> Message {
    Message { key: "change-kind-renamed".into(), args: [("old".into(), arg_old)].into() }
}

pub fn change_kind_copied(arg_old: Arg) -> Message {
    Message { key: "change-kind-copied".into(), args: [("old".into(), arg_old)].into() }
}

pub fn change_kind_retyped() -> Message {
    Message { key: "change-kind-retyped".into(), args: [].into() }
}

pub fn change_open() -> Message {
    Message { key: "change-open".into(), args: [].into() }
}

pub fn change_open_file() -> Message {
    Message { key: "change-open-file".into(), args: [].into() }
}

pub fn change_stage() -> Message {
    Message { key: "change-stage".into(), args: [].into() }
}

pub fn change_stage_one(arg_file: Arg) -> Message {
    Message { key: "change-stage-one".into(), args: [("file".into(), arg_file)].into() }
}

pub fn change_stage_all() -> Message {
    Message { key: "change-stage-all".into(), args: [].into() }
}

pub fn change_unstage() -> Message {
    Message { key: "change-unstage".into(), args: [].into() }
}

pub fn change_unstage_one(arg_file: Arg) -> Message {
    Message { key: "change-unstage-one".into(), args: [("file".into(), arg_file)].into() }
}

pub fn change_unstage_all() -> Message {
    Message { key: "change-unstage-all".into(), args: [].into() }
}

pub fn change_discard() -> Message {
    Message { key: "change-discard".into(), args: [].into() }
}

pub fn change_discard_one(arg_file: Arg) -> Message {
    Message { key: "change-discard-one".into(), args: [("file".into(), arg_file)].into() }
}

pub fn change_discard_all() -> Message {
    Message { key: "change-discard-all".into(), args: [].into() }
}

pub fn change_discard_title(arg_count: Arg, arg_file: Arg) -> Message {
    Message { key: "change-discard-title".into(), args: [("count".into(), arg_count), ("file".into(), arg_file)].into() }
}

pub fn change_discard_fresh(arg_count: Arg) -> Message {
    Message { key: "change-discard-fresh".into(), args: [("count".into(), arg_count)].into() }
}

pub fn change_discard_detail() -> Message {
    Message { key: "change-discard-detail".into(), args: [].into() }
}

pub fn change_discard_submit() -> Message {
    Message { key: "change-discard-submit".into(), args: [].into() }
}

pub fn change_discarded(arg_count: Arg) -> Message {
    Message { key: "change-discarded".into(), args: [("count".into(), arg_count)].into() }
}

pub fn change_restore() -> Message {
    Message { key: "change-restore".into(), args: [].into() }
}

pub fn change_restore_kept() -> Message {
    Message { key: "change-restore-kept".into(), args: [].into() }
}

pub fn change_kept(arg_count: Arg, arg_file: Arg, arg_time: Arg) -> Message {
    Message { key: "change-kept".into(), args: [("count".into(), arg_count), ("file".into(), arg_file), ("time".into(), arg_time)].into() }
}

pub fn change_message() -> Message {
    Message { key: "change-message".into(), args: [].into() }
}

pub fn change_message_hint() -> Message {
    Message { key: "change-message-hint".into(), args: [].into() }
}

pub fn change_write(arg_name: Arg) -> Message {
    Message { key: "change-write".into(), args: [("name".into(), arg_name)].into() }
}

pub fn change_writing() -> Message {
    Message { key: "change-writing".into(), args: [].into() }
}

pub fn change_naming() -> Message {
    Message { key: "change-naming".into(), args: [].into() }
}

pub fn change_commit() -> Message {
    Message { key: "change-commit".into(), args: [].into() }
}

pub fn change_commit_all() -> Message {
    Message { key: "change-commit-all".into(), args: [].into() }
}

pub fn change_committing() -> Message {
    Message { key: "change-committing".into(), args: [].into() }
}

pub fn change_amend() -> Message {
    Message { key: "change-amend".into(), args: [].into() }
}

pub fn change_amend_submit() -> Message {
    Message { key: "change-amend-submit".into(), args: [].into() }
}

pub fn change_amend_stop() -> Message {
    Message { key: "change-amend-stop".into(), args: [].into() }
}

pub fn change_amend_detail(arg_count: Arg) -> Message {
    Message { key: "change-amend-detail".into(), args: [("count".into(), arg_count)].into() }
}

pub fn change_amend_pushed() -> Message {
    Message { key: "change-amend-pushed".into(), args: [].into() }
}

pub fn change_publish() -> Message {
    Message { key: "change-publish".into(), args: [].into() }
}

pub fn change_ship() -> Message {
    Message { key: "change-ship".into(), args: [].into() }
}

pub fn change_ship_write() -> Message {
    Message { key: "change-ship-write".into(), args: [].into() }
}

pub fn change_ship_then(arg_first: Arg, arg_then: Arg) -> Message {
    Message { key: "change-ship-then".into(), args: [("first".into(), arg_first), ("then".into(), arg_then)].into() }
}

pub fn change_ship_more() -> Message {
    Message { key: "change-ship-more".into(), args: [].into() }
}

pub fn change_ship_title(arg_branch: Arg) -> Message {
    Message { key: "change-ship-title".into(), args: [("branch".into(), arg_branch)].into() }
}

pub fn change_ship_to() -> Message {
    Message { key: "change-ship-to".into(), args: [].into() }
}

pub fn change_ship_move() -> Message {
    Message { key: "change-ship-move".into(), args: [].into() }
}

pub fn change_ship_stay(arg_branch: Arg) -> Message {
    Message { key: "change-ship-stay".into(), args: [("branch".into(), arg_branch)].into() }
}

pub fn change_fix() -> Message {
    Message { key: "change-fix".into(), args: [].into() }
}

pub fn change_fix_request(arg_what: Arg) -> Message {
    Message { key: "change-fix-request".into(), args: [("what".into(), arg_what)].into() }
}

pub fn change_fix_message(arg_message: Arg) -> Message {
    Message { key: "change-fix-message".into(), args: [("message".into(), arg_message)].into() }
}

pub fn change_fix_files(arg_files: Arg) -> Message {
    Message { key: "change-fix-files".into(), args: [("files".into(), arg_files)].into() }
}

pub fn change_push(arg_count: Arg) -> Message {
    Message { key: "change-push".into(), args: [("count".into(), arg_count)].into() }
}

pub fn change_push_now() -> Message {
    Message { key: "change-push-now".into(), args: [].into() }
}

pub fn change_pushing() -> Message {
    Message { key: "change-pushing".into(), args: [].into() }
}

pub fn change_pull(arg_count: Arg) -> Message {
    Message { key: "change-pull".into(), args: [("count".into(), arg_count)].into() }
}

pub fn change_pull_now() -> Message {
    Message { key: "change-pull-now".into(), args: [].into() }
}

pub fn change_pulling() -> Message {
    Message { key: "change-pulling".into(), args: [].into() }
}

pub fn change_sync(arg_ahead: Arg, arg_behind: Arg) -> Message {
    Message { key: "change-sync".into(), args: [("ahead".into(), arg_ahead), ("behind".into(), arg_behind)].into() }
}

pub fn change_sync_now() -> Message {
    Message { key: "change-sync-now".into(), args: [].into() }
}

pub fn change_syncing() -> Message {
    Message { key: "change-syncing".into(), args: [].into() }
}

pub fn change_fetch() -> Message {
    Message { key: "change-fetch".into(), args: [].into() }
}

pub fn change_fetching() -> Message {
    Message { key: "change-fetching".into(), args: [].into() }
}

pub fn change_stop() -> Message {
    Message { key: "change-stop".into(), args: [].into() }
}

pub fn change_branch(arg_branch: Arg) -> Message {
    Message { key: "change-branch".into(), args: [("branch".into(), arg_branch)].into() }
}

pub fn change_branch_none() -> Message {
    Message { key: "change-branch-none".into(), args: [].into() }
}

pub fn change_branch_title() -> Message {
    Message { key: "change-branch-title".into(), args: [].into() }
}

pub fn change_branch_search() -> Message {
    Message { key: "change-branch-search".into(), args: [].into() }
}

pub fn change_branch_switch() -> Message {
    Message { key: "change-branch-switch".into(), args: [].into() }
}

pub fn change_branch_create() -> Message {
    Message { key: "change-branch-create".into(), args: [].into() }
}

pub fn change_branch_new(arg_name: Arg) -> Message {
    Message { key: "change-branch-new".into(), args: [("name".into(), arg_name)].into() }
}

pub fn change_branch_current() -> Message {
    Message { key: "change-branch-current".into(), args: [].into() }
}

pub fn change_branch_elsewhere() -> Message {
    Message { key: "change-branch-elsewhere".into(), args: [].into() }
}

pub fn change_branch_carry() -> Message {
    Message { key: "change-branch-carry".into(), args: [].into() }
}

pub fn change_moved(arg_branch: Arg) -> Message {
    Message { key: "change-moved".into(), args: [("branch".into(), arg_branch)].into() }
}

pub fn change_moved_detail(arg_branch: Arg) -> Message {
    Message { key: "change-moved-detail".into(), args: [("branch".into(), arg_branch)].into() }
}

pub fn change_move_back() -> Message {
    Message { key: "change-move-back".into(), args: [].into() }
}

pub fn change_move_keep() -> Message {
    Message { key: "change-move-keep".into(), args: [].into() }
}

pub fn change_base(arg_ahead: Arg, arg_behind: Arg, arg_branch: Arg) -> Message {
    Message { key: "change-base".into(), args: [("ahead".into(), arg_ahead), ("behind".into(), arg_behind), ("branch".into(), arg_branch)].into() }
}

pub fn change_base_detail(arg_ahead: Arg, arg_behind: Arg, arg_branch: Arg) -> Message {
    Message { key: "change-base-detail".into(), args: [("ahead".into(), arg_ahead), ("behind".into(), arg_behind), ("branch".into(), arg_branch)].into() }
}

pub fn change_base_choose() -> Message {
    Message { key: "change-base-choose".into(), args: [].into() }
}

pub fn change_base_title() -> Message {
    Message { key: "change-base-title".into(), args: [].into() }
}

pub fn change_base_search() -> Message {
    Message { key: "change-base-search".into(), args: [].into() }
}

pub fn change_base_submit() -> Message {
    Message { key: "change-base-submit".into(), args: [].into() }
}

pub fn change_base_all() -> Message {
    Message { key: "change-base-all".into(), args: [].into() }
}

pub fn change_base_auto() -> Message {
    Message { key: "change-base-auto".into(), args: [].into() }
}

pub fn change_update(arg_branch: Arg) -> Message {
    Message { key: "change-update".into(), args: [("branch".into(), arg_branch)].into() }
}

pub fn change_update_short() -> Message {
    Message { key: "change-update-short".into(), args: [].into() }
}

pub fn change_update_title(arg_branch: Arg) -> Message {
    Message { key: "change-update-title".into(), args: [("branch".into(), arg_branch)].into() }
}

pub fn change_update_how() -> Message {
    Message { key: "change-update-how".into(), args: [].into() }
}

pub fn change_update_rebase() -> Message {
    Message { key: "change-update-rebase".into(), args: [].into() }
}

pub fn change_update_rebase_detail(arg_count: Arg) -> Message {
    Message { key: "change-update-rebase-detail".into(), args: [("count".into(), arg_count)].into() }
}

pub fn change_update_merge() -> Message {
    Message { key: "change-update-merge".into(), args: [].into() }
}

pub fn change_update_merge_detail() -> Message {
    Message { key: "change-update-merge-detail".into(), args: [].into() }
}

pub fn change_update_pushed() -> Message {
    Message { key: "change-update-pushed".into(), args: [].into() }
}

pub fn change_update_submit() -> Message {
    Message { key: "change-update-submit".into(), args: [].into() }
}

pub fn change_updating() -> Message {
    Message { key: "change-updating".into(), args: [].into() }
}

pub fn change_rewritten(arg_branch: Arg) -> Message {
    Message { key: "change-rewritten".into(), args: [("branch".into(), arg_branch)].into() }
}

pub fn change_replace() -> Message {
    Message { key: "change-replace".into(), args: [].into() }
}

pub fn change_replace_title(arg_branch: Arg) -> Message {
    Message { key: "change-replace-title".into(), args: [("branch".into(), arg_branch)].into() }
}

pub fn change_replace_detail(arg_count: Arg) -> Message {
    Message { key: "change-replace-detail".into(), args: [("count".into(), arg_count)].into() }
}

pub fn change_replace_submit() -> Message {
    Message { key: "change-replace-submit".into(), args: [].into() }
}

pub fn change_doing_merge() -> Message {
    Message { key: "change-doing-merge".into(), args: [].into() }
}

pub fn change_doing_rebase() -> Message {
    Message { key: "change-doing-rebase".into(), args: [].into() }
}

pub fn change_doing_pick() -> Message {
    Message { key: "change-doing-pick".into(), args: [].into() }
}

pub fn change_doing_revert() -> Message {
    Message { key: "change-doing-revert".into(), args: [].into() }
}

pub fn change_doing_bisect() -> Message {
    Message { key: "change-doing-bisect".into(), args: [].into() }
}

pub fn change_doing_step(arg_all: Arg, arg_now: Arg) -> Message {
    Message { key: "change-doing-step".into(), args: [("all".into(), arg_all), ("now".into(), arg_now)].into() }
}

pub fn change_doing_conflicts(arg_count: Arg) -> Message {
    Message { key: "change-doing-conflicts".into(), args: [("count".into(), arg_count)].into() }
}

pub fn change_take_current() -> Message {
    Message { key: "change-take-current".into(), args: [].into() }
}

pub fn change_take_incoming() -> Message {
    Message { key: "change-take-incoming".into(), args: [].into() }
}

pub fn change_take_onto() -> Message {
    Message { key: "change-take-onto".into(), args: [].into() }
}

pub fn change_take_own() -> Message {
    Message { key: "change-take-own".into(), args: [].into() }
}

pub fn change_take_both() -> Message {
    Message { key: "change-take-both".into(), args: [].into() }
}

pub fn change_resolve() -> Message {
    Message { key: "change-resolve".into(), args: [].into() }
}

pub fn change_resolve_one(arg_file: Arg) -> Message {
    Message { key: "change-resolve-one".into(), args: [("file".into(), arg_file)].into() }
}

pub fn change_resolve_ask() -> Message {
    Message { key: "change-resolve-ask".into(), args: [].into() }
}

pub fn change_resolve_request(arg_files: Arg, arg_what: Arg) -> Message {
    Message { key: "change-resolve-request".into(), args: [("files".into(), arg_files), ("what".into(), arg_what)].into() }
}

pub fn conflict_at(arg_line: Arg) -> Message {
    Message { key: "conflict-at".into(), args: [("line".into(), arg_line)].into() }
}

pub fn conflict_base() -> Message {
    Message { key: "conflict-base".into(), args: [].into() }
}

pub fn conflict_base_none() -> Message {
    Message { key: "conflict-base-none".into(), args: [].into() }
}

pub fn conflict_left(arg_count: Arg) -> Message {
    Message { key: "conflict-left".into(), args: [("count".into(), arg_count)].into() }
}

pub fn change_continue() -> Message {
    Message { key: "change-continue".into(), args: [].into() }
}

pub fn change_skip() -> Message {
    Message { key: "change-skip".into(), args: [].into() }
}

pub fn change_abort() -> Message {
    Message { key: "change-abort".into(), args: [].into() }
}

pub fn change_abort_title() -> Message {
    Message { key: "change-abort-title".into(), args: [].into() }
}

pub fn change_abort_detail() -> Message {
    Message { key: "change-abort-detail".into(), args: [].into() }
}

pub fn change_abort_steps() -> Message {
    Message { key: "change-abort-steps".into(), args: [].into() }
}

pub fn change_abort_submit() -> Message {
    Message { key: "change-abort-submit".into(), args: [].into() }
}

pub fn change_stepping() -> Message {
    Message { key: "change-stepping".into(), args: [].into() }
}

pub fn diff_scope() -> Message {
    Message { key: "diff-scope".into(), args: [].into() }
}

pub fn diff_scope_uncommitted() -> Message {
    Message { key: "diff-scope-uncommitted".into(), args: [].into() }
}

pub fn diff_scope_staged() -> Message {
    Message { key: "diff-scope-staged".into(), args: [].into() }
}

pub fn diff_scope_unstaged() -> Message {
    Message { key: "diff-scope-unstaged".into(), args: [].into() }
}

pub fn diff_scope_base() -> Message {
    Message { key: "diff-scope-base".into(), args: [].into() }
}

pub fn diff_scope_branch(arg_branch: Arg) -> Message {
    Message { key: "diff-scope-branch".into(), args: [("branch".into(), arg_branch)].into() }
}

pub fn diff_scope_committed() -> Message {
    Message { key: "diff-scope-committed".into(), args: [].into() }
}

pub fn diff_scope_commit(arg_commit: Arg) -> Message {
    Message { key: "diff-scope-commit".into(), args: [("commit".into(), arg_commit)].into() }
}

pub fn diff_scope_commits() -> Message {
    Message { key: "diff-scope-commits".into(), args: [].into() }
}

pub fn diff_none() -> Message {
    Message { key: "diff-none".into(), args: [].into() }
}

pub fn diff_files(arg_count: Arg) -> Message {
    Message { key: "diff-files".into(), args: [("count".into(), arg_count)].into() }
}

pub fn diff_menu() -> Message {
    Message { key: "diff-menu".into(), args: [].into() }
}

pub fn diff_inline() -> Message {
    Message { key: "diff-inline".into(), args: [].into() }
}

pub fn diff_split() -> Message {
    Message { key: "diff-split".into(), args: [].into() }
}

pub fn diff_wrap() -> Message {
    Message { key: "diff-wrap".into(), args: [].into() }
}

pub fn diff_spaces() -> Message {
    Message { key: "diff-spaces".into(), args: [].into() }
}

pub fn diff_tests() -> Message {
    Message { key: "diff-tests".into(), args: [].into() }
}

pub fn diff_beside() -> Message {
    Message { key: "diff-beside".into(), args: [].into() }
}

pub fn diff_find() -> Message {
    Message { key: "diff-find".into(), args: [].into() }
}

pub fn diff_find_previous() -> Message {
    Message { key: "diff-find-previous".into(), args: [].into() }
}

pub fn diff_find_next() -> Message {
    Message { key: "diff-find-next".into(), args: [].into() }
}

pub fn diff_sort_code() -> Message {
    Message { key: "diff-sort-code".into(), args: [].into() }
}

pub fn diff_sort_test() -> Message {
    Message { key: "diff-sort-test".into(), args: [].into() }
}

pub fn diff_sort_generated() -> Message {
    Message { key: "diff-sort-generated".into(), args: [].into() }
}

pub fn diff_sort_amount(arg_added: Arg, arg_deleted: Arg, arg_sort: Arg) -> Message {
    Message { key: "diff-sort-amount".into(), args: [("added".into(), arg_added), ("deleted".into(), arg_deleted), ("sort".into(), arg_sort)].into() }
}

pub fn diff_fold_all() -> Message {
    Message { key: "diff-fold-all".into(), args: [].into() }
}

pub fn diff_unfold_all() -> Message {
    Message { key: "diff-unfold-all".into(), args: [].into() }
}

pub fn diff_fold(arg_file: Arg) -> Message {
    Message { key: "diff-fold".into(), args: [("file".into(), arg_file)].into() }
}

pub fn diff_unfold(arg_file: Arg) -> Message {
    Message { key: "diff-unfold".into(), args: [("file".into(), arg_file)].into() }
}

pub fn diff_next() -> Message {
    Message { key: "diff-next".into(), args: [].into() }
}

pub fn diff_previous() -> Message {
    Message { key: "diff-previous".into(), args: [].into() }
}

pub fn diff_gap(arg_count: Arg) -> Message {
    Message { key: "diff-gap".into(), args: [("count".into(), arg_count)].into() }
}

pub fn diff_gap_rest() -> Message {
    Message { key: "diff-gap-rest".into(), args: [].into() }
}

pub fn diff_gap_above(arg_count: Arg) -> Message {
    Message { key: "diff-gap-above".into(), args: [("count".into(), arg_count)].into() }
}

pub fn diff_gap_below(arg_count: Arg) -> Message {
    Message { key: "diff-gap-below".into(), args: [("count".into(), arg_count)].into() }
}

pub fn diff_gap_sealed() -> Message {
    Message { key: "diff-gap-sealed".into(), args: [].into() }
}

pub fn diff_large() -> Message {
    Message { key: "diff-large".into(), args: [].into() }
}

pub fn diff_large_show() -> Message {
    Message { key: "diff-large-show".into(), args: [].into() }
}

pub fn diff_failed() -> Message {
    Message { key: "diff-failed".into(), args: [].into() }
}

pub fn diff_cut() -> Message {
    Message { key: "diff-cut".into(), args: [].into() }
}

pub fn diff_binary() -> Message {
    Message { key: "diff-binary".into(), args: [].into() }
}

pub fn diff_before() -> Message {
    Message { key: "diff-before".into(), args: [].into() }
}

pub fn diff_after() -> Message {
    Message { key: "diff-after".into(), args: [].into() }
}

pub fn diff_picture(arg_height: Arg, arg_side: Arg, arg_width: Arg) -> Message {
    Message { key: "diff-picture".into(), args: [("height".into(), arg_height), ("side".into(), arg_side), ("width".into(), arg_width)].into() }
}

pub fn diff_same() -> Message {
    Message { key: "diff-same".into(), args: [].into() }
}

pub fn diff_modes(arg_after: Arg, arg_before: Arg) -> Message {
    Message { key: "diff-modes".into(), args: [("after".into(), arg_after), ("before".into(), arg_before)].into() }
}

pub fn diff_no_newline() -> Message {
    Message { key: "diff-no-newline".into(), args: [].into() }
}

pub fn diff_view() -> Message {
    Message { key: "diff-view".into(), args: [].into() }
}

pub fn diff_edit(arg_file: Arg) -> Message {
    Message { key: "diff-edit".into(), args: [("file".into(), arg_file)].into() }
}

pub fn diff_viewed() -> Message {
    Message { key: "diff-viewed".into(), args: [].into() }
}

pub fn history_list() -> Message {
    Message { key: "history-list".into(), args: [].into() }
}

pub fn history_scope() -> Message {
    Message { key: "history-scope".into(), args: [].into() }
}

pub fn history_own() -> Message {
    Message { key: "history-own".into(), args: [].into() }
}

pub fn history_all() -> Message {
    Message { key: "history-all".into(), args: [].into() }
}

pub fn history_no_commits() -> Message {
    Message { key: "history-no-commits".into(), args: [].into() }
}

pub fn history_more() -> Message {
    Message { key: "history-more".into(), args: [].into() }
}

pub fn history_menu(arg_commit: Arg) -> Message {
    Message { key: "history-menu".into(), args: [("commit".into(), arg_commit)].into() }
}

pub fn history_details() -> Message {
    Message { key: "history-details".into(), args: [].into() }
}

pub fn history_branch() -> Message {
    Message { key: "history-branch".into(), args: [].into() }
}

pub fn history_branch_title(arg_commit: Arg) -> Message {
    Message { key: "history-branch-title".into(), args: [("commit".into(), arg_commit)].into() }
}

pub fn history_branch_name() -> Message {
    Message { key: "history-branch-name".into(), args: [].into() }
}

pub fn history_switch(arg_branch: Arg) -> Message {
    Message { key: "history-switch".into(), args: [("branch".into(), arg_branch)].into() }
}

pub fn history_switch_title(arg_branch: Arg) -> Message {
    Message { key: "history-switch-title".into(), args: [("branch".into(), arg_branch)].into() }
}

pub fn history_detach() -> Message {
    Message { key: "history-detach".into(), args: [].into() }
}

pub fn history_detach_title(arg_commit: Arg) -> Message {
    Message { key: "history-detach-title".into(), args: [("commit".into(), arg_commit)].into() }
}

pub fn history_detach_detail() -> Message {
    Message { key: "history-detach-detail".into(), args: [].into() }
}

pub fn history_detach_submit() -> Message {
    Message { key: "history-detach-submit".into(), args: [].into() }
}

pub fn history_pick() -> Message {
    Message { key: "history-pick".into(), args: [].into() }
}

pub fn history_pick_title(arg_commit: Arg) -> Message {
    Message { key: "history-pick-title".into(), args: [("commit".into(), arg_commit)].into() }
}

pub fn history_pick_detail(arg_branch: Arg) -> Message {
    Message { key: "history-pick-detail".into(), args: [("branch".into(), arg_branch)].into() }
}

pub fn history_pick_submit() -> Message {
    Message { key: "history-pick-submit".into(), args: [].into() }
}

pub fn history_undo() -> Message {
    Message { key: "history-undo".into(), args: [].into() }
}

pub fn history_undo_title(arg_commit: Arg) -> Message {
    Message { key: "history-undo-title".into(), args: [("commit".into(), arg_commit)].into() }
}

pub fn history_undo_detail(arg_branch: Arg) -> Message {
    Message { key: "history-undo-detail".into(), args: [("branch".into(), arg_branch)].into() }
}

pub fn history_undo_submit() -> Message {
    Message { key: "history-undo-submit".into(), args: [].into() }
}

pub fn history_copy_id() -> Message {
    Message { key: "history-copy-id".into(), args: [].into() }
}

pub fn history_copy_message() -> Message {
    Message { key: "history-copy-message".into(), args: [].into() }
}

pub fn history_explain() -> Message {
    Message { key: "history-explain".into(), args: [].into() }
}

pub fn history_explain_request(arg_commit: Arg, arg_subject: Arg) -> Message {
    Message { key: "history-explain-request".into(), args: [("commit".into(), arg_commit), ("subject".into(), arg_subject)].into() }
}

pub fn note_on(arg_range: Arg) -> Message {
    Message { key: "note-on".into(), args: [("range".into(), arg_range)].into() }
}

pub fn note_lost(arg_range: Arg) -> Message {
    Message { key: "note-lost".into(), args: [("range".into(), arg_range)].into() }
}

pub fn note_sent() -> Message {
    Message { key: "note-sent".into(), args: [].into() }
}

pub fn note_edit() -> Message {
    Message { key: "note-edit".into(), args: [].into() }
}

pub fn note_remove() -> Message {
    Message { key: "note-remove".into(), args: [].into() }
}

pub fn note_text() -> Message {
    Message { key: "note-text".into(), args: [].into() }
}

pub fn note_hint() -> Message {
    Message { key: "note-hint".into(), args: [].into() }
}

pub fn note_add() -> Message {
    Message { key: "note-add".into(), args: [].into() }
}

pub fn note_save() -> Message {
    Message { key: "note-save".into(), args: [].into() }
}

pub fn note_menu(arg_count: Arg) -> Message {
    Message { key: "note-menu".into(), args: [("count".into(), arg_count)].into() }
}

pub fn note_list() -> Message {
    Message { key: "note-list".into(), args: [].into() }
}

pub fn note_send(arg_name: Arg) -> Message {
    Message { key: "note-send".into(), args: [("name".into(), arg_name)].into() }
}

pub fn note_send_new(arg_name: Arg) -> Message {
    Message { key: "note-send-new".into(), args: [("name".into(), arg_name)].into() }
}

pub fn note_send_chat(arg_name: Arg) -> Message {
    Message { key: "note-send-chat".into(), args: [("name".into(), arg_name)].into() }
}

pub fn note_remove_sent() -> Message {
    Message { key: "note-remove-sent".into(), args: [].into() }
}

pub fn note_request() -> Message {
    Message { key: "note-request".into(), args: [].into() }
}

pub fn note_removed(arg_place: Arg) -> Message {
    Message { key: "note-removed".into(), args: [("place".into(), arg_place)].into() }
}

pub fn terminal_input() -> Message {
    Message { key: "terminal-input".into(), args: [].into() }
}

pub fn terminal_none() -> Message {
    Message { key: "terminal-none".into(), args: [].into() }
}

pub fn terminal_no_project() -> Message {
    Message { key: "terminal-no-project".into(), args: [].into() }
}

pub fn terminal_no_task() -> Message {
    Message { key: "terminal-no-task".into(), args: [].into() }
}

pub fn link_menu() -> Message {
    Message { key: "link-menu".into(), args: [].into() }
}

pub fn link_inside() -> Message {
    Message { key: "link-inside".into(), args: [].into() }
}

pub fn link_outside() -> Message {
    Message { key: "link-outside".into(), args: [].into() }
}

pub fn link_copy() -> Message {
    Message { key: "link-copy".into(), args: [].into() }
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

pub fn find_previous() -> Message {
    Message { key: "find-previous".into(), args: [].into() }
}

pub fn find_next() -> Message {
    Message { key: "find-next".into(), args: [].into() }
}

pub fn find_invalid() -> Message {
    Message { key: "find-invalid".into(), args: [].into() }
}

pub fn find_case() -> Message {
    Message { key: "find-case".into(), args: [].into() }
}

pub fn find_word() -> Message {
    Message { key: "find-word".into(), args: [].into() }
}

pub fn find_regex() -> Message {
    Message { key: "find-regex".into(), args: [].into() }
}

pub fn find_instead() -> Message {
    Message { key: "find-instead".into(), args: [].into() }
}

pub fn find_replace() -> Message {
    Message { key: "find-replace".into(), args: [].into() }
}

pub fn find_replace_all() -> Message {
    Message { key: "find-replace-all".into(), args: [].into() }
}

pub fn find_replace_toggle() -> Message {
    Message { key: "find-replace-toggle".into(), args: [].into() }
}

pub fn find_newer() -> Message {
    Message { key: "find-newer".into(), args: [].into() }
}

pub fn terminal_menu() -> Message {
    Message { key: "terminal-menu".into(), args: [].into() }
}

pub fn terminal_copy_name(arg_tab: Arg) -> Message {
    Message { key: "terminal-copy-name".into(), args: [("tab".into(), arg_tab)].into() }
}

pub fn terminal_restored() -> Message {
    Message { key: "terminal-restored".into(), args: [].into() }
}

pub fn terminal_save() -> Message {
    Message { key: "terminal-save".into(), args: [].into() }
}

pub fn terminal_save_name(arg_tab: Arg) -> Message {
    Message { key: "terminal-save-name".into(), args: [("tab".into(), arg_tab)].into() }
}

pub fn terminal_reset_detail() -> Message {
    Message { key: "terminal-reset-detail".into(), args: [].into() }
}

pub fn terminal_link(arg_link: Arg) -> Message {
    Message { key: "terminal-link".into(), args: [("link".into(), arg_link)].into() }
}

pub fn terminal_lost() -> Message {
    Message { key: "terminal-lost".into(), args: [].into() }
}

pub fn terminal_ended() -> Message {
    Message { key: "terminal-ended".into(), args: [].into() }
}

pub fn terminal_reopen() -> Message {
    Message { key: "terminal-reopen".into(), args: [].into() }
}

pub fn terminal_replace() -> Message {
    Message { key: "terminal-replace".into(), args: [].into() }
}

pub fn cli_not_running() -> Message {
    Message { key: "cli-not-running".into(), args: [].into() }
}

pub fn cli_misused(arg_name: Arg, arg_words: Arg) -> Message {
    Message { key: "cli-misused".into(), args: [("name".into(), arg_name), ("words".into(), arg_words)].into() }
}

pub fn cli_usage(arg_name: Arg) -> Message {
    Message { key: "cli-usage".into(), args: [("name".into(), arg_name)].into() }
}

pub fn cli_no_task() -> Message {
    Message { key: "cli-no-task".into(), args: [].into() }
}

pub fn cli_no_tab() -> Message {
    Message { key: "cli-no-tab".into(), args: [].into() }
}

pub fn cli_plugins() -> Message {
    Message { key: "cli-plugins".into(), args: [].into() }
}

pub fn error_plugin_unknown(arg_plugin: Arg) -> Message {
    Message { key: "error-plugin-unknown".into(), args: [("plugin".into(), arg_plugin)].into() }
}

pub fn error_plugin_off(arg_plugin: Arg) -> Message {
    Message { key: "error-plugin-off".into(), args: [("plugin".into(), arg_plugin)].into() }
}

pub fn error_plugin_broken(arg_detail: Arg, arg_plugin: Arg) -> Message {
    Message { key: "error-plugin-broken".into(), args: [("detail".into(), arg_detail), ("plugin".into(), arg_plugin)].into() }
}

pub fn error_plugin_failed(arg_command: Arg, arg_detail: Arg) -> Message {
    Message { key: "error-plugin-failed".into(), args: [("command".into(), arg_command), ("detail".into(), arg_detail)].into() }
}

pub fn error_writer_none() -> Message {
    Message { key: "error-writer-none".into(), args: [].into() }
}

pub fn error_writer_silent(arg_name: Arg) -> Message {
    Message { key: "error-writer-silent".into(), args: [("name".into(), arg_name)].into() }
}

pub fn error_config_shared(arg_key: Arg) -> Message {
    Message { key: "error-config-shared".into(), args: [("key".into(), arg_key)].into() }
}

pub fn error_secret(arg_detail: Arg) -> Message {
    Message { key: "error-secret".into(), args: [("detail".into(), arg_detail)].into() }
}

pub fn error_config_project(arg_key: Arg) -> Message {
    Message { key: "error-config-project".into(), args: [("key".into(), arg_key)].into() }
}

pub fn error_command_unknown(arg_command: Arg) -> Message {
    Message { key: "error-command-unknown".into(), args: [("command".into(), arg_command)].into() }
}

pub fn error_command_page_only(arg_command: Arg) -> Message {
    Message { key: "error-command-page-only".into(), args: [("command".into(), arg_command)].into() }
}

pub fn error_command_arguments(arg_command: Arg) -> Message {
    Message { key: "error-command-arguments".into(), args: [("command".into(), arg_command)].into() }
}

pub fn error_tab_unknown(arg_tab: Arg) -> Message {
    Message { key: "error-tab-unknown".into(), args: [("tab".into(), arg_tab)].into() }
}

pub fn error_tab_elsewhere() -> Message {
    Message { key: "error-tab-elsewhere".into(), args: [].into() }
}

pub fn error_tab_data() -> Message {
    Message { key: "error-tab-data".into(), args: [].into() }
}

pub fn error_tab_kind(arg_kind: Arg) -> Message {
    Message { key: "error-tab-kind".into(), args: [("kind".into(), arg_kind)].into() }
}

pub fn error_tab_not_terminal(arg_kind: Arg, arg_tab: Arg) -> Message {
    Message { key: "error-tab-not-terminal".into(), args: [("kind".into(), arg_kind), ("tab".into(), arg_tab)].into() }
}

pub fn error_tab_not_browser(arg_tab: Arg) -> Message {
    Message { key: "error-tab-not-browser".into(), args: [("tab".into(), arg_tab)].into() }
}

pub fn error_browser_address(arg_url: Arg) -> Message {
    Message { key: "error-browser-address".into(), args: [("url".into(), arg_url)].into() }
}

pub fn error_page_empty(arg_tab: Arg) -> Message {
    Message { key: "error-page-empty".into(), args: [("tab".into(), arg_tab)].into() }
}

pub fn error_page_asking(arg_site: Arg, arg_text: Arg) -> Message {
    Message { key: "error-page-asking".into(), args: [("site".into(), arg_site), ("text".into(), arg_text)].into() }
}

pub fn error_page_asking_login(arg_site: Arg) -> Message {
    Message { key: "error-page-asking-login".into(), args: [("site".into(), arg_site)].into() }
}

pub fn error_page_asking_wish(arg_site: Arg) -> Message {
    Message { key: "error-page-asking-wish".into(), args: [("site".into(), arg_site)].into() }
}

pub fn error_page_permission() -> Message {
    Message { key: "error-page-permission".into(), args: [].into() }
}

pub fn error_page_gone() -> Message {
    Message { key: "error-page-gone".into(), args: [].into() }
}

pub fn error_page_nothing() -> Message {
    Message { key: "error-page-nothing".into(), args: [].into() }
}

pub fn error_page_selector() -> Message {
    Message { key: "error-page-selector".into(), args: [].into() }
}

pub fn error_page_hidden() -> Message {
    Message { key: "error-page-hidden".into(), args: [].into() }
}

pub fn error_page_disabled() -> Message {
    Message { key: "error-page-disabled".into(), args: [].into() }
}

pub fn error_page_untypable() -> Message {
    Message { key: "error-page-untypable".into(), args: [].into() }
}

pub fn error_page_fileless() -> Message {
    Message { key: "error-page-fileless".into(), args: [].into() }
}

pub fn error_page_filing() -> Message {
    Message { key: "error-page-filing".into(), args: [].into() }
}

pub fn error_page_native() -> Message {
    Message { key: "error-page-native".into(), args: [].into() }
}

pub fn error_page_far() -> Message {
    Message { key: "error-page-far".into(), args: [].into() }
}

pub fn error_page_choice() -> Message {
    Message { key: "error-page-choice".into(), args: [].into() }
}

pub fn error_page_covered(arg_over: Arg) -> Message {
    Message { key: "error-page-covered".into(), args: [("over".into(), arg_over)].into() }
}

pub fn error_page_key() -> Message {
    Message { key: "error-page-key".into(), args: [].into() }
}

pub fn error_page_silent() -> Message {
    Message { key: "error-page-silent".into(), args: [].into() }
}

pub fn error_page_script(arg_detail: Arg) -> Message {
    Message { key: "error-page-script".into(), args: [("detail".into(), arg_detail)].into() }
}

pub fn error_page_download(arg_download: Arg) -> Message {
    Message { key: "error-page-download".into(), args: [("download".into(), arg_download)].into() }
}

pub fn error_page_profile(arg_profile: Arg) -> Message {
    Message { key: "error-page-profile".into(), args: [("profile".into(), arg_profile)].into() }
}

pub fn error_page_automation() -> Message {
    Message { key: "error-page-automation".into(), args: [].into() }
}

pub fn error_page_size(arg_size: Arg) -> Message {
    Message { key: "error-page-size".into(), args: [("size".into(), arg_size)].into() }
}

pub fn error_page_fit() -> Message {
    Message { key: "error-page-fit".into(), args: [].into() }
}

pub fn error_page_late() -> Message {
    Message { key: "error-page-late".into(), args: [].into() }
}

pub fn error_page_file(arg_path: Arg) -> Message {
    Message { key: "error-page-file".into(), args: [("path".into(), arg_path)].into() }
}

pub fn error_page_no_notes() -> Message {
    Message { key: "error-page-no-notes".into(), args: [].into() }
}

pub fn error_tab_label(arg_tab: Arg) -> Message {
    Message { key: "error-tab-label".into(), args: [("tab".into(), arg_tab)].into() }
}

pub fn error_tab_full_screen(arg_tab: Arg) -> Message {
    Message { key: "error-tab-full-screen".into(), args: [("tab".into(), arg_tab)].into() }
}

pub fn error_tab_agent(arg_tab: Arg) -> Message {
    Message { key: "error-tab-agent".into(), args: [("tab".into(), arg_tab)].into() }
}

pub fn error_tab_blocked(arg_tab: Arg) -> Message {
    Message { key: "error-tab-blocked".into(), args: [("tab".into(), arg_tab)].into() }
}

pub fn error_tab_writing(arg_tab: Arg) -> Message {
    Message { key: "error-tab-writing".into(), args: [("tab".into(), arg_tab)].into() }
}

pub fn error_agent_unknown(arg_plugin: Arg) -> Message {
    Message { key: "error-agent-unknown".into(), args: [("plugin".into(), arg_plugin)].into() }
}

pub fn error_tab_border(arg_tab: Arg) -> Message {
    Message { key: "error-tab-border".into(), args: [("tab".into(), arg_tab)].into() }
}

pub fn error_unsaved(arg_files: Arg) -> Message {
    Message { key: "error-unsaved".into(), args: [("files".into(), arg_files)].into() }
}

pub fn error_chat_unknown(arg_chat: Arg) -> Message {
    Message { key: "error-chat-unknown".into(), args: [("chat".into(), arg_chat)].into() }
}

pub fn error_chat_agent(arg_agent: Arg) -> Message {
    Message { key: "error-chat-agent".into(), args: [("agent".into(), arg_agent)].into() }
}

pub fn error_chat_no_agent() -> Message {
    Message { key: "error-chat-no-agent".into(), args: [].into() }
}

pub fn error_chat_blank() -> Message {
    Message { key: "error-chat-blank".into(), args: [].into() }
}

pub fn error_chat_not_asking() -> Message {
    Message { key: "error-chat-not-asking".into(), args: [].into() }
}

pub fn error_chat_answer() -> Message {
    Message { key: "error-chat-answer".into(), args: [].into() }
}

pub fn error_chat_option(arg_option: Arg) -> Message {
    Message { key: "error-chat-option".into(), args: [("option".into(), arg_option)].into() }
}

pub fn error_chat_value() -> Message {
    Message { key: "error-chat-value".into(), args: [].into() }
}

pub fn error_chat_secret(arg_detail: Arg) -> Message {
    Message { key: "error-chat-secret".into(), args: [("detail".into(), arg_detail)].into() }
}

pub fn error_chat_secret_refused() -> Message {
    Message { key: "error-chat-secret-refused".into(), args: [].into() }
}

pub fn error_chat_not_waiting() -> Message {
    Message { key: "error-chat-not-waiting".into(), args: [].into() }
}

pub fn error_chat_busy() -> Message {
    Message { key: "error-chat-busy".into(), args: [].into() }
}

pub fn error_chat_unable() -> Message {
    Message { key: "error-chat-unable".into(), args: [].into() }
}

pub fn error_chat_unrecorded() -> Message {
    Message { key: "error-chat-unrecorded".into(), args: [].into() }
}

pub fn error_chat_stale() -> Message {
    Message { key: "error-chat-stale".into(), args: [].into() }
}

pub fn error_chat_folder_busy() -> Message {
    Message { key: "error-chat-folder-busy".into(), args: [].into() }
}

pub fn error_chat_file(arg_path: Arg) -> Message {
    Message { key: "error-chat-file".into(), args: [("path".into(), arg_path)].into() }
}

pub fn error_chat_image() -> Message {
    Message { key: "error-chat-image".into(), args: [].into() }
}

pub fn error_chat_no_images() -> Message {
    Message { key: "error-chat-no-images".into(), args: [].into() }
}

pub fn error_chat_too_many(arg_count: Arg) -> Message {
    Message { key: "error-chat-too-many".into(), args: [("count".into(), arg_count)].into() }
}

pub fn error_chat_not_shelved() -> Message {
    Message { key: "error-chat-not-shelved".into(), args: [].into() }
}

pub fn error_chat_too_long(arg_size: Arg) -> Message {
    Message { key: "error-chat-too-long".into(), args: [("size".into(), arg_size)].into() }
}

pub fn error_chat_too_large(arg_size: Arg) -> Message {
    Message { key: "error-chat-too-large".into(), args: [("size".into(), arg_size)].into() }
}

pub fn error_busy() -> Message {
    Message { key: "error-busy".into(), args: [].into() }
}

pub fn error_project_tasks(arg_count: Arg) -> Message {
    Message { key: "error-project-tasks".into(), args: [("count".into(), arg_count)].into() }
}

pub fn error_task_chats(arg_count: Arg) -> Message {
    Message { key: "error-task-chats".into(), args: [("count".into(), arg_count)].into() }
}

pub fn error_project_known(arg_path: Arg) -> Message {
    Message { key: "error-project-known".into(), args: [("path".into(), arg_path)].into() }
}

pub fn error_project_unknown(arg_project: Arg) -> Message {
    Message { key: "error-project-unknown".into(), args: [("project".into(), arg_project)].into() }
}

pub fn error_project_outside(arg_folder: Arg) -> Message {
    Message { key: "error-project-outside".into(), args: [("folder".into(), arg_folder)].into() }
}

pub fn error_project_icon(arg_path: Arg) -> Message {
    Message { key: "error-project-icon".into(), args: [("path".into(), arg_path)].into() }
}

pub fn error_background(arg_path: Arg) -> Message {
    Message { key: "error-background".into(), args: [("path".into(), arg_path)].into() }
}

pub fn error_config_unknown(arg_key: Arg) -> Message {
    Message { key: "error-config-unknown".into(), args: [("key".into(), arg_key)].into() }
}

pub fn error_config_value(arg_key: Arg, arg_value: Arg) -> Message {
    Message { key: "error-config-value".into(), args: [("key".into(), arg_key), ("value".into(), arg_value)].into() }
}

pub fn error_config_choice(arg_choices: Arg, arg_key: Arg, arg_value: Arg) -> Message {
    Message { key: "error-config-choice".into(), args: [("choices".into(), arg_choices), ("key".into(), arg_key), ("value".into(), arg_value)].into() }
}

pub fn error_quick_unknown(arg_name: Arg) -> Message {
    Message { key: "error-quick-unknown".into(), args: [("name".into(), arg_name)].into() }
}

pub fn error_quick_unseen(arg_name: Arg) -> Message {
    Message { key: "error-quick-unseen".into(), args: [("name".into(), arg_name)].into() }
}

pub fn error_quick_changed(arg_name: Arg) -> Message {
    Message { key: "error-quick-changed".into(), args: [("name".into(), arg_name)].into() }
}

pub fn error_quick_blank() -> Message {
    Message { key: "error-quick-blank".into(), args: [].into() }
}

pub fn error_quick_file(arg_detail: Arg, arg_path: Arg) -> Message {
    Message { key: "error-quick-file".into(), args: [("detail".into(), arg_detail), ("path".into(), arg_path)].into() }
}

pub fn error_shortcut_unreadable(arg_keys: Arg) -> Message {
    Message { key: "error-shortcut-unreadable".into(), args: [("keys".into(), arg_keys)].into() }
}

pub fn error_shortcut_input(arg_keys: Arg) -> Message {
    Message { key: "error-shortcut-input".into(), args: [("keys".into(), arg_keys)].into() }
}

pub fn error_shortcut_system(arg_keys: Arg) -> Message {
    Message { key: "error-shortcut-system".into(), args: [("keys".into(), arg_keys)].into() }
}

pub fn error_shortcut_taken(arg_by: Arg, arg_keys: Arg) -> Message {
    Message { key: "error-shortcut-taken".into(), args: [("by".into(), arg_by), ("keys".into(), arg_keys)].into() }
}

pub fn error_tab_ended(arg_tab: Arg) -> Message {
    Message { key: "error-tab-ended".into(), args: [("tab".into(), arg_tab)].into() }
}

pub fn error_select_none(arg_text: Arg) -> Message {
    Message { key: "error-select-none".into(), args: [("text".into(), arg_text)].into() }
}

pub fn error_select_many(arg_ids: Arg, arg_text: Arg) -> Message {
    Message { key: "error-select-many".into(), args: [("ids".into(), arg_ids), ("text".into(), arg_text)].into() }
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

pub fn error_task_state(arg_choices: Arg, arg_state: Arg) -> Message {
    Message { key: "error-task-state".into(), args: [("choices".into(), arg_choices), ("state".into(), arg_state)].into() }
}

pub fn error_task_note() -> Message {
    Message { key: "error-task-note".into(), args: [].into() }
}

pub fn error_task_parent() -> Message {
    Message { key: "error-task-parent".into(), args: [].into() }
}

pub fn error_length(arg_length: Arg) -> Message {
    Message { key: "error-length".into(), args: [("length".into(), arg_length)].into() }
}

pub fn error_task_making() -> Message {
    Message { key: "error-task-making".into(), args: [].into() }
}

pub fn error_task_housed(arg_folder: Arg) -> Message {
    Message { key: "error-task-housed".into(), args: [("folder".into(), arg_folder)].into() }
}

pub fn error_task_not_scratch() -> Message {
    Message { key: "error-task-not-scratch".into(), args: [].into() }
}

pub fn error_task_stopped() -> Message {
    Message { key: "error-task-stopped".into(), args: [].into() }
}

pub fn error_change_unmanaged() -> Message {
    Message { key: "error-change-unmanaged".into(), args: [].into() }
}

pub fn error_change_locked(arg_path: Arg) -> Message {
    Message { key: "error-change-locked".into(), args: [("path".into(), arg_path)].into() }
}

pub fn error_change_busy() -> Message {
    Message { key: "error-change-busy".into(), args: [].into() }
}

pub fn error_change_doing() -> Message {
    Message { key: "error-change-doing".into(), args: [].into() }
}

pub fn error_change_moved() -> Message {
    Message { key: "error-change-moved".into(), args: [].into() }
}

pub fn error_change_stopped() -> Message {
    Message { key: "error-change-stopped".into(), args: [].into() }
}

pub fn error_change_nothing() -> Message {
    Message { key: "error-change-nothing".into(), args: [].into() }
}

pub fn error_change_nameless() -> Message {
    Message { key: "error-change-nameless".into(), args: [].into() }
}

pub fn error_change_behind() -> Message {
    Message { key: "error-change-behind".into(), args: [].into() }
}

pub fn error_change_no_remote() -> Message {
    Message { key: "error-change-no-remote".into(), args: [].into() }
}

pub fn error_change_conflicted() -> Message {
    Message { key: "error-change-conflicted".into(), args: [].into() }
}

pub fn error_change_dirty() -> Message {
    Message { key: "error-change-dirty".into(), args: [].into() }
}

pub fn error_change_detached() -> Message {
    Message { key: "error-change-detached".into(), args: [].into() }
}

pub fn error_change_applied() -> Message {
    Message { key: "error-change-applied".into(), args: [].into() }
}

pub fn error_change_alone(arg_count: Arg) -> Message {
    Message { key: "error-change-alone".into(), args: [("count".into(), arg_count)].into() }
}

pub fn error_change_binary() -> Message {
    Message { key: "error-change-binary".into(), args: [].into() }
}

pub fn error_change_no_base() -> Message {
    Message { key: "error-change-no-base".into(), args: [].into() }
}

pub fn error_change_unknown(arg_name: Arg) -> Message {
    Message { key: "error-change-unknown".into(), args: [("name".into(), arg_name)].into() }
}

pub fn error_change_outside(arg_path: Arg) -> Message {
    Message { key: "error-change-outside".into(), args: [("path".into(), arg_path)].into() }
}

pub fn error_change_text() -> Message {
    Message { key: "error-change-text".into(), args: [].into() }
}

pub fn error_note_none() -> Message {
    Message { key: "error-note-none".into(), args: [].into() }
}

pub fn error_note_line(arg_path: Arg, arg_range: Arg) -> Message {
    Message { key: "error-note-line".into(), args: [("path".into(), arg_path), ("range".into(), arg_range)].into() }
}

pub fn error_note_unknown(arg_note: Arg) -> Message {
    Message { key: "error-note-unknown".into(), args: [("note".into(), arg_note)].into() }
}

pub fn error_note_recipient() -> Message {
    Message { key: "error-note-recipient".into(), args: [].into() }
}

pub fn error_change_overlaps(arg_files: Arg) -> Message {
    Message { key: "error-change-overlaps".into(), args: [("files".into(), arg_files)].into() }
}

pub fn error_change_failed(arg_detail: Arg) -> Message {
    Message { key: "error-change-failed".into(), args: [("detail".into(), arg_detail)].into() }
}

pub fn error_task_unprepared(arg_task: Arg) -> Message {
    Message { key: "error-task-unprepared".into(), args: [("task".into(), arg_task)].into() }
}

pub fn error_worktree_unavailable() -> Message {
    Message { key: "error-worktree-unavailable".into(), args: [].into() }
}

pub fn error_worktree_branch_name(arg_branch: Arg) -> Message {
    Message { key: "error-worktree-branch-name".into(), args: [("branch".into(), arg_branch)].into() }
}

pub fn error_worktree_branch_taken(arg_branch: Arg) -> Message {
    Message { key: "error-worktree-branch-taken".into(), args: [("branch".into(), arg_branch)].into() }
}

pub fn error_worktree_branch_in_use(arg_folder: Arg) -> Message {
    Message { key: "error-worktree-branch-in-use".into(), args: [("folder".into(), arg_folder)].into() }
}

pub fn error_worktree_base(arg_base: Arg) -> Message {
    Message { key: "error-worktree-base".into(), args: [("base".into(), arg_base)].into() }
}

pub fn error_worktree_not_committed(arg_folder: Arg) -> Message {
    Message { key: "error-worktree-not-committed".into(), args: [("folder".into(), arg_folder)].into() }
}

pub fn error_worktree_failed() -> Message {
    Message { key: "error-worktree-failed".into(), args: [].into() }
}

pub fn error_worktree_changed(arg_folder: Arg) -> Message {
    Message { key: "error-worktree-changed".into(), args: [("folder".into(), arg_folder)].into() }
}

pub fn error_worktree_detached(arg_folder: Arg) -> Message {
    Message { key: "error-worktree-detached".into(), args: [("folder".into(), arg_folder)].into() }
}

pub fn error_worktree_nested(arg_folder: Arg) -> Message {
    Message { key: "error-worktree-nested".into(), args: [("folder".into(), arg_folder)].into() }
}

pub fn error_worktree_submodule(arg_folder: Arg) -> Message {
    Message { key: "error-worktree-submodule".into(), args: [("folder".into(), arg_folder)].into() }
}

pub fn error_worktree_pinned(arg_folder: Arg) -> Message {
    Message { key: "error-worktree-pinned".into(), args: [("folder".into(), arg_folder)].into() }
}

pub fn error_worktree_away(arg_folder: Arg) -> Message {
    Message { key: "error-worktree-away".into(), args: [("folder".into(), arg_folder)].into() }
}

pub fn error_worktree_task(arg_folder: Arg, arg_task: Arg) -> Message {
    Message { key: "error-worktree-task".into(), args: [("folder".into(), arg_folder), ("task".into(), arg_task)].into() }
}

pub fn error_worktree_unknown(arg_folder: Arg) -> Message {
    Message { key: "error-worktree-unknown".into(), args: [("folder".into(), arg_folder)].into() }
}

pub fn error_worktree_stuck(arg_folder: Arg) -> Message {
    Message { key: "error-worktree-stuck".into(), args: [("folder".into(), arg_folder)].into() }
}

pub fn error_store_in_use() -> Message {
    Message { key: "error-store-in-use".into(), args: [].into() }
}

pub fn error_store_newer() -> Message {
    Message { key: "error-store-newer".into(), args: [].into() }
}

pub fn error_settings(arg_detail: Arg, arg_path: Arg) -> Message {
    Message { key: "error-settings".into(), args: [("detail".into(), arg_detail), ("path".into(), arg_path)].into() }
}

pub fn error_store_failed() -> Message {
    Message { key: "error-store-failed".into(), args: [].into() }
}

pub fn error_store_open(arg_path: Arg) -> Message {
    Message { key: "error-store-open".into(), args: [("path".into(), arg_path)].into() }
}

pub fn error_store_full() -> Message {
    Message { key: "error-store-full".into(), args: [].into() }
}

pub fn error_env_name(arg_name: Arg) -> Message {
    Message { key: "error-env-name".into(), args: [("name".into(), arg_name)].into() }
}

pub fn error_env_run(arg_detail: Arg, arg_name: Arg) -> Message {
    Message { key: "error-env-run".into(), args: [("detail".into(), arg_detail), ("name".into(), arg_name)].into() }
}

pub fn error_env_file(arg_path: Arg) -> Message {
    Message { key: "error-env-file".into(), args: [("path".into(), arg_path)].into() }
}

pub fn error_folder_missing(arg_path: Arg) -> Message {
    Message { key: "error-folder-missing".into(), args: [("path".into(), arg_path)].into() }
}

pub fn error_folder_exists(arg_path: Arg) -> Message {
    Message { key: "error-folder-exists".into(), args: [("path".into(), arg_path)].into() }
}

pub fn error_folder_name(arg_name: Arg) -> Message {
    Message { key: "error-folder-name".into(), args: [("name".into(), arg_name)].into() }
}

pub fn error_folder_make(arg_path: Arg) -> Message {
    Message { key: "error-folder-make".into(), args: [("path".into(), arg_path)].into() }
}

pub fn error_clone_address() -> Message {
    Message { key: "error-clone-address".into(), args: [].into() }
}

pub fn error_clone_refused() -> Message {
    Message { key: "error-clone-refused".into(), args: [].into() }
}

pub fn error_clone_unreachable() -> Message {
    Message { key: "error-clone-unreachable".into(), args: [].into() }
}

pub fn error_clone_failed() -> Message {
    Message { key: "error-clone-failed".into(), args: [].into() }
}

pub fn error_clone_stopped() -> Message {
    Message { key: "error-clone-stopped".into(), args: [].into() }
}

pub fn error_project_folder_missing(arg_path: Arg) -> Message {
    Message { key: "error-project-folder-missing".into(), args: [("path".into(), arg_path)].into() }
}

pub fn error_file_outside(arg_path: Arg) -> Message {
    Message { key: "error-file-outside".into(), args: [("path".into(), arg_path)].into() }
}

pub fn error_file_missing(arg_path: Arg) -> Message {
    Message { key: "error-file-missing".into(), args: [("path".into(), arg_path)].into() }
}

pub fn error_file_denied(arg_path: Arg) -> Message {
    Message { key: "error-file-denied".into(), args: [("path".into(), arg_path)].into() }
}

pub fn error_file_used(arg_path: Arg) -> Message {
    Message { key: "error-file-used".into(), args: [("path".into(), arg_path)].into() }
}

pub fn error_file_taken(arg_path: Arg) -> Message {
    Message { key: "error-file-taken".into(), args: [("path".into(), arg_path)].into() }
}

pub fn error_file_changed(arg_path: Arg) -> Message {
    Message { key: "error-file-changed".into(), args: [("path".into(), arg_path)].into() }
}

pub fn error_file_letter(arg_encoding: Arg, arg_letter: Arg) -> Message {
    Message { key: "error-file-letter".into(), args: [("encoding".into(), arg_encoding), ("letter".into(), arg_letter)].into() }
}

pub fn error_file_failed(arg_path: Arg) -> Message {
    Message { key: "error-file-failed".into(), args: [("path".into(), arg_path)].into() }
}

pub fn error_import(arg_app: Arg) -> Message {
    Message { key: "error-import".into(), args: [("app".into(), arg_app)].into() }
}

pub fn error_servers() -> Message {
    Message { key: "error-servers".into(), args: [].into() }
}

pub fn error_server_unknown(arg_port: Arg) -> Message {
    Message { key: "error-server-unknown".into(), args: [("port".into(), arg_port)].into() }
}

pub fn error_server_elsewhere(arg_port: Arg) -> Message {
    Message { key: "error-server-elsewhere".into(), args: [("port".into(), arg_port)].into() }
}

pub fn error_server_stuck(arg_port: Arg) -> Message {
    Message { key: "error-server-stuck".into(), args: [("port".into(), arg_port)].into() }
}

pub fn error_panel_unknown(arg_choices: Arg, arg_view: Arg) -> Message {
    Message { key: "error-panel-unknown".into(), args: [("choices".into(), arg_choices), ("view".into(), arg_view)].into() }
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

pub fn error_save_file(arg_path: Arg) -> Message {
    Message { key: "error-save-file".into(), args: [("path".into(), arg_path)].into() }
}

pub fn error_terminal_old() -> Message {
    Message { key: "error-terminal-old".into(), args: [].into() }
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

pub fn error_update_network() -> Message {
    Message { key: "error-update-network".into(), args: [].into() }
}

pub fn error_update_signature() -> Message {
    Message { key: "error-update-signature".into(), args: [].into() }
}

pub fn error_update_place() -> Message {
    Message { key: "error-update-place".into(), args: [].into() }
}

pub fn error_update_denied() -> Message {
    Message { key: "error-update-denied".into(), args: [].into() }
}

pub fn error_update_failed() -> Message {
    Message { key: "error-update-failed".into(), args: [].into() }
}

pub fn menu_about() -> Message {
    Message { key: "menu-about".into(), args: [].into() }
}

pub fn menu_welcome() -> Message {
    Message { key: "menu-welcome".into(), args: [].into() }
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

pub fn menu_task_new() -> Message {
    Message { key: "menu-task-new".into(), args: [].into() }
}

pub fn menu_project_add() -> Message {
    Message { key: "menu-project-add".into(), args: [].into() }
}

pub fn menu_project_clone() -> Message {
    Message { key: "menu-project-clone".into(), args: [].into() }
}

pub fn menu_project_new() -> Message {
    Message { key: "menu-project-new".into(), args: [].into() }
}

pub fn menu_quick_edit() -> Message {
    Message { key: "menu-quick-edit".into(), args: [].into() }
}

pub fn menu_pane_close() -> Message {
    Message { key: "menu-pane-close".into(), args: [].into() }
}

pub fn menu_file_open() -> Message {
    Message { key: "menu-file-open".into(), args: [].into() }
}

pub fn menu_file_save() -> Message {
    Message { key: "menu-file-save".into(), args: [].into() }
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

pub fn menu_screen_clear() -> Message {
    Message { key: "menu-screen-clear".into(), args: [].into() }
}

pub fn menu_terminal_reset() -> Message {
    Message { key: "menu-terminal-reset".into(), args: [].into() }
}

pub fn menu_panel_search() -> Message {
    Message { key: "menu-panel-search".into(), args: [].into() }
}

pub fn menu_pane() -> Message {
    Message { key: "menu-pane".into(), args: [].into() }
}

pub fn menu_sidebar() -> Message {
    Message { key: "menu-sidebar".into(), args: [].into() }
}

pub fn menu_task() -> Message {
    Message { key: "menu-task".into(), args: [].into() }
}

pub fn menu_task_rename() -> Message {
    Message { key: "menu-task-rename".into(), args: [].into() }
}

pub fn menu_task_pin() -> Message {
    Message { key: "menu-task-pin".into(), args: [].into() }
}

pub fn menu_task_archive() -> Message {
    Message { key: "menu-task-archive".into(), args: [].into() }
}

pub fn menu_task_snooze() -> Message {
    Message { key: "menu-task-snooze".into(), args: [].into() }
}

pub fn menu_task_unread() -> Message {
    Message { key: "menu-task-unread".into(), args: [].into() }
}

pub fn menu_task_note() -> Message {
    Message { key: "menu-task-note".into(), args: [].into() }
}

pub fn menu_task_stop() -> Message {
    Message { key: "menu-task-stop".into(), args: [].into() }
}

pub fn menu_task_back() -> Message {
    Message { key: "menu-task-back".into(), args: [].into() }
}

pub fn menu_task_forward() -> Message {
    Message { key: "menu-task-forward".into(), args: [].into() }
}

pub fn menu_task_reveal() -> Message {
    Message { key: "menu-task-reveal".into(), args: [].into() }
}

pub fn menu_projects_fold() -> Message {
    Message { key: "menu-projects-fold".into(), args: [].into() }
}

pub fn menu_task_up() -> Message {
    Message { key: "menu-task-up".into(), args: [].into() }
}

pub fn menu_task_remove() -> Message {
    Message { key: "menu-task-remove".into(), args: [].into() }
}

pub fn menu_task_down() -> Message {
    Message { key: "menu-task-down".into(), args: [].into() }
}

pub fn menu_palette() -> Message {
    Message { key: "menu-palette".into(), args: [].into() }
}

pub fn menu_zoom_in() -> Message {
    Message { key: "menu-zoom-in".into(), args: [].into() }
}

pub fn menu_zoom_out() -> Message {
    Message { key: "menu-zoom-out".into(), args: [].into() }
}

pub fn menu_zoom_reset() -> Message {
    Message { key: "menu-zoom-reset".into(), args: [].into() }
}

pub fn menu_split_right() -> Message {
    Message { key: "menu-split-right".into(), args: [].into() }
}

pub fn menu_split_down() -> Message {
    Message { key: "menu-split-down".into(), args: [].into() }
}

pub fn menu_focus_left() -> Message {
    Message { key: "menu-focus-left".into(), args: [].into() }
}

pub fn menu_focus_right() -> Message {
    Message { key: "menu-focus-right".into(), args: [].into() }
}

pub fn menu_focus_up() -> Message {
    Message { key: "menu-focus-up".into(), args: [].into() }
}

pub fn menu_focus_down() -> Message {
    Message { key: "menu-focus-down".into(), args: [].into() }
}

pub fn menu_pane_zoom() -> Message {
    Message { key: "menu-pane-zoom".into(), args: [].into() }
}

pub fn menu_pane_equalize() -> Message {
    Message { key: "menu-pane-equalize".into(), args: [].into() }
}

pub fn menu_panel() -> Message {
    Message { key: "menu-panel".into(), args: [].into() }
}

pub fn menu_panel_outline() -> Message {
    Message { key: "menu-panel-outline".into(), args: [].into() }
}

pub fn menu_panel_files() -> Message {
    Message { key: "menu-panel-files".into(), args: [].into() }
}

pub fn menu_panel_changes() -> Message {
    Message { key: "menu-panel-changes".into(), args: [].into() }
}

pub fn menu_panel_ports() -> Message {
    Message { key: "menu-panel-ports".into(), args: [].into() }
}

pub fn menu_history() -> Message {
    Message { key: "menu-history".into(), args: [].into() }
}

pub fn menu_file_changes() -> Message {
    Message { key: "menu-file-changes".into(), args: [].into() }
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

pub fn menu_tab_next() -> Message {
    Message { key: "menu-tab-next".into(), args: [].into() }
}

pub fn menu_tab_previous() -> Message {
    Message { key: "menu-tab-previous".into(), args: [].into() }
}

pub fn menu_tab_pick() -> Message {
    Message { key: "menu-tab-pick".into(), args: [].into() }
}

pub fn menu_tab_number(arg_number: Arg) -> Message {
    Message { key: "menu-tab-number".into(), args: [("number".into(), arg_number)].into() }
}

pub fn menu_tab_last() -> Message {
    Message { key: "menu-tab-last".into(), args: [].into() }
}

pub fn menu_task_next() -> Message {
    Message { key: "menu-task-next".into(), args: [].into() }
}

pub fn menu_task_previous() -> Message {
    Message { key: "menu-task-previous".into(), args: [].into() }
}

pub fn menu_worktrees() -> Message {
    Message { key: "menu-worktrees".into(), args: [].into() }
}

pub fn menu_terminals() -> Message {
    Message { key: "menu-terminals".into(), args: [].into() }
}

pub fn quit_chats_title(arg_count: Arg) -> Message {
    Message { key: "quit-chats-title".into(), args: [("count".into(), arg_count)].into() }
}

pub fn quit_chats_detail() -> Message {
    Message { key: "quit-chats-detail".into(), args: [].into() }
}

pub fn quit_again() -> Message {
    Message { key: "quit-again".into(), args: [].into() }
}

pub fn quit_submit() -> Message {
    Message { key: "quit-submit".into(), args: [].into() }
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
