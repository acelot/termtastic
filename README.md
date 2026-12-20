<!-- markdownlint-disable MD033 -->
<h1 align="center"><img src="./logo.png" width="466" alt="termtastic"></h1>

<p align="center">
  <b>termtastic</b> is a feature-rich handmade <a href="https://meshtastic.org">Meshtastic®</a> console client written in Rust.
</p>

<p align="center">
  <a href="https://meshtastic.org"><img src="./logo-mpowered.png" height="20" alt="M-Powered"/></a>
  <a href="https://github.com/acelot/termtastic/actions"><img src="https://github.com/acelot/termtastic/actions/workflows/build.yml/badge.svg?event=push" height="20" alt="Build"/></a>
  <img src="https://img.shields.io/github/languages/code-size/acelot/termtastic?cacheSeconds=86400" height="20" alt="code size"/>
  <img src="https://img.shields.io/badge/vibecode--free-pink" height="20" alt="vibecode-free"/>
  <a href="./LICENSE"><img src="https://img.shields.io/github/license/acelot/termtastic.svg?style=flat&v=2" height="20" alt="GPL-3.0"/></a>
</p>

<p align="center">
  <a title="This tool is Tool of The Week on Terminal Trove, The $HOME of all things in the terminal" href="https://terminaltrove.com/termtastic/" target="_blank">
    <kbd>
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="https://cdn.terminaltrove.com/media/badges/tool_of_the_week/svg/terminal_trove_tool_of_the_week_green_on_dark_grey_bg.svg">
        <img alt="Terminal Trove Tool of The Week" height="64" src="https://cdn.terminaltrove.com/media/badges/tool_of_the_week/svg/terminal_trove_tool_of_the_week_black_on_white_bg.svg">
      </picture>
    </kbd>
  </a>
</p>

## Screenshots

<table>
  <tr>
    <td><img width="725" height="561" alt="chats" src="https://github.com/user-attachments/assets/f15edbae-2498-42b1-875d-0f63adc53097" /></td>
    <td><img width="725" height="561" alt="messenger" src="https://github.com/user-attachments/assets/669ab39b-0d9a-4d43-bfc5-deb4a7b2b89e" /></td>
  </tr>
  <tr>
    <td><img width="725" height="561" alt="messenger_compact" src="https://github.com/user-attachments/assets/94df0258-2560-4b60-b3a3-9a3223211102" /></td>
    <td><img width="725" height="561" alt="multiline" src="https://github.com/user-attachments/assets/1fbccb4c-bebc-495b-b083-8ed2a80fd760" /></td>
  </tr>
  <tr>
    <td><img width="725" height="561" alt="message_info" src="https://github.com/user-attachments/assets/43293bda-feb3-4e71-83f0-c1fa4e8f89df" /></td>
    <td><img width="725" height="561" alt="emoji_selector" src="https://github.com/user-attachments/assets/09fd3e3d-f803-40a9-b71d-5feb9bc8269f" /></td>
  </tr>
  <tr>
    <td><img width="725" height="561" alt="im3" src="https://github.com/user-attachments/assets/039c29e2-c1c8-4650-81ef-1dc6bceabd73" /></td>
    <td><img width="725" height="561" alt="nodes" src="https://github.com/user-attachments/assets/a6c129de-2e77-4f67-8a5a-ddc07563d871" /></td>
  </tr>
  <tr>
    <td><img width="725" height="561" alt="nodes_compact" src="https://github.com/user-attachments/assets/d5600489-2bad-4797-9ec0-fb3c099bedff" /></td>
    <td><img width="725" height="561" alt="nodes_help" src="https://github.com/user-attachments/assets/84145020-90ce-4d20-aa13-247742a890c8" /></td>
  </tr>
  <tr>
    <td><img width="725" height="561" alt="nodeinfo" src="https://github.com/user-attachments/assets/0b9faa69-56c5-4e0c-a32d-5456698a394e" /></td>
    <td><img width="725" height="561" alt="traceroute" src="https://github.com/user-attachments/assets/dd1c3567-a460-4d89-97de-17ee724abe91" /></td>
  </tr>
  <tr>
    <td><img width="725" height="561" alt="position" src="https://github.com/user-attachments/assets/d1622ffa-99e9-40c9-8130-17682f38683c" /></td>
    <td><img width="725" height="561" alt="telemetry" src="https://github.com/user-attachments/assets/f7701fe9-0535-458d-9fa4-c7d96681df8e" /></td>
  </tr>
  <tr>
    <td><img width="725" height="561" alt="settings_lora" src="https://github.com/user-attachments/assets/bdd6a30c-5322-426d-ba5f-1ad254d7b7fd" /></td>
    <td><img width="725" height="561" alt="settings_channels" src="https://github.com/user-attachments/assets/11e40c28-7e3d-408e-a681-17013bedae75" /></td>
  </tr>
  <tr>
    <td><img width="725" height="561" alt="dashboard" src="https://github.com/user-attachments/assets/df9f7320-9953-40ac-9069-6f890b950628" /></td>
    <td><img width="725" height="561" alt="dashboard_editor" src="https://github.com/user-attachments/assets/008865d1-5501-49f8-bb01-5b32a9e1063d" /></td>
  </tr>
  <tr>
    <td><img width="725" height="561" alt="packets" src="https://github.com/user-attachments/assets/c3fd061d-ab43-4026-8952-9c196fde5a30" /></td>
    <td><img width="725" height="561" alt="packets_expanded" src="https://github.com/user-attachments/assets/f3798779-4200-4afb-8d3e-a284808efda2" /></td>
  </tr>
  <tr>
    <td><img width="725" height="561" alt="connection" src="https://github.com/user-attachments/assets/15be2b11-5706-4c0b-bf43-5196661f4ed4" /></td>
    <td><img width="725" height="561" alt="logs" src="https://github.com/user-attachments/assets/bbe8847d-1fa0-4d3c-bb57-2b6511907c09" /></td>
  </tr>
</table>

| :warning: WARNING                                                                     |
|:--------------------------------------------------------------------------------------|
| The project is under active development; things may change completely without notice. |

## Tech highlights

- Fully handwritten code, no vibe-coding
- Dependency-free single-binary application
- Fully asynchronous (Tokio channel-based)
- Optimized for small screens (down to `70x21`)
- Respects the user's terminal color scheme by default (optional bundled color themes)
- Keyboard-centric UI navigation
- Minimal use of emoji and non-ASCII characters in the UI
- Small memory footprint (`~20KB`)
- Supports multiple connection protocols (TCP, BLE, serial)
- Can discover devices automatically: paired BLE devices, TCP devices via mDNS, serial devices
- Uses standard system directories for configuration, database and logs

## Features

- Chat list (channels and direct messages)
- Multiline message support
- MCOimg V3 (`im3:`) images render support
- Reply to messages
- Reactions with emoji
- Node list with filtering and sorting
- Node info popup with detailed information
- Traceroute
- Position
- Telemetry
- Settings (all available sections, including module configs)
- Color themes with live preview (Settings → UI → Color Theme)
- Connection manager with auto-discovery (TCP, BLE, serial)
- Dashboard with widgets: node info, uptime, online nodes, clock, hops stat, role stat, HW stat, device metrics stat, environment metrics stat
- Dashboard layout editor with configurable rows, heights, columns, and widgets
- Logs screen
- Indicators (battery, DB, traceroute, RX, online nodes)

## Not implemented features

- [ ] Import configuration from a link
- [ ] Set time from host

## Stack

| Feature                     | Library                                                                                                              |
|:----------------------------|:---------------------------------------------------------------------------------------------------------------------|
| TUI: Framework              | [Ratatui](https://ratatui.rs)                                                                                        |
| TUI: Backend                | [crossterm](https://github.com/crossterm-rs/crossterm)                                                               |
| TUI: Inputs                 | [ratatui-textarea](https://github.com/ratatui/ratatui-textarea)                                                      |
| TUI: Lists                  | [tui-widget-list](https://github.com/preiter93/tui-widget-list)                                                      |
| Interaction with Meshtastic | [meshtastic](https://github.com/meshtastic/rust)                                                                     |
| Clipboard functionality     | [arboard](https://github.com/1Password/arboard)                                                                      |
| Bluetooth devices discovery | [btleplug](https://github.com/deviceplug/btleplug)                                                                   |
| TCP devices discovery       | [mdns-sd](https://github.com/keepsimple1/mdns-sd)                                                                    |
| Logging                     | [tracing](https://github.com/tokio-rs/tracing)                                                                       |
| Async/Channels              | [tokio](https://github.com/tokio-rs/tokio)                                                                           |
| Configuration               | [confy](https://github.com/rust-cli/confy), [etcetera](https://github.com/lunacookies/etcetera)                      |
| Errors                      | [anyhow](https://github.com/dtolnay/anyhow), [thiserror](https://github.com/dtolnay/thiserror)                       |
| Datetime                    | [jiff](https://github.com/BurntSushi/jiff)                                                                           |
| Emoji selector              | [emojis](https://github.com/rossmacarthur/emojis)                                                                    |
| Local DB                    | [rusqlite](https://github.com/rusqlite/rusqlite), [rusqlite_migration](https://github.com/cljoly/rusqlite_migration) |

## Compatibility

✅ – tested, 🔬 – untested, ❌ – not working

| Feature                      |  Linux   |  macOS   |  Windows   |
|:-----------------------------|:--------:|:--------:|:----------:|
| BLE devices discovery        |    ✅    |    ✅    |     ✅     |
| Serial devices discovery     |    ✅    |    ✅    |     ✅     |
| TCP devices discovery (mDNS) |    ✅    |    ✅    |     ✅     |
| Copy to clipboard            |    ✅    |    ✅    |     ✅     |

## Download

<table>
  <thead>
    <tr>
      <th align="left">Source</th>
      <th align="left">Link</th>
      <th align="left">Notes</th>
    </tr>
  </thead>
  <tbody>
    <tr>
      <td>Manual download</td>
      <td><a href="https://github.com/acelot/termtastic/releases">Releases</a></td>
      <td></td>
    </tr>
    <tr>
      <td>Arch Linux AUR</td>
      <td><a href="https://aur.archlinux.org/packages?K=termtastic">termtastic · termtastic-bin · termtastic-git</a></td>
      <td>Maintained by <a href="https://aur.archlinux.org/account/Ateles">Ateles</a></td>
    </tr>
    <tr>
      <td>macOS Brew</td>
      <td><pre lang="sh">brew install acelot/tap/termtastic</pre></td>
      <td>Updated automatically on release</td>
    </tr>
    <tr>
      <td>Docker</td>
      <td><a href="https://hub.docker.com/r/acelot/termtastic">docker.io/acelot/termtastic</a></td>
      <td>See FAQ for more information</td>
    </tr>
    <tr>
      <td>Debian APT</td>
      <td><em>TBA</em></td>
      <td></td>
    </tr>
    <tr>
      <td>Windows WinGet</td>
      <td><em>TBA</em></td>
      <td></td>
    </tr>
  </tbody>
</table>

## FAQ

### How to launch a manually downloaded app on macOS?

To run an unsigned application on macOS, you need to dequarantine it using the command below:

```sh
xattr -d com.apple.quarantine ./path/to/termtastic
```

### How to launch in a Docker?

```sh
docker run --rm -it \
  -v "$HOME/.config/termtastic:/home/termtastic/.config/termtastic" \
  -v "$HOME/.local/share/termtastic:/home/termtastic/.local/share/\termtastic" \
  docker.io/acelot/termtastic:latest
```

### Application doesn't discover BLE devices on macOS

To use Bluetooth on macOS Big Sur (11) or later, you need to enable the Bluetooth permission for your terminal. You can
do it by going to **System Preferences** → **Security & Privacy** → **Privacy** → **Bluetooth**, clicking the '+'
button, and selecting `Terminal` (or `iTerm` or whichever terminal application you use).

### Why emojis are glitching/tearing on my terminal?

If you are using `foot` terminal try to add these lines into your `foot.ini` config:

```ini
[tweak]
grapheme-width-method=wcswidth
```

The same named option exists in other terminals too. Check your terminal docs.

### Why do some emoji appear as squares in my terminal?

Unfortunately, some terminals such as Windows Terminal or Putty cannot display some compound emoji such as 1️⃣, 2️⃣, 3️⃣, etc.
There is an issue in Github: <https://github.com/microsoft/terminal/issues/9708>.

### The application closes when scrolling with the mouse

This can happen if the terminal sends escape sequences too slowly, causing the application to misinterpret a mouse scroll as an Escape key press.

You can set the delay between escape sequences for `tmux`:

```sh
tmux set -sg escape-time 50
```

### How to log raw traffic of a radio connection?

The `meshtastic` crate traces every chunk of raw data read from and written to the radio (serial, TCP or BLE) at `TRACE` level. These records are bridged into the application logger, so you just need to raise the log level for that crate using the `RUST_LOG` environment variable:

```sh
RUST_LOG=info,meshtastic=trace termtastic
```

Incoming (`Read data`) and outgoing (`Writing packet data`) packets are shown as byte arrays in the Logs screen and written to the log file in the `logs` subdirectory of the data directory (see `termtastic --help`).

<hr/>

<sub>Meshtastic® is a registered trademark of Meshtastic LLC. termtastic is an independent project and is not affiliated with Meshtastic LLC.</sub>
