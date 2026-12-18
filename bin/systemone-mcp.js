#!/usr/bin/env node
import { spawn } from "node:child_process";
import { chmodSync, existsSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const packageRoot = dirname(dirname(fileURLToPath(import.meta.url)));
const binaryName = process.platform === "win32" ? "systemone-mcp.exe" : "systemone-mcp";
const binaryPath = join(packageRoot, "binaries", `${process.platform}-${process.arch}`, binaryName);

let command = process.execPath;
let args = [join(packageRoot, "dist", "index.js")];

if (existsSync(binaryPath)) {
  if (process.platform !== "win32") {
    try {
      chmodSync(binaryPath, 0o755);
    } catch {
      // Already executable or read-only; spawn will report if it cannot run.
    }
  }
  command = binaryPath;
  args = [];
}

const child = spawn(command, args, { stdio: "inherit" });

child.on("error", (error) => {
  console.error(`Error: failed to start systemone-mcp: ${error.message}`);
  process.exit(1);
});

child.on("exit", (code) => {
  process.exit(code ?? 1);
});

if (process.platform !== "win32") {
  for (const signal of ["SIGINT", "SIGTERM", "SIGHUP"]) {
    process.on(signal, () => {
      if (!child.killed) {
        child.kill(signal);
      }
    });
  }
}
