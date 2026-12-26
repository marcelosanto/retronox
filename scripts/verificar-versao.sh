#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
versao() {
    tr -d "\r" < "$1" | sed -n 's/^version = "\(.*\)"/\1/p' | head -1
}
v=$(versao Cargo.toml)
test -n "$v"
for caminho in ../capixaba-emu/Cargo.toml ../capixaba-emu/crates/capixaba-frontend/Cargo.toml; do
    if [ "$(versao "$caminho")" != "$v" ]; then
        echo "Esperava $v em $caminho" >&2
        exit 1
    fi
done
nome=$(echo "$v" | tr -d '-')
grep -Fq "versionName \"$nome\"" android/app/build.gradle
if [ -n "${1:-}" ] && [ "$1" != "v$nome" ]; then
    echo "Tag esperada: v$nome" >&2
    exit 1
fi
echo "$nome"
