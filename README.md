<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo-dark.svg" />
    <source media="(prefers-color-scheme: light)" srcset="assets/logo-light.svg" />
    <img alt="Headroom" src="assets/logo-light.svg" width="240" />
  </picture>
</p>

<p align="center">
  A lightweight, native Rust macOS menu bar app for live <strong>Antigravity</strong>, <strong>Claude</strong>, and <strong>Codex</strong> usage.
</p>

---

Click the minimal **Headroom** icon in your macOS top bar to open a frosted-glass popover showing live telemetry rings, ticked precision progress bars, exact remaining/used percentages, and reset countdowns pulled directly from your signed-in local accounts — zero manual setup required.

## Features

- **Authentic live sync**: Automatically reads existing local sessions for **Antigravity**, **Claude**, and **Codex**.
- **Built-in Settings (`⚙`)**: Hide any provider you don't subscribe to (persisted in `~/.config/headroom/config.json`) so Headroom neither shows nor polls it.
- **Left / Used toggle**: Flip instantly between remaining headroom and quota consumed, plus click any top dial to focus a single provider.
- **Launch at login**: Native macOS `LaunchAgent` toggle right inside Settings.

## How It Works

Headroom hooks directly into the credentials already managed by your official CLIs:

- **Antigravity**: Queries `agy -p /usage --output-format json` for live Gemini and Claude/GPT 5-hour & weekly buckets.
- **Claude**: Reads your Claude Code OAuth session from macOS Keychain (`Claude Code-credentials`, or `~/.claude/.credentials.json`) and queries `api.anthropic.com/api/oauth/usage` with automatic token refresh.
- **Codex**: Reads `~/.codex/auth.json` and queries `chatgpt.com/backend-api/wham/usage` with automatic OAuth refresh.

If any provider's session has expired, Headroom displays a one-click **Sign in** button to re-authenticate in Terminal and syncs immediately afterward.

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
- Runs as an `LSUIElement` menu bar app (no Dock icon), automatically adapts to macOS Light and Dark Mode, and includes an optional **Launch at login** toggle.
