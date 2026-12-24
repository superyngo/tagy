#!/usr/bin/env bash
# Builds web/dist on Cloudflare's machine (x86_64 Linux), which has no Rust, wasm-pack or Deno.
# The versions are those the page was tested with; a download that is not the expected file stops the build.
set -euo pipefail
cd "$(dirname "$0")"

RUST=1.98.1
WASM_PACK=0.15.0
WASM_PACK_SHA256=c09f971ecaed9a2efc80fdcea7a00ef6b53c7fadc8c57d1f61b53a6aa66b668a
DENO=2.9.9
DENO_SHA256=96d071a7efe3104f3aab665ea4cfd7be8268a9b0e1ecdb4648b0108da91dd909

tools=$(mktemp -d)
export CARGO_HOME="$tools/cargo" RUSTUP_HOME="$tools/rustup"
export PATH="$tools:$CARGO_HOME/bin:$PATH"

# download <address> <sha256> <file>
download() {
  curl -fsSL --proto '=https' --retry 3 -o "$tools/$3" "$1"
  echo "$2  $tools/$3" | sha256sum --check --quiet
}

curl -fsSL --proto '=https' --retry 3 https://sh.rustup.rs |
  sh -s -- -y --no-modify-path --profile minimal --default-toolchain "$RUST" --target wasm32-unknown-unknown

pack="wasm-pack-v$WASM_PACK-x86_64-unknown-linux-musl"
download "https://github.com/wasm-bindgen/wasm-pack/releases/download/v$WASM_PACK/$pack.tar.gz" \
  "$WASM_PACK_SHA256" wasm-pack.tar.gz
tar -xzf "$tools/wasm-pack.tar.gz" -C "$tools" --strip-components=1 "$pack/wasm-pack"

download "https://github.com/denoland/deno/releases/download/v$DENO/deno-x86_64-unknown-linux-gnu.zip" \
  "$DENO_SHA256" deno.zip
unzip -q "$tools/deno.zip" -d "$tools"

deno task build
# The tests that need no browser.
deno test --allow-read --allow-write --allow-env --allow-run tests/core_test.ts tests/strings_test.ts
