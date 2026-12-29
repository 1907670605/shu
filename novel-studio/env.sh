# Keep local account names and source paths out of runtime diagnostics in
# redistributable binaries. Preserve custom build flags if already present.
if [ -z "${RUSTFLAGS:-}" ] && [ -z "${CARGO_ENCODED_RUSTFLAGS:-}" ] && [ -n "${HOME:-}" ]; then
  export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$HOME=/build"
fi
# Source from novel-studio/. Only opt in to a project-local Rust toolchain
# when it is present. Clean clones can use an ordinary rustup installation.
if [ -x "$PWD/.tools/cargo/bin/cargo" ] && [ -d "$PWD/.tools/rustup/toolchains" ]; then
  export RUSTUP_HOME="$PWD/.tools/rustup" CARGO_HOME="$PWD/.tools/cargo"
  export PATH="$CARGO_HOME/bin:$PATH"
fi
