# Headroom

A lightweight, native Rust macOS menu bar app that tracks your live remaining quota across **Antigravity**, **Claude**, and **Codex** — zero manual setup required.

Click the minimalist logo in your macOS top bar to open a clean frosted-glass popover showing exact remaining percentages, progress bars, and reset countdowns pulled directly from your signed-in local accounts.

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
