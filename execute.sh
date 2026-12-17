#!/bin/bash
set -e

# Prerequisites check
rustup target list | grep -q "wasm32-unknown-unknown (installed)" || {
    echo "Installing wasm32-unknown-unknown target..."
    rustup target add wasm32-unknown-unknown
}
command -v wasm-bindgen >/dev/null || {
    echo "Installing wasm-bindgen-cli..."
    cargo install wasm-bindgen-cli
}

DIR="target/"
if [ -d "$DIR" ]; then
    rm -rf "$DIR"
    echo "Removed $DIR"
else
    echo "$DIR does not exist"
fi

# Build WASM frontend
echo "Building WASM frontend..."
cargo build --release --target wasm32-unknown-unknown --features wasm
wasm-bindgen --target web --out-dir target/dx/garay/release/web/assets target/wasm32-unknown-unknown/release/garay-wasm.wasm

# Copy public assets (favicon, CSS) and index.html
echo "Copying frontend assets..."
cp -r src/ui/public/* target/dx/garay/release/web/
cp src/ui/index.html target/dx/garay/release/web/

# Run server (listens on 0.0.0.0:3000, serves WASM at /)
echo "Starting server on http://localhost:3000"
cargo run --features native --bin garay
