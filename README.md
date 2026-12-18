# systemone-mcp

[![npm version](https://img.shields.io/npm/v/@es11225599/systemone-mcp.svg)](https://www.npmjs.com/package/@es11225599/systemone-mcp) [![npm downloads](https://img.shields.io/npm/dm/@es11225599/systemone-mcp.svg)](https://www.npmjs.com/package/@es11225599/systemone-mcp) [![crates.io](https://img.shields.io/crates/v/systemone-mcp.svg)](https://crates.io/crates/systemone-mcp) [![license: MIT](https://img.shields.io/npm/l/@es11225599/systemone-mcp.svg)](https://github.com/es11225599/systemone-mcp/blob/main/LICENSE) [![node version](https://img.shields.io/node/v/@es11225599/systemone-mcp.svg)](https://www.npmjs.com/package/@es11225599/systemone-mcp)

MCP server for any System One backend (Ollama nimble/tev/clef, TypeSafe jev, Kev, Laya). Available three ways:

- **npm package** — run with `npx` or `bunx`; it ships a prebuilt Rust binary per supported platform and uses a small JS launcher (with a TypeScript fallback on other platforms)
- **[rpx](https://github.com/es11225599/rpx)** — run the Rust server from crates.io or this repo with one command, like `npx`/`bunx` for Rust servers
- **Rust binary** — a single native executable, no Node/Bun runtime required

Both expose the same two stdio tools:

- `systemone_evaluate` — answer typed `choice` / `score` / `noul` questions with a System One model
- `systemone_list_models` — list available System One models on the configured backend

Thin schema-validated passthrough: MCP tools -> `POST {baseUrl}/v1/systemone` (or `GET {baseUrl}/v1/models`) with optional Bearer key. `model` is a free-form non-empty string (never a hard-coded enum).

## Env

| Variable | Default | Notes |
|---|---|---|
| `SYSTEMONE_BASE_URL` | `http://localhost:11434` | Must start with `http://` or `https://`. Ollama default `http://localhost:11434`. |
| `SYSTEMONE_API_KEY` | (unset) | Optional. TypeSafe cloud / Kev with key / Laya with `LAYA_API_KEY`. Sent as `Authorization: Bearer <key>`. |
| `SYSTEMONE_MODEL` | `nimble` | Default model when the tool call omits `model`. Any of `nimble` / `tev` / `clef` / `jev` / `kev` / `laya`. |

See `.env.example` for a copy-paste starting point.

## Install & run

### npx / bunx (recommended)

No build, no clone, no `npm install` — the published package ships the prebuilt Rust server for `linux-x64`, `linux-arm64`, `darwin-x64`, `darwin-arm64` and `win32-x64`, so `npx`/`bunx` fetch a ready-to-run server. The launcher (`bin/systemone-mcp.js`) spawns the matching binary; on other platforms (for example `win32-arm64`, or platforms without a bundled binary) it falls back to the bundled TypeScript server (`dist/index.js`).

```bash
npx -y @es11225599/systemone-mcp
```

```bash
bunx @es11225599/systemone-mcp
```

Requires Node >= 20 (or Bun) to run the launcher. First run downloads the package; later runs are cached. Because the Rust bindings are included, the package is larger than the old TypeScript-only package and the first download takes a bit longer.

Point any MCP client at the runner. Nothing to build or install locally:

```json
{
  "mcpServers": {
    "system-one": {
      "command": "npx",
      "args": ["-y", "@es11225599/systemone-mcp"],
      "env": {
        "SYSTEMONE_BASE_URL": "http://localhost:11434",
        "SYSTEMONE_MODEL": "nimble"
      }
    }
  }
}
```

With Bun, swap the command and args:

```json
{
  "mcpServers": {
    "system-one": {
      "command": "bunx",
      "args": ["@es11225599/systemone-mcp"],
      "env": {
        "SYSTEMONE_BASE_URL": "http://localhost:11434",
        "SYSTEMONE_MODEL": "nimble"
      }
    }
  }
}
```

Both forward stdio, so the server is fully wired either way. If your client resolves binaries through a shell, `npx.cmd` / `bunx.cmd` are the Windows equivalents.

### Claude Code (npx)

```bash
claude mcp add system-one \
  -e SYSTEMONE_BASE_URL=http://localhost:11434 \
  -e SYSTEMONE_MODEL=nimble \
  -- npx -y @es11225599/systemone-mcp
```

### rpx (Rust servers, like npx/bunx)

[`rpx`](https://github.com/es11225599/rpx) runs a Rust MCP server from its crates.io package or a git repo link with a single command — the `npx`/`bunx` equivalent for Rust servers. It downloads/clones once into a local cache, builds once with cargo, then spawns the binary with inherited stdio; later runs reuse the cache without invoking cargo.

Prerequisites: `cargo`/`rustc` and `git` on `PATH`.

Install `rpx` once:

```bash
cargo install rpx
```

Then run this server — from crates.io, pinned to an exact version, or pinned to this repo's `v0.1.1` tag:

```bash
rpx systemone-mcp@0.1.1
rpx https://github.com/es11225599/systemone-mcp@v0.1.1
```

The crate is published on [crates.io](https://crates.io/crates/systemone-mcp): the first form resolves `systemone-mcp@0.1.1` from there, and the second resolves the `v0.1.1` git tag (rpx always resolves a git spec to a definite commit SHA before building).

MCP client config (`rpx` keeps stdout for JSON-RPC and passes `env` through to the server):

```json
{
  "mcpServers": {
    "system-one": {
      "command": "rpx",
      "args": ["systemone-mcp@0.1.1"],
      "env": {
        "SYSTEMONE_BASE_URL": "http://localhost:11434",
        "SYSTEMONE_MODEL": "nimble"
      }
    }
  }
}
```

With the git form, replace the argument with `"https://github.com/es11225599/systemone-mcp@v0.1.1"`.

### Claude Code (rpx)

```bash
claude mcp add system-one \
  -e SYSTEMONE_BASE_URL=http://localhost:11434 \
  -e SYSTEMONE_MODEL=nimble \
  -- rpx systemone-mcp@0.1.1
```

Always pin an exact version/tag as above. A bare `rpx systemone-mcp` or `@latest` resolves to the newest crates.io release at run time, and `@<branch>` follows the branch — what gets built can change between runs without a config change. The first run compiles the server; if that risks an MCP client's startup timeout, run `rpx systemone-mcp@0.1.1` once in a terminal to warm the cache. On Windows, if the first build fails with `LNK1104` on a deeply nested cache path, set `RPX_CACHE_DIR=C:\rpx-cache` and retry. See the rpx README for cache layout, `RPX_VERBOSE=1` diagnostics, and security notes.

### Rust native binary (optional, no Node runtime)

Requires Rust 1.88+.

From a clone:

```bash
cargo build --release
# binary: target/release/systemone-mcp  (target\release\systemone-mcp.exe on Windows)
```

Or install onto your `PATH` — from [crates.io](https://crates.io/crates/systemone-mcp), from this clone, or from git:

```bash
cargo install systemone-mcp
```

```bash
cargo install --path .
```

```bash
cargo install --git https://github.com/es11225599/systemone-mcp
```

Prebuilt Linux / macOS / Windows archives are attached to GitHub Releases by the manual `Publish to npm` workflow (see [Release & publish](#release--publish-maintainers)).

#### Run without installing (`cargo run`)

You can also point an MCP client at `cargo run` from a clone, with nothing added to your `PATH`:

```bash
# Prebuild once so the MCP client's startup handshake isn't delayed by compilation.
cargo build --release --locked
```

```json
{
  "mcpServers": {
    "system-one": {
      "command": "cargo",
      "args": [
        "run",
        "--release",
        "--quiet",
        "--locked",
        "--manifest-path",
        "C:/path/to/systemone-mcp/Cargo.toml"
      ],
      "env": {
        "SYSTEMONE_BASE_URL": "http://localhost:11434",
        "SYSTEMONE_MODEL": "nimble"
      }
    }
  }
}
```

Cargo sends build messages to stderr and only the server's JSON-RPC goes to stdout; `--quiet` silences the build output. If you skip the prebuild, the first launch compiles before answering and may exceed an MCP client's startup timeout. For direct runs you can also execute `target/release/systemone-mcp` itself without Cargo.

MCP client config using an installed binary:

```json
{
  "mcpServers": {
    "system-one": {
      "command": "systemone-mcp",
      "env": {
        "SYSTEMONE_BASE_URL": "http://localhost:11434",
        "SYSTEMONE_MODEL": "nimble"
      }
    }
  }
}
```

If you only built from a clone without `cargo install`, use the absolute path to the binary as `command`.

```bash
claude mcp add system-one \
  -e SYSTEMONE_BASE_URL=http://localhost:11434 \
  -e SYSTEMONE_MODEL=nimble \
  -- systemone-mcp
```

## From a clone (development)

### TypeScript

```bash
npm install
npm run build
SYSTEMONE_BASE_URL=http://localhost:11434 node dist/index.js
```

Windows PowerShell:

```powershell
npm install
npm run build
$env:SYSTEMONE_BASE_URL="http://localhost:11434"; node dist/index.js
```

`npm run dev` (tsx) skips the build for local iteration. `npm test` runs the Vitest suite and `npm run typecheck` checks types. `node bin/systemone-mcp.js` is the same launcher the npm package uses: it runs a bundled Rust binary when present and otherwise falls back to `dist/index.js`.

To test the Rust path locally without the full npm package, stage the binary into the launcher's layout (the directory is gitignored; the publish workflow builds all platforms):

```bash
cargo build --release --locked
mkdir -p binaries/linux-x64
cp target/release/systemone-mcp binaries/linux-x64/
node bin/systemone-mcp.js
```

Platform directory names follow Node's `process.platform` and `process.arch` (`linux-x64`, `linux-arm64`, `darwin-x64`, `darwin-arm64`, `win32-x64`).

### Rust

```bash
cargo run
```

With env overrides (bash):

```bash
SYSTEMONE_BASE_URL=http://localhost:11434 cargo run
```

Windows PowerShell:

```powershell
$env:SYSTEMONE_BASE_URL="http://localhost:11434"; cargo run
```

```bash
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --all -- --check
```

For TypeSafe cloud / Kev / Laya, set `SYSTEMONE_API_KEY` and point `SYSTEMONE_BASE_URL` at that backend (in the MCP client `env` or your shell).

## Release & publish (maintainers)

Releases are manual: pushing a branch or tag does not publish anything and does not create a GitHub Release. There are two independent manual workflows on `main` — run whichever you need (or both, in any order); neither triggers the other:

1. Bump the version in `package.json` and `Cargo.toml` (keep them equal — both workflows verify this), refresh `package-lock.json` if needed, and commit.
2. **npm only** — from the Actions tab on `main`, run **Publish to npm** (`publish-npm.yml`) with `dry_run` left checked. It builds all platform binaries, runs the smoke test, npm tests and packaging checks without side effects. Run it again with `dry_run` unchecked to create or update GitHub Release `v<version>` with the binary archives and `SHA256SUMS`, then publish `@es11225599/systemone-mcp@<version>` to npm via trusted publishing.
3. **crates.io only** — run **Publish to crates.io** (`publish-crates.yml`) with `dry_run` left checked. It runs `cargo test --locked` and `cargo publish --dry-run` without publishing anything. Run it again with `dry_run` unchecked to publish `systemone-mcp@<version>` to crates.io (skipped if that version is already on crates.io, so a re-run is safe). This workflow does not touch npm or GitHub Releases.

One-time setup:

- npm: the trusted publisher must stay configured for workflow filename `publish-npm.yml`.
- crates.io: create a crates.io API token and add it as the `CARGO_REGISTRY_TOKEN` secret under *Settings → Secrets and variables → Actions*. The token needs permission to publish `systemone-mcp` (the crate is live at [crates.io/crates/systemone-mcp](https://crates.io/crates/systemone-mcp)). Dry runs work without the secret.

## Manual parity

Direct HTTP check against an Ollama backend running `nimble` (bypasses MCP, same endpoint the server calls):

```bash
curl http://localhost:11434/v1/systemone \
  -H 'Content-Type: application/json' \
  -d '{"model":"nimble","state":"Our checkout has returned 500 errors since 9am.","questions":{"label":{"type":"choice","instructions":"Which label fits?","criteria":{"billing":"Payments","bug":"Errors","account":"Login"}}}}'
```

Expected: JSON with `model`, `answers.label`, and `usage` (`input_tokens` / `output_tokens`).
