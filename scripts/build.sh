#!/usr/bin/env bash
# Build the program for the Push: static, x86_64 Linux. Needs Docker, no Rust.
#
#   scripts/build.sh          the program, into ./push2
#   LOCAL=FOLDER ...          push-forward's commits from this folder, not from GitHub: for one that is not there yet
#
# Same image, target and flags as push-forward's scripts/rust-program.sh. Cargo's downloads and what it has
# built stay in build/cargo: the first run takes some minutes, it fetches push-forward.
set -euo pipefail
cd "$(dirname "$0")/.."

IMAGE=rust:1.92.0-bullseye@sha256:c6d501c039204c21e9fa374f234bd41bdc8b36cfd455a407ef145d9bef19f2b7
TARGET=x86_64-unknown-linux-musl

FROM=() SET=:
if [ -n "${LOCAL:-}" ]; then
    [ -d "$LOCAL/.git" ] || { echo "no repository: $LOCAL" >&2; exit 1; }
    FROM=(-v "$LOCAL":/push-forward:ro -e CARGO_NET_GIT_FETCH_WITH_CLI=true)
    # git config: the git of this image does not know GIT_CONFIG_COUNT. safe.directory: the folder belongs to somebody else
    SET="git config --global url.file:///push-forward.insteadOf https://github.com/keremimo/push-forward
        git config --global safe.directory '*'"
fi

mkdir -p build/cargo
trap 'rm -f push2.new' EXIT
# Sources in as tar, program out on stdout: a shared folder can show an old state for a moment
COPYFILE_DISABLE=1 tar -cf - Cargo.toml Cargo.lock src | docker run --rm -i --platform linux/amd64 \
    -e RUSTUP_TOOLCHAIN=1.92.0 -e CARGO_HOME=/cargo -e CARGO_TARGET_DIR=/cargo/target -v "$PWD/build/cargo":/cargo ${FROM[@]+"${FROM[@]}"} "$IMAGE" \
    sh -ec "mkdir -p /w; cd /w; tar -xf -; $SET
        rustup target add $TARGET >&2
        cargo build --release --locked --target $TARGET >&2; cat /cargo/target/$TARGET/release/push2" >push2.new
[ "$(head -c 4 push2.new | tail -c 3)" = ELF ] || { echo "no program came out" >&2; exit 1; }
chmod 755 push2.new
mv push2.new push2
