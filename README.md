<p align="center">
  <img src="assets/icon.png" alt="Headroom logo" width="96" />
</p>

<h1 align="center">Headroom</h1>

<p align="center">
  A lightweight, native Rust macOS menu bar app for live <strong>Antigravity</strong>, <strong>Claude</strong>, and <strong>Codex</strong> usage.
</p>

---

Click the minimal **Headroom** icon in your macOS top bar to see your live account usage at a glance, then click any account to expand its full 5-hour, weekly, and model-group breakdown — pulled directly from your signed-in local accounts with zero manual setup.

## Features

- **Minimal by default, detailed on click**: Opens to compact live usage rings per account; click any row to unfold ticked precision progress bars, 5-hour & weekly windows, and live reset countdowns.
- **Authentic live sync**: Automatically reads existing local sessions for **Antigravity**, **Claude**, and **Codex**.
- **Built-in Settings (`⚙`)**: Hide any provider you don't subscribe to (saved in `~/.config/headroom/config.json`) so Headroom neither displays nor polls it.
- **Left / Used toggle**: Flip between remaining headroom and quota consumed.
- **Launch at login**: Native macOS `LaunchAgent` toggle right inside Settings.

## How It Works

Headroom hooks directly into the credentials already managed by your official CLIs:

- **Antigravity**: Queries `agy -p /usage --output-format json` for live Gemini and Claude/GPT 5-hour & weekly buckets.
- **Claude**: Reads your Claude Code OAuth session from macOS Keychain (`Claude Code-credentials`, or `~/.claude/.credentials.json`) and queries `api.anthropic.com/api/oauth/usage` with automatic token refresh.
- **Codex**: Reads `~/.codex/auth.json` and queries `chatgpt.com/backend-api/wham/usage` with automatic OAuth refresh.

If any provider's session has expired, Headroom displays a one-click **Sign in →** button to re-authenticate in Terminal and syncs immediately afterward.

## Build & Install

```bash
chmod +x scripts/bundle.sh
./scripts/bundle.sh --install
open /Applications/Headroom.app
```

You can also inspect live JSON output directly from the terminal:

```bash
cargo run -- --dump-json
```

## Architecture

- **100% Rust** using native macOS AppKit (`NSStatusItem`, `NSPopover`, `NSVisualEffectView`) + transparent `WKWebView` via `objc2`.
- Runs as an `LSUIElement` menu bar app (no Dock icon), automatically adapts to macOS Light and Dark Mode, and uses native vector icons throughout.
