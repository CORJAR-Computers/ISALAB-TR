#!/usr/bin/env bash
# ─────────────────────────────────────────────────────────────────────────────
# scripts/fetch-firebird.sh
#
# Equivalente en bash de scripts/fetch-firebird.ps1, para el job Linux de
# release.yml (el runner ubuntu-latest no tiene pwsh). Misma fuente de verdad:
# la URL se deriva de FIREBIRD_VERSION y el ZIP se verifica con sha256sum antes
# de expandirse, igual que en Windows se verifica con Get-FileHash.
#
# El ZIP no tiene carpeta envolvente única: se localiza fbclient.dll (raíz o
# subcarpeta) y se copia su árbol completo. Antes de copiar se vacía el destino
# salvo README.md y firebird.conf.example, que son del repo (el glob de recursos
# los empaqueta): así un cambio de versión no deja piezas viejas del motor en
# una máquina local.
#
# Versión y checksum se toman del entorno (env del workflow):
#   FIREBIRD_VERSION=5.0.3.1683-0
#   FIREBIRD_ZIP_SHA256=3e3c38fd…
#
# Uso:  bash scripts/fetch-firebird.sh src-tauri/binaries/firebird
# ─────────────────────────────────────────────────────────────────────────────
set -euo pipefail

dest="${1:-}"
version="${FIREBIRD_VERSION:-}"
sha="${FIREBIRD_ZIP_SHA256:-}"

if [ -z "$dest" ]; then
  echo "uso: fetch-firebird.sh <destino>" >&2
  exit 1
fi
if [ -z "$version" ]; then
  echo "FIREBIRD_VERSION no está definido (ni en el entorno)." >&2
  exit 1
fi
if [ -z "$sha" ]; then
  echo "FIREBIRD_ZIP_SHA256 no está definido (ni en el entorno)." >&2
  exit 1
fi

# El tag de la release es la versión sin la revisión de build: 5.0.3.1683-0 → v5.0.3.
tag="v$(printf '%s' "$version" | sed -E 's/\.[0-9]+-[0-9]+$//')"
url="https://github.com/FirebirdSQL/firebird/releases/download/${tag}/Firebird-${version}-windows-x64.zip"

# Directorio temporal único: dos jobs pueden compartir máquina y un intento
# fallido no debe dejar restos que ensucien el siguiente.
tmp="$(mktemp -d)"
cleanup() { rm -rf "$tmp"; }
trap cleanup EXIT

echo "Descargando Firebird ${version} desde ${url} ..."
curl -fsSL -o "$tmp/firebird5.zip" "$url"

# Un ZIP alterado en el CDN no se expande nunca: se corta aquí.
actual="$(sha256sum "$tmp/firebird5.zip" | cut -d' ' -f1)"
expected="$(printf '%s' "$sha" | tr '[:upper:]' '[:lower:]')"
if [ "$actual" != "$expected" ]; then
  echo "SHA256 del ZIP de Firebird no coincide: esperado ${sha}, obtenido ${actual}" >&2
  exit 1
fi
echo "SHA256 verificado: ${actual}"

unzip -q "$tmp/firebird5.zip" -d "$tmp/expanded"

dll="$(find "$tmp/expanded" -name fbclient.dll -print -quit)"
if [ -z "$dll" ]; then
  echo "fbclient.dll no se encontró en el ZIP de Firebird" >&2
  exit 1
fi
src="$(dirname "$dll")"

mkdir -p "$dest"

# Restos de una extracción anterior: solo se borra lo que no es del repo, y
# solo con el ZIP ya verificado y expandido en el directorio temporal.
find "$dest" -mindepth 1 -maxdepth 1 \
  ! -name README.md ! -name firebird.conf.example \
  -exec rm -rf {} +

cp -R "$src"/. "$dest"/

if [ ! -f "$dest/fbclient.dll" ]; then
  echo "fbclient.dll no se copió a ${dest}" >&2
  exit 1
fi
echo "Firebird ${version} listo en ${dest}"
