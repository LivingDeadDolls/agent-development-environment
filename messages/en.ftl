app-name = { -app }
command-name = { -command }

activity-bar-label = Activity Bar
settings-open = Settings
settings-title = Settings
settings-pages = Settings categories
settings-page-general = General
settings-page-appearance = Appearance
settings-page-terminal = Terminal
settings-page-shortcuts = Shortcuts
settings-page-notifications = Notifications
settings-page-plugins = Plugins
settings-page-project = Project
settings-group-app = App
settings-group-more = Extensions
settings-group-project = Project
settings-scope = Apply settings to
settings-scope-all = All projects
settings-inherit-value = Inherit ({ $value })
settings-none = Not set
settings-on = On
settings-off = Off
settings-shortcuts-note = Click an item, then press the new keys.
settings-shortcut-press = Press keys
settings-shortcut-none = None
settings-shortcut-clear = Remove shortcut for “{ $title }”
settings-shortcut-reset = Reset “{ $title }” to default
settings-shortcut-taken = { $keys } is used by “{ $title }”
settings-project-note = These settings apply only to “{ $project }”. Everything else is under “All projects”.
settings-section-language = Language
settings-section-confirm = Confirmation
settings-section-tasks = Tasks
settings-section-file = Settings file
settings-section-cli = Command line
settings-section-update = Updates
settings-section-plugins = Installed
settings-section-plugins-builtin = Built-in
settings-section-plugin-settings = Settings
settings-section-plugin-commands = Commands
settings-section-plugin-themes = Themes
settings-section-start = Startup
settings-section-text = Text and display
settings-section-keys = Keyboard
settings-section-copy = Copy and paste
settings-unit-px = px
settings-unit-percent = %
settings-unit-times = ×
settings-unit-lines = lines
settings-language = Display language
settings-language-detail = Reopen the app to switch macOS dialogs too.
settings-language-system = Match macOS
settings-language-ja = 日本語
settings-language-en = English
settings-version = Version
settings-update-unavailable = Updates aren’t available in apps you build yourself.
settings-update-check = Check Now
settings-update-auto = Check automatically
settings-update-auto-detail = Checks for a new version when the app opens.
update-checking = Checking…
update-latest = You’re up to date.
update-found = Version { $version } is available.
update-open = Update…
update-title = Update to version { $version }?
update-detail = The app will reopen. Running commands keep going, but the work of chats stops partway. If nothing is running, the terminals may be cleared.
update-submit = Update
update-downloading = Downloading… { $percent }%
settings-confirm-close = Ask before closing a tab that’s running something
settings-archive-after = Archive quiet tasks automatically
settings-archive-after-detail = Pinned, unread, and working tasks stay in the list.
settings-archive-after-off = Never
settings-archive-after-days = After { $days } days
settings-states = Status names
settings-states-detail = Separate them with commas. Leave blank to use the four standard ones.
settings-file = config.toml
settings-file-detail = Your settings are saved in this file. If you edit it directly, changes apply when you return to this app.
settings-file-open = Open
settings-cli = Control from the command line
settings-cli-detail = Control tabs and settings from a terminal in this app.
settings-cli-help = { -command } help
settings-project-name = Display name
settings-project-icon = Icon
settings-project-icon-none = If none is chosen, an image from the folder or the first letter is shown.
settings-project-icon-choose = Choose…
settings-project-icon-remove = Remove
settings-plugin-add = Add a plugin
settings-plugin-add-detail = Put plugins in the folder. Only add plugins you trust.
settings-plugin-folder = Open Folder
settings-plugin-problem = There’s a mistake in plugin.toml: { $problem }
settings-plugins-none = None of the enabled plugins have per-project settings. You can enable plugins under “All projects”.
settings-plugin-back = Back to Plugins
settings-plugin-version = Version { $version }
settings-plugin-author = By { $author }
settings-plugin-command = { -command } { $plugin } { $command }
settings-plugin-files = Plugin files
settings-plugin-files-detail = To make changes, copy this plugin’s folder into the one you open from “Add a plugin”.
settings-section-notice-what = Notify me about (supported programs only, such as Claude Code)
settings-section-notice-how = How to notify
settings-notice-active = While using this app
settings-notice-inactive = While using other apps
settings-notice-in-app = In the app
settings-notice-system = macOS notification
settings-notice-both = Both
settings-notice-off = Off
settings-notice-sound = Play a sound
settings-notice-content = Show details
settings-notice-content-detail = Includes details such as what needs your approval.
settings-notice-badge = Show a count on the Dock icon
settings-notice-allow = Notification permission in macOS
settings-notice-allow-open = Open System Settings
settings-theme = Theme
settings-theme-system = Match system
settings-theme-light = Light
settings-theme-dark = Dark
settings-theme-for-light = In light mode
settings-theme-for-dark = In dark mode
settings-section-themes = Custom themes
settings-section-background = Background
settings-theme-custom = Custom { $number }
settings-theme-create = Create a theme
settings-theme-create-detail = Starts as a copy of the current theme.
settings-theme-create-submit = Create
settings-theme-edit = Edit
settings-theme-edit-name = Edit “{ $theme }”
settings-theme-back = Back to Appearance
settings-theme-name = Name
settings-theme-remove = Delete theme
settings-theme-remove-submit = Delete
settings-theme-remove-title = Delete “{ $theme }”?
settings-theme-remove-detail = If you’re using it, the app goes back to the standard theme.
settings-section-colors-app = App colors
settings-section-colors-terminal = Terminal colors
settings-color-background = Background
settings-color-panel = Terminal and dialog background
settings-color-raised = Button and selected row background
settings-color-text = Text
settings-color-muted = Secondary text
settings-color-line = Borders
settings-color-accent = Accent
settings-color-on-accent = Text on accent
settings-color-focus = Focus border
settings-color-blocked = “Needs input” mark
settings-color-done = “Done” mark
settings-color-error = Error
settings-color-match = Search matches
settings-color-match-current = Current search match
settings-color-black = Black
settings-color-red = Red
settings-color-green = Green
settings-color-yellow = Yellow
settings-color-blue = Blue
settings-color-magenta = Magenta
settings-color-cyan = Cyan
settings-color-white = White
settings-color-bright-black = Bright black
settings-color-bright-red = Bright red
settings-color-bright-green = Bright green
settings-color-bright-yellow = Bright yellow
settings-color-bright-blue = Bright blue
settings-color-bright-magenta = Bright magenta
settings-color-bright-cyan = Bright cyan
settings-color-bright-white = Bright white
settings-background = Background image
settings-background-none = PNG, JPEG, HEIC, WebP, and GIF are supported.
settings-background-choose = Choose…
settings-background-remove = Remove
settings-background-strength = Image opacity
settings-transparency = Window transparency
settings-transparency-detail = Shows a blurred view of what’s behind the window.
settings-zoom = Zoom
settings-zoom-detail = Scales the whole interface, including text and buttons.
settings-animation = Animations
settings-animation-detail = Smoothly animates button colors, arrows, and so on.
settings-marks = Status marks
settings-marks-dot = Dots
settings-marks-symbol = Symbols
settings-tab-names = Show names on tabs
settings-tab-names-detail = When this is off, tabs show only icons.
settings-dim = Dim unfocused tabs
settings-dim-detail = Makes it easy to see which tab you’re typing in when tabs are split.
settings-shell = Shell
settings-shell-detail = Used for terminals you open from now on. Leave blank to use your Mac login shell.
settings-shell-default = e.g. /bin/bash
settings-font = Font
settings-font-detail = Menlo is used if this is blank or the font isn’t found.
settings-font-default = Menlo
settings-font-size = Font size
settings-line-height = Line height
settings-padding = Padding
settings-padding-detail = Space between the terminal text and its edges.
settings-cursor = Cursor shape
settings-cursor-block = Block
settings-cursor-bar = Bar
settings-cursor-underline = Underline
settings-cursor-blink = Blink the cursor
settings-scrollback = Scrollback
settings-scrollback-detail = After you switch tabs or tasks, or reopen the app, about 5000 lines are kept.
settings-shift-enter = Shift+Enter inserts a new line
settings-shift-enter-detail = Adds a line in prompts such as Claude Code’s instead of sending. When this is off, it works like Enter.
settings-option = Use Option as Alt
settings-option-detail = Programs can use Option with letter keys as shortcuts. While this is on, you can’t type symbols with Option.
settings-yen = Type \ with the ¥ key
settings-yen-detail = On Japanese keyboards, the ¥ key types a backslash.
settings-copy-select = Copy on select
settings-paste-right = Paste on right-click
settings-paste-middle = Paste on middle-click
settings-trim = Trim indentation when copying
settings-trim-detail = Removes only the leading spaces that all selected lines share.
settings-program-copy = Allow programs to copy
settings-program-copy-detail = Lets programs in the terminal write to the clipboard (OSC 52), including over SSH. They can’t read it.

sidebar-label = Projects and tasks
sidebar-search = Search projects and tasks
sidebar-search-none = No matching projects or tasks
sidebar-show = Show Sidebar
sidebar-hide = Hide Sidebar
sidebar-pinned = Pinned
sidebar-snoozed = Snoozed
sidebar-archived = Archived
sidebar-more = Show { $count } More
sidebar-all = Tasks
sidebar-no-state = No status
sidebar-back = Back to the previous task
view-menu = List options
view-group = Group By
view-group-project = Project
view-group-state = Status
view-group-none = None
view-sort = Sort Tasks By
view-sort-manual = Manual
view-sort-name = Name
view-sort-recent = Recent Activity
view-sort-attention = Needs Attention
view-projects-sort = Sort Projects By
view-filter = Filter
view-filter-attention = Only Unread or Waiting
view-filter-running = Only Running
view-filter-worktree = Only with a Worktree
view-filter-mine = Hide Added from the CLI
view-projects = Projects to Show
view-items = Show on Cards
view-item-agents = Agents
view-item-plugins = Plugin Info
view-item-branch = Branch
view-item-ports = Ports
view-item-time = Last Activity
view-compact = Compact
view-fold-all = Collapse All
view-unfold-all = Expand All
view-filtering = Filtering ({ $count })
view-filter-clear = Clear
agents-idle = { $count } idle
task-children = { $count } under this
task-parent = Parent Task
task-parent-none = None
task-choose-children = Select Tasks Under It Too
time-now = now
project-group = Group
project-group-new = New Group…
project-group-leave = Remove from Group
project-group-title = Name of the group
project-group-label = Name
project-group-submit = OK
project-group-rename = Rename…
project-group-dissolve = Ungroup
project-hide = Hide from List
port-open = Open { $port }
port-copy = Copy Address
port-stop = End { $program }
sidebar-rows-failed = Unavailable
project-add = Add Project
project-add-hint = Choose a folder to add as a project
task-new = New Task
task-project = Project
task-title = Task
task-title-example = Leave blank to use the title of the conversation inside
task-untitled = New Task
task-worktree = Create a worktree
task-branch = Branch name
task-branch-example = Leave blank to name it automatically
task-create = Create
task-creating = Creating…
task-worktree-incomplete = Some files listed in .worktreeinclude couldn’t be copied to the worktree. See log.txt for details.
task-worktree-stale = Couldn’t fetch the latest commits. The worktree was created from the last commit fetched.
task-menu = { $task } menu
task-rename = Rename
task-pin = Pin
task-unpin = Unpin
task-archive = Archive
task-restore = Unarchive
task-archive-named = Archive “{ $task }”
task-restore-named = Unarchive “{ $task }”
task-running = Running: { $programs }
task-unread = Mark as Unread
task-read = Mark as Read
task-unread-mark = Unread
task-mute = Mute Notifications
task-unmute = Unmute Notifications
task-muted-mark = Notifications muted
task-snooze = Snooze
task-snooze-hour = In 1 Hour
task-snooze-hours = In 3 Hours
task-snooze-evening = Today at 18:00
task-snooze-tomorrow = Tomorrow at 9:00
task-snooze-monday = Monday at 9:00
task-snooze-pick = Pick a Time…
task-snooze-open = Until It Needs You
task-snooze-title = Snooze until when?
task-snooze-time = Date and time
task-snoozed-until = Until { $time }
task-snoozed-open = Until it needs you
task-wake = Unsnooze
task-state = Status
task-state-none = None
task-state-todo = To do
task-state-in-progress = In progress
task-state-in-review = In review
task-state-done = Done
task-note = Note…
task-note-title = Note for “{ $task }”
task-note-label = Note
task-note-submit = Save
task-copy = Copy
task-copy-path = Folder Path
task-copy-name = Name
task-copy-number = Number
task-stop = End Terminals…
task-stop-title = { $count ->
    [1] End the terminals of “{ $task }”?
   *[other] End the terminals of { $count } tasks?
  }
task-stop-detail = Commands running inside end too. The tabs stay, and start with a new shell when you open them.
task-stop-submit = End
undo-archive = { $count ->
    [1] Archived
   *[other] Archived { $count } tasks
  }
undo-restore = { $count ->
    [1] Unarchived
   *[other] Unarchived { $count } tasks
  }
undo-pin = { $count ->
    [1] Pinned
   *[other] Pinned { $count } tasks
  }
undo-unpin = { $count ->
    [1] Unpinned
   *[other] Unpinned { $count } tasks
  }
undo-move = { $count ->
    [1] Moved
   *[other] Moved { $count } tasks
  }
undo-snooze = { $count ->
    [1] Snoozed
   *[other] Snoozed { $count } tasks
  }
undo-state = { $count ->
    [1] Changed the status
   *[other] Changed the status of { $count } tasks
  }
undo-parent = { $count ->
    [1] Changed the parent task
   *[other] Changed the parent task of { $count } tasks
  }
undo-running = Still running: { $programs }
undo-submit = Undo
task-remove = Delete…
task-remove-title = { $count ->
    [1] Delete “{ $task }”?
   *[other] Delete { $count } tasks?
  }
task-remove-detail = This deletes it along with its chats and ends its running terminals. The folder and files are kept.
task-remove-worktree = Delete the worktree too
task-remove-worktree-detail = This deletes it along with its chats and ends its running terminals. The worktree folder is deleted along with files Git doesn’t track, such as .env.
task-remove-submit = Delete
task-removing = Deleting…
project-fold = Collapse { $project }
project-unfold = Expand { $project }
project-menu = { $project } menu
project-remove = Remove from List…
project-remove-title = Remove “{ $project }” from the list?
project-remove-detail = { $count ->
    [0] The folder and files are kept.
    [one] This also deletes its { $count } task along with the chats and ends any running terminals. The folder and files are kept.
   *[other] This also deletes its { $count } tasks along with their chats and ends any running terminals. The folder and files are kept.
  }
project-remove-submit = Remove from List
dialog-cancel = Cancel
dialog-close = Close

tab-new = New Tab
tab-new-other = Open with a Plugin
tab-terminal = { $number ->
    [1] Terminal
   *[other] Terminal { $number }
  }
tab-command = { $number ->
    [1] { $command }
   *[other] { $command } { $number }
  }
tab-close = Close { $tab }
tab-list = Open tabs ({ $count })
notice-place = { $project } · { $task }
notice-open = Open
tab-working = Working
tab-blocked = Needs input
tab-done = Done
tab-error = Error
tab-menu = { $tab } menu
tab-split = Split Tab
group-close = Close Tab Group
group-close-title = Close the tab group?
tab-close-title = Close “{ $tab }”?
tab-close-detail = { $count ->
    [1] The command running in it will end too.
   *[other] All { $count } tabs will close, and any commands running in them will end.
  }
tab-close-submit = Close
tab-none = No tabs. Click “+” to open one.
page-missing = Couldn’t show “{ $page }”. Check that its plugin is enabled.
chat-asks-permission = [{ $number }] Asking for permission: { $what }
chat-asks-question = [{ $number }] Question: { $what }
chat-failed = Something went wrong: { $detail }
chat-new = New Chat
tab-chat = { $number ->
    [1] Chat
   *[other] Chat { $number }
  }
chat-missing = Chat not found
chat-welcome = What should { $agent } work on?
chat-past = Previous chats
chat-timeline = Conversation
chat-copy = Copy
chat-input = Message
chat-input-example = Type a message (Shift + Enter for a new line)
chat-agent = Agent
chat-mode = Mode
chat-send = Send
chat-send-later = Send After the Current Work
chat-stop = Stop
chat-stop-force = Force Stop
chat-queue = Waiting to be sent
chat-queue-back = Move Back to the Message Box
chat-starting = Starting
chat-stopping = Stopping
chat-took = { $minutes ->
    [0] { $seconds } sec
   *[other] { $minutes } min { $seconds } sec
  }
chat-work = { $count ->
    [one] { $count } step
   *[other] { $count } steps
  }
chat-thought = Thinking
chat-work-execute = Commands run
chat-work-edit = Files changed
chat-work-read = Files read
chat-work-search = Searches
chat-work-other = Other
chat-plan = To-do list ({ $done } of { $count } done)
chat-tool-failed = Failed
chat-tool-cancelled = Cancelled
chat-content-other = This can’t be shown ({ $kind })
chat-open-file = Open File
chat-permission-title = Allow this?
chat-permission-plan = Go ahead with this plan?
chat-permission-waiting = Waiting for permission
chat-permission-none = Permission request (ended without an answer)
chat-permission-allowed = Allowed: { $choice }
chat-permission-rejected = Rejected: { $choice }
chat-allow-once = Allow
chat-allow-always = Always allow
chat-reject-once = Reject
chat-reject-always = Always reject
chat-ask-more = { $count ->
    [one] { $count } more request is waiting
   *[other] { $count } more requests are waiting
  }
chat-question-submit = Answer
chat-question-skip = Continue Without Answering
chat-question-skipped = Continued without an answer
chat-end-stopped = Stopped
chat-end-limit = Stopped partway because the agent reached a limit
chat-end-refused = The agent declined this request
chat-end-failed = Ended with an error
chat-end-closed = Ended partway. Send a message to continue where it left off.
chat-note-fresh = The agent couldn’t load the earlier conversation, so this continues as a new one
chat-note-unset = Couldn’t set “{ $name }” to { $value }
chat-setup-title = Install what’s needed to chat with { $agent }
chat-setup-submit = Install
chat-setup-busy = Installing…
chat-auth-title = You’re not signed in to { $agent }
chat-auth-detail = Start { $agent } in a terminal and sign in, then try again
chat-version-title = This version of { $agent } isn’t supported
chat-problem-title = Couldn’t start { $agent }
chat-retry = Try Again
side-right = Right
side-left = Left
side-down = Down
side-up = Up
pane-place = Move
pane-detach = Remove from Group
pane-close = Close
pane-close-others = Close Others
pane-close-others-title = Close the other tabs?
pane-zoom = Maximize This Tab
pane-unzoom = Restore Size

running-title = Open Terminals
running-none = No open terminals
running-place = { $project } / { $task }
running-busy = Running a command
running-idle = Idle
running-stop = End

panel-label = Side Panel
panel-open = Open Side Panel
panel-close = Close Side Panel
panel-files = Files
panel-no-task = Open a task to see this

file-tree = File list
file-tree-empty = No files
file-tree-more = { $count } more
file-mark-changed = Modified
file-mark-added = New
file-mark-conflicted = Conflicted
file-mark-letter-changed = M
file-mark-letter-added = A
file-mark-letter-conflicted = !
file-menu = { $file } menu
file-open = Open
file-reveal = Show in Finder
file-copy-path = Copy Path
file-copy-relative = Copy Relative Path

terminal-input = Terminal input
terminal-none = No task is open. Select a task in the sidebar.
terminal-no-project = No projects yet. Click “Add Project” in the sidebar to add one.
terminal-no-task = No tasks yet. Create one in the sidebar.
find-label = Find in terminal
find-count = { $index } of { $count }
find-many = { $count }+ matches
find-none = Not found
find-older = Up
find-newer = Down
terminal-link = ⌘-click to open: { $link }
terminal-lost = The background process ended, and the work in every tab has stopped.
terminal-ended = The shell exited.
terminal-reopen = Reopen
terminal-replace = End All and Open

cli-not-running = { -app } isn't running
cli-misused = Invalid usage: { $words }. Run "{ $name } help" to see how to use it
cli-usage =
    Usage: { $name } <object> <action> [arguments]

    project list                        List projects (number, display name, folder, chosen icon)
    project add [folder]                Add a project and print its number
    project rename <number> <name>      Change the display name. Pass '' to go back to the folder name
    project icon <number> <image>       Change the icon. Pass '' to go back to the automatic one
    project move <number> <position>    Move a project to that position, counting from the top
    project group <number> <group>      Show projects of the same group together. Pass '' to take it out
    project remove <number> [--force]   Remove a project from the list (the folder is kept). Refused if tasks are left

    task list                           List tasks (number, project, name, worktree folder, and place:
                                        listed, pinned, snoozed, or archived, then status and note)
    task add <name> [--project number] [--worktree] [--branch name] [--parent number]
                                        Add a task and print its number. With --worktree, a worktree is created for the
                                        task and it works there. --branch names the branch (automatic if omitted).
                                        Added from a terminal in the app, it goes under the current task (--parent 0 to avoid it).
                                        Pass '' as the name to follow the title of the conversation inside
                                        pinned or archived)
    task add <name> [--project number] [--worktree] [--branch name]
    task list                           List tasks (number, project, name, worktree folder)
    task add <name> [--project number] [--worktree] [--branch name] [--wait]
                                        Add a task and print its number. With --worktree, a worktree is created for the
                                        task and it works there. --branch names the branch (automatic if omitted).
                                        With --wait, wait until plugins finish preparing it (such as the setup command)
    task rename <number> <name>         Rename a task
    task open <number>                  Show a task on the screen
    task move <number> <position>       Move a task to that position, counting from the top of the tasks shown with it
    task pin <number>                   Pin a task to the top of the list. task unpin undoes it
    task archive <number>               Archive a task (folds it away at the bottom; its terminals keep running)
    task snooze <number> [--for length] Snooze a task (length like 30m, 2h, or 3d; without it, until it needs you)
    task restore <number>               Put an archived or snoozed task back in the list
    task unread <number>                Mark a task as unread. task read marks it as read
    task mute <number>                  Don't notify about the programs inside. task unmute undoes it
    task state <status> [--task number] Set the status (todo, in-progress, in-review, or done by default). Pass '' to clear it
    task note <text> [--task number]    Leave a note, such as what you are doing now. Pass '' to clear it
    task parent <number> <parent>       Show a task nested under another. Pass 0 to take it out
    task stop <number> [--force]        End all terminals of a task. The tabs stay, and start with a new shell when opened
    task remove <number> [--force] [--keep]
                                        Delete a task along with its worktree. Refused if there are uncommitted
                                        changes and the like. Files excluded by .gitignore, such as .env, are
                                        deleted without asking. With --keep, the worktree is kept

    port list                           List ports that programs inside are listening on (port, tab, program)

    tab list [--task number]            List tabs (number, whether it's in front, running command,
                                        status: working, blocked, done, or error. done and error clear once seen on the screen)
    tab open [--task number] [--kind kind] [--data JSON]
                                        Open a tab and print its number. --kind is what to open (a terminal if omitted;
                                        <plugin>.<page> for a plugin's page), and --data is a value that depends on the kind
    tab split [tab] [--side side] [--kind kind] [--data JSON]
                                        Split a tab and print the number of the new one
    tab focus <tab>                     Show a tab on the screen
    tab send <tab> <text> [--enter]     Type text. With --enter, press Enter after it. In a shell, line breaks in the text run it too
    tab read [tab] [--lines count]      Print the text on the screen. With --lines, print that many of the last lines,
                                        including those scrolled away (up to 10000)
    tab label <tab> <text>              Show a short text after the name of a tab until its running command ends.
                                        An empty text removes it. Refused when no command is running
    tab move <tab> <position> [--inside]  Move a tab to that position, counting from the left of the tab bar.
                                        --inside moves it to that position within its group instead
    tab join <tab> <other> [--side side]  Put a tab beside the other one, in the same group
    tab place <tab> <side>              Move a tab to that edge of its group
    tab detach <tab>                    Remove a tab from its group
    tab resize <tab> <percent> [--side side]  Move the nearest split border so that the tab's side takes that share
                                        (10-90 %). --side moves the border on that side of the tab instead
    tab equalize [--task number]        Make the splits the same size
    tab close <tab> [--force]           Close a tab

    chat list [--task number]           List chats with agents (number, task, tab, agent, status, name)
    chat open [--task number] [--agent name] [--text prompt]
                                        Open a chat in a tab and print its number. --agent is the plugin to talk to
                                        (the last one used if omitted). --text is the first prompt
    chat send <chat> <text>             Send a prompt. If the agent is working, it is delivered after that
    chat read <chat> [--turns count]    Print the last reply, and the question if an answer is needed. With --turns,
                                        print that many of the last turns, including prompts and work
    chat wait <chat> [--seconds count]  Wait until the work is over or an answer is needed, and print the status
                                        (up to 600 seconds if omitted)
    chat answer <chat> <answer> [--ask number]
                                        Answer a permission request (the ID or name of an option) or a question
                                        (the answer, or JSON with a value for each field). Pass empty text to skip a question
    chat stop <chat>                    Stop the work and print the prompts that were not sent. Run it again to force it to stop
    chat options <chat>                 List what you can choose, such as the model and permission mode
                                        (option, current value, choices)
    chat set <chat> <option> <value>    Change one of them
    chat setup <chat>                   Install what the chat needs and start the agent
    panel open <name>                   Open the side panel and show that view (files: Files)
    panel close                         Close the side panel
    notice show <title> [--detail text] [--tab tab | --task number]
                                        Show a notification. "Notifications" in the settings decides where it appears and
                                        whether it makes a sound. Opening it goes to that tab or task

    config list [--project number]      List settings
    config set <key> <value> [--project number]
                                        Change a setting and print the saved value (e.g. config set terminal.font_size 14)
    config reset <key> [--project number]
                                        Reset a setting

    plugin list                         List plugins (name, enabled, version, display name)
    plugin choices <name> <key>         List the choices for a setting (value, display name)
    plugin rows <name> [--task number]  List the rows it shows in the sidebar (title, value, ratio, detail, tone)
    plugin cards <name>                 List what it shows on the cards of tasks (task number, text, detail, tone, URL)
    plugin enable <name>                Enable a plugin
    plugin disable <name>               Disable a plugin
    <plugin> <action> [arguments]       Run a plugin's command
    quote <text>...                     Print the text quoted so that it can be typed into a shell

    <tab> is a number like "3.7". <side> is right, left, up, or down. <chat> is the number of a chat, or of the tab showing it.
    When omitted, [tab] and --tab of notice show mean the current tab, --task of tab open, tab equalize, chat open, task state,
    and task note means the current task (tab list and chat list show those of every task), [folder] means the current folder,
    and --project of task add means the project of the current folder.
    --project of the config commands sets a value for that project only (for plugin settings).
    To make a theme, set themes.<name> to JSON with title, base (light or dark), and colors.
    To change a shortcut, set shortcuts.<action> or shortcuts.<plugin>.<action> to keys such as cmd+shift+t. Set it to ""
    to remove the shortcut.
    Deleting, task stop, and tab close are refused while a command is running. Add --force to stop it and go ahead.
    New tabs open in the background. Use tab focus to show one on the screen.
    Put "--" before a value that starts with "--" (e.g. tab send 3.7 -- --help).
    Add --json to print the result as JSON.
    Exit codes: 0 for success, 1 for failure (such as a wrong value), 2 for wrong usage, 3 when the app isn't running.
    The running command in tab list is also empty before it starts and between commands. To wait for the end,
    write to a file at the end of the text you send
    (e.g. tab send 3.7 'npm test && echo 0 > /tmp/done || echo 1 > /tmp/done' --enter).

cli-no-task = Can't tell which task you mean. Give its number with --task or the TASK_ID environment variable
cli-no-tab = Can't tell which tab you mean. Give its number
cli-plugins = Plugin commands:

error-plugin-unknown = Plugin not found: { $plugin }
error-plugin-off = The plugin “{ $plugin }” is disabled. To use it, enable it under “Plugins” in Settings.
error-plugin-broken = There’s a mistake in plugin.toml of the plugin “{ $plugin }”: { $detail }
error-plugin-failed = { $command } failed: { $detail }
error-config-shared = This setting can’t be changed per project: { $key }
error-command-unknown = Command not found: { $command }
error-command-arguments = Invalid arguments for the command: { $command }
error-tab-unknown = Tab not found: { $tab }
error-chat-unknown = Chat not found: { $chat }
error-chat-agent = You can’t chat with “{ $agent }”. Check that the plugin is enabled.
error-chat-no-agent = No plugin to chat with is enabled. Enable one under “Plugins” in Settings.
error-chat-blank = Enter something to send
error-chat-not-asking = This chat isn’t waiting for an answer
error-chat-answer = That isn’t one of the answers. Choose again.
error-chat-option = There’s no such option: { $option }
error-chat-value = That value can’t be chosen
error-tab-elsewhere = A tab can’t be placed beside a tab of another task
error-tab-data = The data to save in the tab is too large (up to 64 KB)
error-tab-kind = Couldn’t open this kind of tab: { $kind }
error-tab-not-terminal = This tab isn’t a terminal: { $tab } ({ $kind })
error-tab-label = This tab can’t be labeled. A label needs a running command: { $tab }
error-tab-border = There is no split border to move: { $tab }
error-busy = A command is running. To stop it, add --force.
error-project-tasks = { $count ->
    [one] { $count } task is left. To delete it too, add --force.
   *[other] { $count } tasks are left. To delete them too, add --force.
  }
error-task-chats = { $count ->
    [one] This task has { $count } chat. To delete it too, add --force.
   *[other] This task has { $count } chats. To delete them too, add --force.
  }
error-project-unknown = Project not found: { $project }
error-project-outside = This folder isn’t in any project: { $folder }
error-project-icon = This can’t be used as an icon: { $path }. PNG, JPEG, HEIC, WebP, GIF, ICO, and ICNS are supported, as well as simple SVGs.
error-background = This can’t be used as a background image: { $path }. PNG, JPEG, HEIC, and WebP are supported, as well as GIFs up to 30 MB.
error-config-unknown = Setting not found: { $key }
error-config-value = Invalid value for “{ $key }”: { $value }
error-config-choice = Invalid value for “{ $key }”: { $value } (valid values: { $choices })
error-shortcut-unreadable = Invalid shortcut: { $keys } (example: cmd+shift+t)
error-shortcut-input = { $keys } is used for terminal input. Use a combination that includes ⌘
error-shortcut-system = { $keys } is a standard macOS shortcut and can’t be used
error-shortcut-taken = { $keys } is already used by shortcuts.{ $by }
error-tab-ended = The shell in this tab has already exited: { $tab }
error-unexpected = An unexpected error occurred
error-close = Dismiss Error
error-task-title-blank = Enter a task name
error-task-unknown = Task not found
error-task-state = Status can’t be used: { $state } (choices: { $choices })
error-task-note = The note is too long. Keep it within 4,000 characters
error-task-parent = It can’t go under that task. Choose a task in the same project that isn’t under this one
error-length = Invalid length: { $length }. Write it like 30m, 2h, or 3d
error-task-unprepared = Created task { $task }, but a plugin failed to prepare it. See its tabs or log.txt for the reason
error-worktree-unavailable = Can’t create a worktree. The folder isn’t managed by Git, or it has no commits yet.
error-worktree-branch-name = The branch name has characters that can’t be used: { $branch }
error-worktree-branch-taken = This branch name is already in use: { $branch }
error-worktree-not-committed = Can’t create a worktree. This folder isn’t in the default branch of origin yet: { $folder }
error-worktree-failed = Couldn’t create the worktree. See log.txt for details.
error-worktree-changed = There are uncommitted changes: { $folder }
error-worktree-detached = There are commits that aren’t on any branch: { $folder }
error-worktree-nested = There’s another worktree inside: { $folder }
error-worktree-submodule = This can’t be deleted automatically because it has submodules: { $folder }
error-worktree-pinned = This is locked with git worktree lock: { $folder }
error-worktree-away = The worktree folder can’t be found. Make sure its disk is connected: { $folder }
error-worktree-stuck = Couldn’t delete the worktree. See log.txt for details: { $folder }
error-store-in-use = Another copy of { -app } is open. Use that one, or quit it and reopen this one.
error-store-newer = This data was created by a newer version of { -app }, so it can’t be opened. Update { -app }.
error-settings =
    Couldn’t read or write the settings file. Check it for mistakes: { $path }
    { $detail }
error-store-failed = Couldn’t read or write data
error-store-open = Couldn’t open the data file. It may be damaged: { $path }
error-store-full = Couldn’t save because the disk is full
error-folder-missing = Folder not found: { $path }
error-project-folder-missing = The folder to work in can’t be found. Move it back to its original location to open it: { $path }
error-file-outside = This can’t be changed because it’s outside the folder of the task: { $path }
error-file-missing = Not found. It may have been moved or deleted: { $path }
error-file-denied = You don’t have permission to access this: { $path }
error-file-failed = Couldn’t read or write this. See log.txt for details: { $path }
error-panel-unknown = There’s no view with this name: { $view } (valid names: { $choices })
error-link = Couldn’t open this. The file was moved or deleted, or this kind of link isn’t supported.
error-shell-missing = Shell not found: { $path }. For “Shell” in Settings, enter a full path such as /bin/zsh.
error-terminal-failed = Couldn’t open the terminal
error-terminal-lost = Couldn’t connect to the background process that runs terminals
error-terminal-version = { $count ->
    [0] The previous version of { -app } is still open. Quit it, then open this one again.
    [one] { $count } terminal from the previous version of { -app } is still running. To open or delete anything in this version, you need to end it. The work running in it will stop too.
   *[other] { $count } terminals from the previous version of { -app } are still running. To open or delete anything in this version, you need to end them all. The work running in them will stop too.
  }
error-terminal-stop = Couldn’t end the terminals
error-update-network = Couldn’t get the update. Check your internet connection and try again.
error-update-signature = Stopped updating because the downloaded file couldn’t be verified
error-update-place = Can’t write to the app’s location. Move the app to the Applications folder and try again.
error-update-denied = Stopped updating because the app can’t be changed without permission
error-update-failed = Couldn’t update. See log.txt for details.

menu-about = About { -app }
menu-settings = Settings…
menu-hide = Hide { -app }
menu-hide-others = Hide Others
menu-show-all = Show All
menu-quit = Quit { -app }
menu-quit-all = Quit and End Terminals…
menu-file = File
menu-tab-new = New Tab
menu-pane-close = Close Tab
menu-edit = Edit
menu-undo = Undo
menu-redo = Redo
menu-cut = Cut
menu-copy = Copy
menu-paste = Paste
menu-select-all = Select All
menu-find = Find…
menu-pane = View
menu-sidebar = Show or Hide Sidebar
menu-task = Task
menu-task-rename = Rename
menu-task-pin = Pin or Unpin
menu-task-archive = Archive or Unarchive
menu-task-snooze = Snooze…
menu-task-unread = Mark as Unread
menu-task-note = Note…
menu-task-stop = End Terminals…
menu-task-back = Back to the Previous Task
menu-task-forward = Forward to the Next Task
menu-task-reveal = Show the Current Task in the List
menu-projects-fold = Collapse or Expand All
menu-task-up = Move Up
menu-task-down = Move Down
menu-split-right = Split Right
menu-split-down = Split Down
menu-focus-left = Select Split Left
menu-focus-right = Select Split Right
menu-focus-up = Select Split Above
menu-focus-down = Select Split Below
menu-pane-zoom = Maximize or Restore Tab
menu-pane-equalize = Equalize Splits
menu-panel = Open or Close Side Panel
menu-panel-files = Show Files
menu-window = Window
menu-minimize = Minimize
menu-fullscreen = Enter Full Screen
menu-tab-next = Show Next Tab
menu-tab-previous = Show Previous Tab
menu-tab-pick = Select Tab
menu-tab-number = Tab { $number }
menu-tab-last = Last Tab
menu-task-next = Show Next Task
menu-task-previous = Show Previous Task
menu-terminals = Show Open Terminals…

quit-chats-title = { $count ->
    [1] An agent is still working. Quit anyway?
   *[other] { $count } agents are still working. Quit anyway?
  }
quit-chats-detail = Their work stops partway. You can continue the chats the next time you open the app.
quit-submit = Quit
quit-all-title = { $count ->
    [one] End { $count } open terminal?
   *[other] End { $count } open terminals?
  }
quit-all-detail = Any running work will stop too. If you choose “Quit { -app }” instead, it keeps going after the app closes.
quit-all-submit = Quit and End Terminals
