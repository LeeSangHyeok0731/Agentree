<div align="center">

<img src="site/app/logo.png" width="88" alt="">

# Agentree

See your Claude Code sessions and subagents as a live tree

[![Release](https://img.shields.io/github/v/release/LeeSangHyeok0731/Agentree)](https://github.com/LeeSangHyeok0731/Agentree/releases/latest)
[![CI](https://github.com/LeeSangHyeok0731/Agentree/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/LeeSangHyeok0731/Agentree/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

[한국어](README.md) | English

[Website](https://leesanghyeok0731.github.io/Agentree/en/) · [Download](https://github.com/LeeSangHyeok0731/Agentree/releases/latest) · [Report a problem](https://github.com/LeeSangHyeok0731/Agentree/issues)

<img src="docs/images/tree-en.png" width="49%" alt="Desktop window showing sessions and subagents as a tree"> <img src="docs/images/timeline-en.png" width="49%" alt="Timeline with bars for when each subagent was running">

</div>

When Claude Code starts several subagents, it is hard to tell what is running. Agentree shows subagents as they start and finish, including the subagents that they start themselves. Use it in the **terminal (TUI)**, in a **desktop window**, or in a **pane inside Claude Code** (experimental).

- **Live tree:** See which model is doing what, and for how long. The timeline shows what ran at the same time.
- **Tokens and cost:** See the tokens used and the context size for sessions and subagents, and the cost of each session at API prices.
- **Conversations:** Read and search a subagent's prompt, answers, tool calls and results.
- **Alerts:** Find out when a session starts waiting for your input (off by default).
- **Several projects:** See every folder where Claude Code is open on one screen.
- **7 languages:** 한국어, English, 日本語, 简体中文, Español, Français, Deutsch

> This is not an official tool made by Anthropic. It only reads the logs that Claude Code leaves on this computer (`~/.claude`) and never changes them, and it does not send your sessions anywhere. It uses the internet only to check for and download new versions, and to read PR titles with the GitHub CLI.

## Installation

Download the file for your OS from [Releases](https://github.com/LeeSangHyeok0731/Agentree/releases/latest). The installers contain both the desktop app and the `agentree` terminal command (the AppImage has only the app).

| OS | File | How to install |
|---|---|---|
| Windows | `Agentree_<version>_x64-setup.exe` | Run it. It installs to `%LOCALAPPDATA%\Agentree` without administrator rights. You choose the [display language](#display-language) the first time you install |
| Linux (Debian/Ubuntu) | `Agentree_<version>_amd64.deb` | `sudo apt install ./Agentree_<version>_amd64.deb` |
| Linux (other distributions) | `Agentree_<version>_amd64.AppImage` | Make it executable with `chmod +x`, then run it (it contains only the app; for the CLI, use the archive below) |
| CLI only | `agentree-<version>-x86_64-windows.zip` / `-x86_64-linux.tar.gz` | Extract it into a folder on your PATH |

- After installing, **open a new terminal** to use the `agentree` command. For the terminal inside VS Code, restart VS Code.
- Because the files are not code signed, SmartScreen may show an "Unknown publisher" warning the first time you run Agentree on Windows. Click **More info → Run anyway**.
- To uninstall on Windows, use "Settings → Apps". The entry added to PATH is removed too.

<details>
<summary><b>macOS (experimental, up to 0.17.1)</b></summary>

From 0.18.0 on, no new macOS files are published for now. To use Agentree on a Mac, download `Agentree_0.17.1_universal.dmg` from [0.17.1](https://github.com/LeeSangHyeok0731/Agentree/releases/tag/v0.17.1), open it and drag Agentree to Applications. It works on macOS 12.3 or later, on both Apple Silicon and Intel. It has only been checked with automated tests and has not been tried on a real Mac.

The app is not signed with an Apple developer certificate, so macOS blocks it the first time you open it. Try to open it once, then click **Open Anyway** in **System Settings → Privacy & Security** (on macOS 12, **System Preferences → Security & Privacy**). To use the `agentree` command in the terminal, open the app first and then create a link with the command below. To uninstall, delete Agentree from Applications and run `sudo rm /usr/local/bin/agentree`.

```bash
sudo mkdir -p /usr/local/bin && sudo ln -sf /Applications/Agentree.app/Contents/MacOS/agentree /usr/local/bin/agentree
```

If `agentree` is still blocked after you have opened the app, run `xattr -dr com.apple.quarantine /Applications/Agentree.app`. If you downloaded the CLI archive with a browser, run `xattr -d com.apple.quarantine agentree` once after extracting it; otherwise it will not open.

</details>

### Updates

The app and the TUI check for a new version when they start and every 6 hours while they are open. To check right away, use the ⟳ button in the app or press `c` in the TUI.

- **Desktop app:** Click **Update** at the top of the window. The app downloads and installs the new version, then restarts. The `agentree` command is updated too (except with the AppImage).
- **TUI:** When the notice appears on the bottom line, press `u`. It switches to the new version after verifying its signature and starts again with the same arguments. If you used the Windows installer, the desktop app is updated too.
- **If you installed the `.deb`,** the TUI only shows the notice. Update from the desktop app (it asks for an administrator password) or install the new `.deb`. Updating the `.deb` from the app has not been tested for real yet.
- **To turn off update checks,** set the environment variable `AGENTREE_NO_UPDATE=1`.

## Usage

Claude Code keeps separate logs for each folder you run it in. Agentree therefore shows sessions for **the exact folder where you ran Claude Code**.

### Terminal (TUI)

```bash
cd ~/work/my-project     # The folder where you ran Claude Code
agentree                 # Sessions in this folder (only running ones by default)
agentree --all           # Start with past sessions shown too
agentree <folder>        # Another folder
agentree --projects      # All folders where Claude Code is open
agentree --notify        # Start with alerts for sessions waiting for input turned on
agentree --dump          # Print the tree once as text and exit
agentree --events        # Keep printing change events as JSON lines
agentree --lang en       # Use another language for this run only (not saved)
agentree --version       # Print the version
```

Split your terminal in two, with `claude` on one side and `agentree` on the other, and you can watch subagents start and finish in real time.

### Inside Claude Code (plugin, experimental)

Shows the TUI in a pane beside the chat. Run the command below once in Claude Code and it is ready to use. If `/agentree` is not found, run `/reload-plugins`.

```
/plugin install agentree --marketplace LeeSangHyeok0731/Agentree
```

- **If Agentree is not installed**, on Windows the pane shows an **Install** button. It downloads the latest setup file from GitHub, checks that the file is the right one, installs the desktop app and the `agentree` command, and opens right away. On Linux, [install it first](#installation) (0.18.0 or later).
- `/agentree`: open / close the pane. `/agentree full` takes the whole window.
- In the fullscreen layout (`/tui fullscreen`) with a terminal at least 110 columns wide it opens beside the chat; otherwise above the prompt.
- The shortcuts are the same as in the TUI. `q` closes it and `Esc` returns to the prompt; click the pane to control it again. To leave a search in a conversation, press `Enter` and then `q`.
- From 0.19.0 you can also update with `u` in the pane; it then switches to the new version. With 0.18.0, use the app or `agentree` in a terminal.
- Click the arrow at the top left to fold the pane. Only `◂ Agentree` (beside the chat) or `▴ Agentree` (above the prompt) stays above the prompt. Click it to unfold the pane as you left it.
- To update the plugin itself, run `claude plugin update agentree@agentree`, then `/reload-plugins` in Claude Code.

### Desktop window

Start the Agentree app, then use the 📁 button at the top left of the window or the `o` key to choose the folder where you ran Claude Code. The app remembers the last folder you opened and opens it again next time. Press `t` (📌) to switch to a small window (PiP) without a title bar that shows only what is running and always stays on top of other windows. Drag it to move it, and double-click it or press `t` or `Esc` to go back.

### Controls

| Key | Action |
|---|---|
| `↑` `↓` (`k` `j`) | Move |
| `←` `→` (`h` `l`) | Collapse / expand |
| `Space` | Collapse / expand (Diagram view) |
| `a` | Running only / all |
| `v` | Change view: Tree → Diagram → Timeline → Summary |
| `Enter` | Open the conversation of the selected session or subagent (close with `q` or `Esc`) |
| `Tab` | Go to the details panel and scroll it with `↑` `↓`; press again to return to the list (TUI) |
| `p` | This folder / all folders where Claude Code is open (🗂 button in the desktop app) |
| `o` | Choose a folder (desktop) |
| `t` | PiP: status only in a small window (desktop) |
| `r` | Expand / collapse the PR list |
| `n` | Turn alerts for sessions waiting for input on / off |
| `g` | Choose the display language (🌐 button in the desktop app) |
| `c` | Check for updates now (TUI; ⟳ button in the desktop app) |
| `u` | Update to the new version (TUI, when the notice is shown) |
| `q` | Quit |
| `?` | Help: all keyboard shortcuts (in the desktop app you can also click **? Help** at the bottom left) |

In the desktop window, click a line to select it and double-click to collapse or expand it. You can also change the view and the filter with the buttons in the header.

### Viewing several projects together

Press `p`, or start with `agentree --projects`, to see the sessions of every folder where Claude Code is currently open on one screen. The folder name is shown before each session title, and the details panel shows the full path. When you start Claude Code in a new folder, it is added within a few seconds. The desktop app remembers this setting and opens the same way next time.

### Views

- **Tree:** Shows sessions and subagents as an indented tree.
- **Diagram:** Draws the session at the top with its subagents branching out below it. In this view `↑` `↓` move to the parent and the first child, `←` `→` move to the neighboring nodes at the same depth, and `Space` collapses and expands.
- **Timeline:** For each session, the horizontal axis runs from when its first subagent started to when the last one finished, and a bar shows when each subagent was running. You can see how many ran at once and which ones took long.
- **Summary:** Above the tree, shows the selected session's number of subagents, maximum running in parallel, nesting depth, counts by model and by status, and token totals.

### Details panel and conversation

Select a node and the details panel shows its model, status and time, along with the following.

| Item | What it shows |
|---|---|
| Tokens | Input (excluding cache), output, cache read and cache write. If there are subagents, a **Total** that includes them all is shown too |
| Context | How much of the context the conversation currently takes up (the tokens the model read for its last response) |
| Cost | The tokens used in the session, converted to API prices (including subagents). **If you use a subscription, this is not money you are actually charged.** Claude Code records the value when a session ends, so a **+** is added while you continue the session, and nothing is shown if there is no record |
| PR | PRs created or worked on in the session. Press `r` to expand or collapse the list. To see titles, install the [GitHub CLI](https://cli.github.com) (`gh`) and sign in |
| Tools · MCP · Skills · Hooks | What was called and how many times, and for hooks how many failed or blocked |

Click a line marked `↗` to open it in your browser. In the terminal, click while holding `Ctrl` (`Cmd` on macOS); the terminal must support links (OSC 8).

Press `Enter` to read the node's conversation in order: the prompt it received, Claude's answers, tool calls and results, failed hooks, interruptions, and the points where the context was compacted. New content appears within 1 second. Only the beginning of a long tool result is shown. Press `/` (or `Ctrl+F` in the desktop app) to search, and `n` and `Shift+n` for the next and previous match.

### Symbols and status

| Symbol | Session | Subagent |
|---|---|---|
| `●` | Running | Running |
| `◐` | Waiting for your next instruction or permission | |
| `✓` | | Done |
| `○` | Claude Code was closed | Stopped with Esc, or its session ended |
| `?` | Unknown | Unknown because nothing was logged for a long time, or its parent was not found |

A session's status depends on whether its Claude Code process is actually alive. While a background subagent is running, a session waiting for instructions stays `●`. With older versions of Claude Code that do not provide this information, a session counts as `●` if its last log entry is less than 5 minutes old.

### Alerts for sessions waiting for input

Press `n` (🔔 button in the desktop app) to be alerted when a session that was working starts waiting for input. The TUI rings the terminal bell, and the desktop app flashes its taskbar icon (on macOS the Dock icon bounces). Alerts are off by default. The desktop app remembers whether you turned them on, and the TUI can start with them on with `--notify`.

### Display language

Choose it with the 🌐 button or `g` in the desktop app, or with `g` in the TUI. Both share the setting; if the other one is already open, it changes the next time you start it. If you have never chosen a language, Agentree uses your computer's display language, or English if that is not supported.

- **Another language just once:** `agentree --lang <code>`. The codes are `ko`, `en`, `ja`, `zh-CN`, `es`, `fr` and `de`.
- **Where it is saved:** `%APPDATA%\Agentree\language` on Windows, `~/.config/Agentree/language` on Linux, `~/Library/Application Support/Agentree/language` on macOS. Delete the file to follow your computer's display language again.

Conversations, session titles, and tool and model names are not translated. The translations have not been reviewed by native speakers, so please report anything that sounds wrong in [Issues](https://github.com/LeeSangHyeok0731/Agentree/issues).

## Troubleshooting

- **`agentree: command not found`:** The terminal was opened before the installation. Open a new terminal. If the terminal is part of another program, such as VS Code, restart that program.
- **It only says there are no sessions:** You are probably looking at a different folder. If you ran Claude Code in a subfolder, you have to choose that subfolder. Also, only running sessions are shown by default, so you can press `a` to see all of them.
- **The desktop window cannot open a folder:** The reason is shown in red in the status bar at the bottom of the window.
- **Letter shortcuts do nothing in the TUI:** Korean (Hangul) input is on. Press the `Han/Eng` key to switch to English. The desktop window works in either mode, and Caps Lock does not matter.

## Development

See [CONTRIBUTING.en.md](CONTRIBUTING.en.md) for building, testing, the folder layout and releases. Please leave bugs and suggestions in [Issues](https://github.com/LeeSangHyeok0731/Agentree/issues).

## License

[MIT](LICENSE)
