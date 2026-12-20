#!/usr/bin/env node
// Builds the editor engine for the window (M1_PLAN section 3.3): compiles
// `lexi-wasm` for wasm32-unknown-unknown, then runs the wasm-bindgen tool to write
// the JavaScript package to app/src/lib/engine/pkg/ (git-ignored).
//
// Usage: node scripts/build-wasm.mjs [--release]
//
// The wasm-bindgen tool must be exactly the version of the wasm-bindgen crate in
// Cargo.lock. Install it with:
//   cargo install wasm-bindgen-cli --version <version> --locked
// On the owner's Windows machine Smart App Control blocks that install, so the
// package is built in WSL (CLAUDE.md).

import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const release = process.argv.includes("--release");
const profile = release ? "release" : "debug";
const outDir = join(root, "app", "src", "lib", "engine", "pkg");

function fail(message) {
  console.error(`build-wasm: ${message}`);
  process.exit(1);
}

function run(command, args) {
  const result = spawnSync(command, args, { cwd: root, stdio: "inherit" });
  if (result.error) fail(`could not run ${command}: ${result.error.message}`);
  if (result.status !== 0) fail(`${command} exited with code ${result.status}`);
}

/** The wasm-bindgen crate version locked in Cargo.lock. */
function lockedVersion() {
  const lock = readFileSync(join(root, "Cargo.lock"), "utf8");
  const match = lock.match(/name = "wasm-bindgen"\r?\nversion = "([^"]+)"/);
  if (!match) fail("wasm-bindgen is not in Cargo.lock");
  return match[1];
}

/** The installed wasm-bindgen tool's version, or undefined if it is missing. */
function toolVersion() {
  const result = spawnSync("wasm-bindgen", ["--version"], { encoding: "utf8" });
  if (result.error || result.status !== 0) return undefined;
  return result.stdout.trim().split(/\s+/)[1];
}

const wanted = lockedVersion();
const found = toolVersion();
if (found !== wanted) {
  fail(
    `${found ? `wasm-bindgen ${found} is installed, but` : "the wasm-bindgen tool is missing:"} ` +
      `Cargo.lock needs ${wanted}.\n` +
      `  Install it with: cargo install wasm-bindgen-cli --version ${wanted} --locked`,
  );
}

const cargoArgs = ["build", "-p", "lexi-wasm", "--target", "wasm32-unknown-unknown"];
if (release) cargoArgs.push("--release");
run("cargo", cargoArgs);

/** Cargo's build folder, which CARGO_TARGET_DIR or a config file may move. */
function targetDir() {
  const result = spawnSync("cargo", ["metadata", "--format-version", "1", "--no-deps"], {
    cwd: root,
    encoding: "utf8",
    maxBuffer: 16 * 1024 * 1024,
  });
  if (result.error || result.status !== 0) fail("cargo metadata failed");
  return JSON.parse(result.stdout).target_directory;
}

const wasm = join(targetDir(), "wasm32-unknown-unknown", profile, "lexi_wasm.wasm");
run("wasm-bindgen", [wasm, "--out-dir", outDir, "--target", "web"]);
console.log(`build-wasm: engine (${profile}) written to app/src/lib/engine/pkg`);
