# Agentree

[한국어](README.md) | English

[![Release](https://img.shields.io/github/v/release/LeeSangHyeok0731/Agentree)](https://github.com/LeeSangHyeok0731/Agentree/releases/latest) [![CI](https://github.com/LeeSangHyeok0731/Agentree/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/LeeSangHyeok0731/Agentree/actions/workflows/ci.yml)

Agentree shows the subagents Claude Code starts as a live tree, including subagents started by other subagents. It runs in the terminal (TUI) or in a small desktop window. There is also an experimental plugin that opens it in a pane inside Claude Code.

<img src="docs/images/tree-en.png" width="400" alt="Tree view"> <img src="docs/images/timeline-en.png" width="400" alt="Timeline view">

You can also check how many tokens a session used and what that would cost at API prices, or open a subagent to read its prompt and the tools it called. The interface is available in Korean, English, Japanese, Simplified Chinese, Spanish, French and German.

Overview and downloads: https://leesanghyeok0731.github.io/Agentree/en/

> This is not an official Anthropic tool. It only reads the logs Claude Code leaves on your computer (`~/.claude`) and does not send your sessions anywhere. It goes online only to install or update Agentree, and to read PR titles through the GitHub CLI.

## Installation

Download the file for your OS from [Releases](https://github.com/LeeSangHyeok0731/Agentree/releases/latest). The installers contain both the desktop app and the `agentree` terminal command (the AppImage has only the app).

| OS | File | How to install |
|---|---|---|
| Windows | `Agentree_<version>_x64-setup.exe` | Run it. It installs to `%LOCALAPPDATA%\Agentree` without administrator rights. You choose the [display language](#display-language) the first time you install |
| Linux (Debian/Ubuntu) | `Agentree_<version>_amd64.deb` | `sudo apt install ./Agentree_<version>_amd64.deb` |
| Linux (other distributions) | `Agentree_<version>_amd64.AppImage` | Make it executable with `chmod +x`, then run it (it contains only the app; for the CLI, use the archive below) |
| CLI only | `agentree-<version>-x86_64-windows.zip` / `-x86_64-linux.tar.gz` | Extract it into a folder on your PATH |

- After installing, open a new terminal to use the `agentree` command. For the terminal inside VS Code, restart VS Code.
- Because the files are not code signed, SmartScreen may show an "Unknown publisher" warning the first time you run Agentree on Windows. Click **More info → Run anyway**.
- To uninstall on Windows, use "Settings → Apps". The entry added to PATH is removed too.

<details>
<summary>macOS (experimental, up to 0.17.1)</summary>

From 0.18.0 on, no new macOS files are published for now. To use Agentree on a Mac, download `Agentree_0.17.1_universal.dmg` from [0.17.1](https://github.com/LeeSangHyeok0731/Agentree/releases/tag/v0.17.1), open it and drag Agentree to Applications. It works on macOS 12.3 or later, on both Apple Silicon and Intel. It has only been checked with automated tests and has not been tried on a real Mac.

The app is not signed with an Apple developer certificate, so macOS blocks it the first time you open it. Try to open it once, then click **Open Anyway** in **System Settings → Privacy & Security** (on macOS 12, **System Preferences → Security & Privacy**). To use the `agentree` command in the terminal, open the app first and then create a link with the command below. To uninstall, delete Agentree from Applications and run `sudo rm /usr/local/bin/agentree`.

```bash
sudo mkdir -p /usr/local/bin && sudo ln -sf /Applications/Agentree.app/Contents/MacOS/agentree /usr/local/bin/agentree
```

If `agentree` is still blocked after you have opened the app, run `xattr -dr com.apple.quarantine /Applications/Agentree.app`. If you downloaded the CLI archive with a browser, run `xattr -d com.apple.quarantine agentree` once after extracting it; otherwise it will not open.

</details>

### Updates

The app and the TUI check for a new version when they start and every 6 hours while they are open. To check right away, press `c`. In the app you can also do this from ⚙ Settings.

In the app, click **Update** at the top of the window or press `u` and it installs the new version and restarts. Unless you use the AppImage, the `agentree` command is updated too.

In the TUI, press `u` when the notice appears on the bottom line. It verifies the signature, switches to the new version and starts again. If you used the Windows installer, the app is updated along with it. A TUI installed from the `.deb` only shows the notice, so update from the app or install the new `.deb`. Updating the `.deb` from the app asks for an administrator password and has not been tested for real yet.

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

Shows the TUI in a pane beside the chat. Run the command below once in Claude Code, then open the pane with `/agentree`. If `/agentree` is not found, run `/reload-plugins`.

```
/plugin install agentree --marketplace LeeSangHyeok0731/Agentree
```

On Windows you do not need to install Agentree first. Click the **Install** button in the pane and it installs the desktop app and the `agentree` command, then opens. On Linux, [install 0.18.0 or later first](#installation).

- Enter `/agentree` again to close the pane. `/agentree full` takes the whole window.
- In the fullscreen layout (`/tui fullscreen`) with a terminal at least 110 columns wide it opens beside the chat; otherwise above the prompt.
- Click the arrow at the top left to fold the pane. Only one line, `▾ Agentree · folder`, stays above the prompt; click it to unfold the pane as you left it.
- The shortcuts are the same as in the TUI. `q` closes the pane and `Esc` returns to the prompt; click the pane to control it again. To leave a search in a conversation, press `Enter` and then `q`.
- From 0.19.0 you can also update with `u` in the pane. With 0.18.0, use the app or `agentree` in a terminal.
- When a new version of the plugin is out, a line appears at the bottom of the pane. Click it or run `/agentree update` to update and reload the plugin. To update without being asked, turn on auto-update for agentree in the **Marketplaces** tab of `/plugin`.
- Older versions of the plugin do not show that line. Run `claude plugin marketplace update agentree` and then `claude plugin update agentree@agentree` in a terminal, then `/reload-plugins` in Claude Code.

### Desktop window

Start the Agentree app, then use the 📁 button at the top left of the window or the `o` key to choose the folder where you ran Claude Code. The app remembers the last folder you opened and opens it again next time. Press `t` to switch to a small window (PiP) without a title bar that shows only what is running and always stays on top of other windows. Drag it to move it, and double-click it or press `t` or `Esc` to go back.

Instead of choosing a folder, you can press `p` to see every folder where Claude Code is open. The first time you start the app, you can also click **All open projects** in the middle of the window.

Click the ⚙ button at the top right, or press `s`, to open Settings. There you choose the view (`v`), whether to include past sessions (`a`), whether to show all projects (`p`), input alerts (`n`) and the display language (`g`), and your choices are kept the next time you start the app. Switching to the small window (`t`) and checking for updates (`c`) are there too. The keys in parentheses also work without opening Settings. You can also start the app with `<folder>`, `--projects`, `--all`, `--notify` and `--lang`, like the terminal command.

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
| `p` | This folder / all folders where Claude Code is open |
| `o` | Choose a folder (desktop) |
| `t` | PiP: status only in a small window (desktop) |
| `r` | Expand / collapse the PR list |
| `n` | Turn alerts for sessions waiting for input on / off |
| `g` | Choose the display language |
| `s` | Open / close Settings (desktop, ⚙ button) |
| `c` | Check for updates now |
| `u` | Update to the new version (when the notice is shown) |
| `q` | Quit |
| `?` | Help: all keyboard shortcuts (in the desktop app you can also click **? Help** at the bottom left) |

In the desktop window, click a line to select it and double-click to collapse or expand it. You can also change the view and the filter with the buttons in the header.

### Viewing several projects together

Press `p`, or start with `agentree --projects`, to see the sessions of every folder where Claude Code is currently open on one screen. The folder name is shown before each session title, and the details panel shows the full path. When you start Claude Code in a new folder, it is added within a few seconds. The desktop app remembers this setting and opens the same way next time.

### Views

Press `v` to go through Tree, Diagram, Timeline and Summary.

Diagram puts the session at the top with its subagents branching out below. Here `↑` `↓` move to the parent and the first child, `←` `→` move between nodes at the same depth, and `Space` collapses and expands.

Timeline draws a bar for the time each subagent was running, which is handy for seeing how many ran at once and which ones took long. For each session the axis runs from when its first subagent started to when the last one finished.

Summary sits above the tree and shows the selected session's number of subagents, the most that ran in parallel, nesting depth, counts by model and status, and token totals.

### Details panel and conversation

Select a node to see its model, status, time, tokens and context size, plus how often it used tools, MCP, skills and hooks. If it has subagents, you also get a token total that includes them. The context size is the number of tokens the model read for its last response.

The cost is what the session's tokens would come to at API prices, subagents included. If you are on a subscription, you are not actually charged this. Claude Code writes the value down when a session ends, so it has a "+" while you continue the session and is missing if nothing was recorded.

PRs created in the session with `gh pr create` are listed too. PRs it only viewed or merged are not. To see their titles, install the [GitHub CLI](https://cli.github.com) (`gh`) and sign in. Click a line marked `↗` to open it in your browser. In the terminal, hold `Ctrl` (`Cmd` on macOS) while clicking; the terminal has to support links (OSC 8). In the Claude Code plugin panel, a plain click is enough.

Press `Enter` to read a node's conversation: the prompt, the answers, and the tool calls with their results. New content keeps coming in while it is open. Long tool results are cut to the beginning. Search with `/` (or `Ctrl+F` in the desktop app), then use `n` and `Shift+n` for the next and previous match.

### Symbols and status

`●` running, `◐` waiting for input, `✓` done, `○` ended, `?` unknown

A session's status depends on whether its Claude Code process is alive. It shows `◐` while waiting for your next instruction or permission, but if it is only waiting for instructions and a background subagent is still running, it stays `●`. When you move a conversation to the background, only the session that takes over counts as running, and the original becomes `○`. Older versions of Claude Code do not record the process, so there a session counts as `●` if its last log entry is less than 5 minutes old.

A subagent becomes `○` when it is stopped with Esc or its session ends. It shows `?` if nothing has been logged for over 30 minutes or its parent cannot be found.

### Alerts for sessions waiting for input

Press `n` (or use ⚙ Settings in the desktop app) to be alerted when a session that was working starts waiting for input. The TUI rings the terminal bell, and the desktop app flashes its taskbar icon (on macOS the Dock icon bounces). Alerts are off by default. The desktop app remembers whether you turned them on, and the TUI can start with them on with `--notify`.

### Display language

Press `g`, or use ⚙ Settings in the desktop app. The app and the TUI share the setting; if the other one is already open, it changes the next time you start it. Until you choose a language, Agentree follows your computer's display language, or uses English if that is not supported.

To use another language just once, run something like `agentree --lang en`. The codes are `ko`, `en`, `ja`, `zh-CN`, `es`, `fr` and `de`.

The translations have not been reviewed by native speakers. If something sounds wrong, please open an [issue](https://github.com/LeeSangHyeok0731/Agentree/issues).

## Troubleshooting

If you get `agentree: command not found`, open a new terminal. Terminals that were open before the installation do not know the new PATH. For the terminal inside VS Code, restart VS Code.

If it says there are no sessions, you are probably looking at a different folder. If you ran Claude Code in a subfolder, choose that subfolder. Only running sessions are shown by default, so also try pressing `a` to see past ones.

If letter shortcuts do nothing in the TUI, check whether Korean (Hangul) input is on and switch to English with the `Han/Eng` key. The desktop window works either way.

If the desktop window cannot open a folder, the reason is shown in red in the status bar at the bottom.

## Development

Building, testing and releasing are covered in [CONTRIBUTING.en.md](CONTRIBUTING.en.md). For bugs and suggestions, please use [Issues](https://github.com/LeeSangHyeok0731/Agentree/issues).

## License

[MIT](LICENSE)
