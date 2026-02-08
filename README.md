# pings

A lightweight terminal UI for monitoring hosts and SSH'ing into them, built with Rust.

## Features

- **Live Ping** - Continuously ping multiple hosts with color-coded latency (green/yellow/red)
- **Stats** - Track min, avg, max, and packet loss per host
- **Sparkline** - Visual latency history graph for the selected host
- **SSH** - Connect to any host directly from the TUI with saved credentials
- **Password Storage** - Save SSH user and password per host, auto-connect with `sshpass`
- **Persistent Config** - Hosts, labels, and credentials saved to `~/.config/pings/hosts.json`
- **Cross-platform** - Works on macOS and Linux

## Install

```
cargo install --path .
```

## Usage

```
pings [host1] [host2] ...
```

Or launch without arguments and add hosts interactively.

## Keybindings

| Key | Action |
|-----|--------|
| `a` | Add host (supports `user@address label` format) |
| `d` | Delete selected host |
| `s` | SSH into selected host |
| `u` | Set SSH user for selected host |
| `p` | Set SSH password for selected host |
| `j` / `k` / Arrow keys | Navigate up/down |
| `q` | Quit |
| `Ctrl+c` | Force quit |

## SSH with sshpass

When a password is saved for a host, pings uses `sshpass` to connect automatically. Install it with:

```
# macOS
brew install sshpass

# Debian/Ubuntu
sudo apt install sshpass
```

Without a saved password, pings falls back to regular `ssh` (key-based or interactive prompt).

## License

MIT
