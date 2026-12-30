#!/usr/bin/env bash
# Compila pharma-api y pharma para la nube, dentro de docker, y arma la carpeta que se sube.
#   bash deploy/nube/compilar.sh [commit]      (sin commit usa HEAD; lo que no tiene commit no entra)
# Trabaja en ~/.cache/rutbusiness-nube, o en RB_COMPILAR si está puesta. No escribe en el repo.
set -euo pipefail

repo=$(git -C "$(dirname "$0")" rev-parse --show-toplevel)
commit=$(git -C "$repo" rev-parse --verify "${1:-HEAD}^{commit}")
trabajo=$(realpath -m "${RB_COMPILAR:-$HOME/.cache/rutbusiness-nube}")
case $trabajo/ in "$repo"/*) echo "compilar: RB_COMPILAR tiene que estar fuera del repo" >&2 && exit 1 ;; esac

rm -rf "$trabajo/fuente"
mkdir -p "$trabajo"/{fuente,cargo,target,versiones}
# -m pone la hora de ahora: con la del commit, cargo daría por compilado lo que cambió.
git -C "$repo" archive "$commit" | tar -xm -C "$trabajo/fuente"

# RUSTUP_TOOLCHAIN evita que rust-toolchain.toml baje componentes que aquí no se usan.
docker run --rm --platform linux/amd64 --user "$(id -u):$(id -g)" \
	-v "$trabajo/fuente:/fuente" -v "$trabajo/cargo:/cargo" -v "$trabajo/target:/target" -w /fuente \
	-e HOME=/tmp -e CARGO_HOME=/cargo -e CARGO_TARGET_DIR=/target -e RUSTUP_TOOLCHAIN=1.95.0 \
	rust:1.95.0-bookworm \
	cargo build --locked --release -p api -p cli --bin pharma-api --bin pharma

bash "$trabajo/fuente/deploy/nube/empaquetar.sh" "$trabajo/target/release" "$commit" "$trabajo/versiones/$commit"
echo "listo para subir: $trabajo/versiones/$commit"
