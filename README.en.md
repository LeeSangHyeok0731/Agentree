# Agentree

[한국어](README.md) | English

Agentree shows Claude Code sessions and subagents as a live tree. You can see subagents start and finish, including the subagents that they start themselves, all at a glance. You can use it in two ways: in the terminal (TUI) or in a small desktop window.

Overview and downloads: https://leesanghyeok0731.github.io/Agentree/

```
● [opus] Add login                                12m 02s
├─ ● [haiku] Explore — Find related files         11m 02s
└─ ✓ [opus] Plan — Plan the steps                  4m 00s
   ├─ ● [sonnet] general-purpose — Write a draft
   └─ ✓ [sonnet] Explore — Look up examples
```

> This is not an official tool made by Anthropic. It only reads the logs that Claude Code leaves on this computer (`~/.claude`). It does not change anything or send anything out.

## Installation

Download the file for your OS from [Releases](https://github.com/LeeSangHyeok0731/Agentree/releases). The desktop app and the `agentree` terminal command are installed together (on macOS you link the command yourself). macOS was supported **experimentally** from 0.11.0 to 0.17.1; from 0.18.0 on, no new macOS files are published for now. To use it, download [0.17.1](https://github.com/LeeSangHyeok0731/Agentree/releases/tag/v0.17.1). It has only been checked with automated tests and has not been tried on a real Mac, so if you run into a problem, please report it in [Issues](https://github.com/LeeSangHyeok0731/Agentree/issues).

| OS | File | How to install |
|---|---|---|
| Windows | `Agentree_<version>_x64-setup.exe` | Run it. It installs to `%LOCALAPPDATA%\Agentree` without administrator rights. You choose the [display language](#display-language) the first time you install |
| Linux (Debian/Ubuntu) | `Agentree_<version>_amd64.deb` | `sudo apt install ./Agentree_<version>_amd64.deb` |
| Linux (other distributions) | `Agentree_<version>_amd64.AppImage` | Make it executable with `chmod +x`, then run it (it contains only the app; for the CLI, use the archive below) |
| macOS 12.3 or later (experimental) | `Agentree_<version>_universal.dmg` | Open it and drag Agentree to Applications. It works on both Apple Silicon and Intel. See the notes below before you open it for the first time |
| CLI only | `agentree-<version>-x86_64-windows.zip` / `-x86_64-linux.tar.gz` / `-universal-macos.tar.gz` | Extract it into a folder on your PATH |

- **Windows:** **Agentree** appears in the Start menu, and the `agentree` command is added to your user PATH. You can use it in terminals **opened after the installation**. Terminals that were already open (including the one inside VS Code) do not know the new PATH, so restart those programs. You can uninstall Agentree in "Settings → Apps"; the entry added to PATH is removed too.
- **Linux (.deb):** Agentree appears in the applications menu, and the `agentree` command is installed in `/usr/bin`.
- **macOS:** The app is not signed with an Apple developer certificate, so macOS blocks it the first time you open it. Try to open it once, then click **Open Anyway** in **System Settings → Privacy & Security** (on macOS 12, **System Preferences → Security & Privacy**). To use the `agentree` command in the terminal, open the app first and then create a link with the command below. To uninstall, delete Agentree from Applications and run `sudo rm /usr/local/bin/agentree`.

  ```bash
  sudo mkdir -p /usr/local/bin && sudo ln -sf /Applications/Agentree.app/Contents/MacOS/agentree /usr/local/bin/agentree
  ```

  If `agentree` is still blocked after you have opened the app, run `xattr -dr com.apple.quarantine /Applications/Agentree.app`. If you downloaded the CLI archive with a browser, run `xattr -d com.apple.quarantine agentree` once after extracting it; otherwise it will not open.

### Updates

Since 0.3.0, the desktop app checks for a new version when it starts. Since 0.16.0, it also checks every 6 hours while it is open. If there is one, a bar with **New version x.y.z** and an **Update** button appears at the top of the window. Click the button and the app downloads and installs the new version, then restarts. On Windows the `agentree` command is updated along with it. The downloaded installer is not left behind.

- You can also check right away with the ⟳ button at the top of the window (the `c` key in the TUI). If there is a new version, the update button appears (in the TUI, the `u` notice); if not, "Up to date" is shown briefly.
- If you updated from the desktop app or another TUI while a TUI was open, press `c` in that TUI to restart it right away in the new version. Pressing `u` while the new version notice is shown also restarts it right away without downloading again (since 0.13.1).
- The app can update itself if you installed it with the Windows installer, the Linux AppImage or `.deb`, or the macOS `.dmg`. This has not been tested for real on macOS yet, so if an update does not work, download the new `.dmg` and replace the app. On macOS, move the app to Applications before updating. The `.deb` asks for an administrator password during installation and updates the `agentree` command as well. Updating the `.deb` has not been tested for real yet either, so if it does not work, download and install the new `.deb`.
- Since 0.3.2, the TUI (`agentree`) also checks for a new version every 6 hours while it is open. If there is one, **New version vx.y.z · u update** appears on the bottom line. Press `u` and it switches to the new executable after verifying its signature, then starts again with the same arguments. This works both for the installers and for the CLI archives; for the `.deb` (`/usr/bin`) it only shows the notice, so update from the desktop app or install the new `.deb`. If the CLI was installed together with the app by the Windows installer, it downloads and runs the app installer, which updates the app and the CLI together (since 0.4.1). If you use only the CLI archive, only the CLI is replaced and the app is not installed.
- On macOS, if you use the CLI inside the app, the TUI only shows the notice. Updating in the desktop app updates the CLI too. A CLI that you downloaded separately is updated with `u`; if it is in a folder you cannot write to, the update fails, so download the new file and replace it yourself.
- To turn off update checks, set the environment variable `AGENTREE_NO_UPDATE=1`. Neither the TUI nor the desktop app will check (the desktop app since 0.7.0).
- Versions 0.2.0 and earlier do not have this feature, so you have to install 0.3.0 yourself once.

Because the files are not code signed, SmartScreen may show an "Unknown publisher" warning the first time you run Agentree on Windows. Click **More info → Run anyway**.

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
| `n` | Turn alerts for sessions waiting for input on / off |
| `g` | Choose the display language (🌐 button in the desktop app) |
| `c` | Check for updates now (TUI; ⟳ button in the desktop app) |
| `u` | Update to the new version (TUI, when the notice is shown) |
| `q` | Quit |
| `?` | Help: all keyboard shortcuts (in the desktop app you can also click **? Help** at the bottom left) |

The keys work the same with Caps Lock on, and Agentree tells you with **Caps Lock on**. In Korean (Hangul) mode the desktop window works as usual, but letter shortcuts do nothing in the TUI. The TUI then shows **Korean input on · press Han/Eng** at the top right, so switch to English. In terminals that do not report the mode, it appears after you type a Korean letter. Terminals on Linux and macOS do not report the Caps Lock state, so there the TUI assumes it is on when a shortcut arrives as a capital letter.

In the desktop window, click a line to select it and double-click to collapse or expand it. You can also change the view and the filter with the buttons in the header.

### Viewing several projects together

Press `p`, or start with `agentree --projects`, to see the sessions of every folder where Claude Code is currently open on one screen. The folder name is shown before each session title, and the details panel shows the full path. When you start Claude Code in a new folder, it is added within a few seconds. The desktop app remembers this setting and opens the same way next time.

### Views

- **Tree:** Shows sessions and subagents as an indented tree.
- **Diagram:** Draws the session at the top with its subagents branching out below it. In this view `↑` `↓` move to the parent and the first child, `←` `→` move to the neighboring nodes at the same depth, and `Space` collapses and expands.
- **Timeline:** For each session, the horizontal axis runs from when its first subagent started to when the last one finished, and a bar shows when each subagent was running. You can see how many ran at once and which ones took long.
- **Summary:** Above the tree, shows the selected session's number of subagents, maximum running in parallel, nesting depth, counts by model and by status, and token totals.

### Details panel and conversation

In the TUI the details panel sits to the right of the tree, and moves below it when the window is narrow and tall. The details panel for the selected node shows its model, status and time, along with the tokens and tools it used. Each item takes one line and is cut with `…` if it is too long (in the desktop app, hover over it to see all of it). Tools, MCP, skills and hooks are listed from most to least used, up to five lines each, and the rest are grouped as **Others: N**.

- **Tokens:** Input (excluding cache), output, cache read and cache write. If there are subagents, a **Total** that includes them all is shown next to **Own**
- **Context:** The number of tokens the model read for its last response, which shows how much of the context the conversation currently takes up. After compaction it changes to the smaller value
- **Cost:** The tokens used, converted to API prices (including subagents). If you use a subscription, this is not money you are actually charged. The value is shown exactly as Claude Code recorded it when the session ended. While you continue a session, what you have used since then is not included, so a **+** is added. If there is no record, it is not shown
- **PR:** PRs created or worked on in the session, most recent first. If there are more than three, the list is collapsed to show only the count; press `r` to expand or collapse it (in the desktop app you can also click it). Titles are read with the [GitHub CLI](https://cli.github.com) (`gh`), so `Contacting GitHub…` is shown while they load, and if it is not installed and signed in, or a title cannot be read, the address is shown instead. In the desktop app, click 📋 next to the address to copy the link. Click a line marked `↗` to open it in your browser. In the terminal, click while holding `Ctrl` (`Cmd` on macOS); the terminal must support links (OSC 8)
- **Tools:** The number of calls for each built-in tool, such as `Bash` and `Read`
- **MCP:** Which tools were called on each server, and how many times
- **Skills:** Skills called with the `Skill` tool
- **Hooks:** How many times hooks ran for each event, and how many failed or blocked

Press `Enter` to read the node's conversation in order. It shows the prompt it received, Claude's answers, tool calls and results, failed hooks, interruptions, and the points where the context was compacted. Only the beginning of a long tool result is shown. Conversations are read only on your computer.

- **Live updates:** While a conversation is open, new content appears within 1 second. If you are at the bottom, the view follows it; if you are reading further up, it stays where it is.
- **Find:** Press `/` (or `Ctrl+F` in the desktop app) and type the text to find. `n` and `Shift+n` go to the next and previous match, and `q` or `Esc` clears the search. It searches the content shown on the screen and ignores case.

### Symbols and status

`●` running, `◐` waiting for input, `✓` done, `○` ended, `?` unknown or unknown parent

- **Sessions:** A session is shown as `●` if its Claude Code process is actually alive (checked with `~/.claude/sessions`). When you close Claude Code it changes to `○` within 2 seconds, and a session waiting for your next instruction or permission is shown as `◐`. If a background subagent is running, it stays `●`. With older versions of Claude Code that do not provide this information, a session counts as `●` if its last log entry is less than 5 minutes old.
- **Subagents:** A subagent is shown as `✓` when its result has come back or it is recorded as finished, and as `○` when it was stopped with Esc or its session ended.

### Alerts for sessions waiting for input

Press `n` (🔔 button in the desktop app) to be alerted when a session that was working starts waiting for input. The TUI rings the terminal bell, and the desktop app flashes its taskbar icon (on macOS the Dock icon bounces). Alerts are off by default. The desktop app remembers whether you turned them on, and the TUI can start with them on with `--notify`.

### Display language

You can choose from 한국어, English, 日本語, 简体中文, Español, Français and Deutsch. Open the list with the 🌐 button at the top of the window or `g` in the desktop app, or with `g` in the TUI. The language changes right away and your choice is saved, and updates keep it. The app and the TUI share this setting, so if the other one is already open, it changes the next time you start it.

- **Windows:** The installer asks for the language the first time you install. It does not ask when you upgrade from an earlier version or update, and your choice is kept. If you uninstall and install again, it does not ask either and uses your previous choice (it asks again if you also deleted the app data when uninstalling). A silent install (`/S`) does not ask. However, if you installed 0.13.1 or earlier with `/S`, the language dialog appears once on the next update.
- **If you have never chosen a language:** Agentree uses your computer's display language, or English if that language is not supported. This applies on macOS, on Linux, with the CLI archives, after a silent install on Windows, and after upgrading from an earlier version that had no language choice.
- **Another language just once:** `agentree --lang <code>` uses that language for that run only and does not save it. The codes are `ko`, `en`, `ja`, `zh-CN`, `es`, `fr` and `de`.
- **Where it is saved:** `%APPDATA%\Agentree\language` on Windows, `~/.config/Agentree/language` on Linux (under `XDG_CONFIG_HOME` if you have set it), and `~/Library/Application Support/Agentree/language` on macOS. If you delete the file, Agentree follows your computer's display language again.

Conversations, session titles, and tool and model names are shown as they are, without translation. The translations have not been reviewed by native speakers. If something is wrong or sounds unnatural, please report it in [Issues](https://github.com/LeeSangHyeok0731/Agentree/issues).

## Troubleshooting

- **`agentree: command not found`:** The terminal was opened before the installation. Open a new terminal. If the terminal is part of another program, such as VS Code, restart that program.
- **It only says there are no sessions:** You are probably looking at a different folder. If you ran Claude Code in a subfolder, you have to choose that subfolder. Also, only running sessions are shown by default, so you can press `a` to see all of them.
- **The desktop window cannot open a folder:** The reason is shown in red in the status bar at the bottom of the window.

## Development

You need Rust (rustup installs the version in `rust-toolchain.toml` by itself) and Node 22 or later. On Linux you also have to install the system libraries that Tauri uses: `libwebkit2gtk-4.1-dev libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev`

| Folder | Contents |
|---|---|
| `crates/core` | Reading logs, building the tree, live watching, statistics |
| `crates/tui` | The terminal screen and the `agentree` command |
| `crates/desktop` | The Tauri desktop app (Rust side) and installer settings |
| `desktop-ui` | The desktop app's screen (TypeScript) |
| `locales` | Translations shared by the app and the TUI |
| `site` | The download site (Next.js). Its translations are in `site/messages` |
| `testdata` | Examples for checking that rules implemented in both Rust and TypeScript match. Generated by `crates/core/src/parity.rs` |
| `scripts/macos` | A script that builds the universal CLI for macOS, and a script that installs and checks the built `.dmg` in CI |
| `scripts/installer` | A test that checks that the Windows installer saves the chosen language correctly |
| `plugin` | Claude Code plugin. `/agentree` opens the full TUI in a side pane |
| `plugin-light` | A lighter version of the plugin that shows just the tree |
| `scripts/dev` | The development command (`./dev`) |
| `scripts/clean-target` | A script that deletes old build output left in `target` when a version changes. When the app version changes it deletes only our crates; when the Rust version changes it deletes everything except the installers (`release/bundle`) and the development logs. It runs automatically when Claude Code starts (`.claude/settings.json`), and you can run it yourself with `node scripts/clean-target` |

Run the development command from the repository root. You can start just the parts you need together, and `Ctrl+C` stops them all.

```bash
./dev --website                            # Download site (http://localhost:3000/)
./dev --tui                                # TUI (arguments go after --: ./dev --tui -- --all)
./dev --app                                # Desktop app
./dev --website --tui --app                # All together
./dev --plugin-tui                         # Claude Code plugin (the full TUI)
./dev --plugin-light                       # Claude Code plugin (just the tree)
```

With `--tui`, the TUI takes up the whole screen, so the output of the others goes to `target/dev/*.log`, and they stop when you quit the TUI.

```bash
cargo test --workspace                     # Rust tests
cargo clippy --workspace --all-targets     # Lint (warnings are errors in CI)
cargo deny check                           # Dependency security advisories and licenses (cargo install cargo-deny)
cargo run --release -p agentree-tui        # Run the TUI (same arguments as agentree: -- --all and so on)

cd desktop-ui
npm install                                # Once, the first time
npm test                                   # Screen logic tests
npm run dev                                # Preview in the browser with sample data (?all: start with all sessions)
npm run tauri dev                          # Run the desktop app in development
npm run tauri build                        # Installers (Windows: target/release/bundle/nsis/, Linux: bundle/deb/, bundle/appimage/, macOS: bundle/dmg/)
npm run tauri -- build --no-bundle         # Only the executable, without installers
```

The folder the desktop app opens at startup is taken from its argument, then the environment variable `AGENTREE_DIR`, then the last folder opened. The last folder is saved in `%APPDATA%\dev.agentree.desktop\last_project.txt` on Windows, `~/.config/dev.agentree.desktop/last_project.txt` on Linux, and `~/Library/Application Support/dev.agentree.desktop/last_project.txt` on macOS.

### Releases

Raise `version` in `crates/desktop/tauri.conf.json` and push a tag with the same version. GitHub Actions then builds the Windows and Linux installers and the CLI archives. macOS files are not published for now; you can still build them by running the `macOS bundle` workflow from the Actions page. When you approve the `release` job on the Actions page, the files are signed and uploaded to a **draft** Release. Check it, then publish it on the Releases page. If the tag and the version differ, the build stops.

```bash
git tag v0.2.0 && git push origin v0.2.0
```

The installers are built without the signing key, and a separate `release` job signs them and uploads them together with `latest.json`. Only this job uses the signing key (GitHub Environment `release`). The app checks `releases/latest/download/latest.json`, and that address only points to a published Release. So **updates go out the moment you publish the draft.**

Signing key:
- The public key is in `plugins.updater.pubkey` in `tauri.conf.json`.
- The private key and its password are in the Secrets `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` of the GitHub Environment `release`. They can be used only for `v*` tags and only after an administrator approves on the Actions page. They are also in `~/.tauri/agentree.key` (and `.password`) on the administrator's computer.
- If the private key is lost, updates can no longer be sent to apps that are already installed. Keep a backup in a safe place.
