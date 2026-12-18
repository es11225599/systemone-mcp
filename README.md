# systemone-mcp

[![npm version](https://img.shields.io/npm/v/@es11225599/systemone-mcp.svg)](https://www.npmjs.com/package/@es11225599/systemone-mcp) [![npm downloads](https://img.shields.io/npm/dm/@es11225599/systemone-mcp.svg)](https://www.npmjs.com/package/@es11225599/systemone-mcp) [![license: MIT](https://img.shields.io/npm/l/@es11225599/systemone-mcp.svg)](https://github.com/es11225599/systemone-mcp/blob/main/LICENSE) [![node version](https://img.shields.io/node/v/@es11225599/systemone-mcp.svg)](https://www.npmjs.com/package/@es11225599/systemone-mcp)

MCP server for any System One backend (Ollama nimble/tev/clef, TypeSafe jev, Kev, Laya). Available two ways:

- **npm package** — run with `npx` or `bunx`; it ships a prebuilt Rust binary per supported platform and uses a small JS launcher (with a TypeScript fallback on other platforms)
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

### Rust native binary (optional, no Node runtime)

Requires Rust 1.88+.

From a clone:

```bash
cargo build --release
# binary: target/release/systemone-mcp  (target\release\systemone-mcp.exe on Windows)
```

Or install it onto your `PATH`:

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

Releases are manual: pushing a branch or tag does not publish anything and does not create a GitHub Release.

1. Bump the version in `package.json` and `Cargo.toml` (keep them equal), refresh `package-lock.json` if needed, and commit.
2. From the Actions tab on `main`, run **Publish to npm** (`publish-npm.yml`) with `dry_run` left checked. It builds all platform binaries, checks versions, runs the smoke test, npm tests and packaging checks without side effects.
3. Run it again with `dry_run` unchecked. The same workflow creates or updates GitHub Release `v<version>` with the binary archives and `SHA256SUMS`, then publishes `@es11225599/systemone-mcp@<version>` to npm via trusted publishing.

The npm trusted publisher must stay configured for workflow filename `publish-npm.yml`.

## Manual parity

Direct HTTP check against an Ollama backend running `nimble` (bypasses MCP, same endpoint the server calls):

```bash
curl http://localhost:11434/v1/systemone \
  -H 'Content-Type: application/json' \
  -d '{"model":"nimble","state":"Our checkout has returned 500 errors since 9am.","questions":{"label":{"type":"choice","instructions":"Which label fits?","criteria":{"billing":"Payments","bug":"Errors","account":"Login"}}}}'
```

Expected: JSON with `model`, `answers.label`, and `usage` (`input_tokens` / `output_tokens`).
