#!/usr/bin/env bash
set -euo pipefail
for tool in git make cc arm-none-eabi-gcc 3gxtool; do
    command -v "$tool"
done
test -s "$DEVKITPRO/libctru/lib/libctru.a"
rustc +nightly-2024-03-21 --version
if ! python3 -m venv /opt/pokereader-tests; then
    apt-get update
    DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends python3 python3-venv
    python3 -m venv /opt/pokereader-tests
fi
/opt/pokereader-tests/bin/python -m pip install --only-binary=:all: unicorn==2.1.4
make lint test
make
/opt/pokereader-tests/bin/python tests/check_3gx_startup.py out/default.3gx
sha256sum out/default.3gx
