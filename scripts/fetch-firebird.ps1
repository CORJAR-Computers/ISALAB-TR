# ─────────────────────────────────────────────────────────────────────────────
# scripts/fetch-firebird.ps1
#
# Descarga el runtime de Firebird 5 Embedded desde el release oficial, verifica
# su SHA256 y lo expande en -Destination. Lo usan los jobs de Windows de
# ci.yml (backend, que lo cachea sin podar, y tauri-build, que lo empaqueta),
# el job principal de release.yml y smoke-real.yml: ningún workflow repite la
# URL, y todos comparten la versión y el checksum del env del workflow.
#
# El ZIP no tiene carpeta envolvente única: se localiza fbclient.dll (raíz o
# subcarpeta) y se copia su árbol completo. Antes de copiar se vacía
# -Destination salvo README.md y firebird.conf.example, que son del repo (el
# glob de recursos los empaqueta): así un cambio de versión no deja piezas
# viejas del motor en una máquina local.
#
# Versión y checksum salen del entorno (env del workflow), no de parámetros:
#   FIREBIRD_VERSION=5.0.3.1683-0
#   FIREBIRD_ZIP_SHA256=3e3c38fd…
#
# Uso:  pwsh -File scripts/fetch-firebird.ps1 -Destination src-tauri/binaries/firebird
# ─────────────────────────────────────────────────────────────────────────────

param(
  # Directorio donde queda el árbol del motor (se crea si no existe).
  [Parameter(Mandatory = $true)]
  [string]$Destination
)

$ErrorActionPreference = "Stop"

$Version = $env:FIREBIRD_VERSION
$Sha256 = $env:FIREBIRD_ZIP_SHA256

if (-not $Version) {
  throw "FIREBIRD_VERSION no está definido en el entorno."
}
if (-not $Sha256) {
  throw "FIREBIRD_ZIP_SHA256 no está definido en el entorno."
}

# El tag de la release es la versión sin la revisión de build: 5.0.3.1683-0 → v5.0.3.
$tag = "v" + ($Version -replace "\.\d+-\d+$", "")
$url = "https://github.com/FirebirdSQL/firebird/releases/download/$tag/Firebird-$Version-windows-x64.zip"

# Nombres únicos en %TEMP%: dos jobs pueden compartir máquina y un intento
# fallido no debe dejar restos que ensucien el siguiente.
$stamp = [guid]::NewGuid().ToString("N")
$zip = Join-Path $env:TEMP "firebird5-$stamp.zip"
$tmp = Join-Path $env:TEMP "firebird5-$stamp"

try {
  Write-Host "Descargando Firebird $Version desde $url ..."
  Invoke-WebRequest -Uri $url -OutFile $zip -UseBasicParsing

  # Un ZIP alterado en el CDN no se expande nunca: se corta aquí.
  $actual = (Get-FileHash -Path $zip -Algorithm SHA256).Hash.ToLowerInvariant()
  if ($actual -ne $Sha256.Trim().ToLowerInvariant()) {
    throw "SHA256 del ZIP de Firebird no coincide: esperado $Sha256, obtenido $actual"
  }
  Write-Host "SHA256 verificado: $actual"

  Expand-Archive -Path $zip -DestinationPath $tmp -Force

  $dll = Get-ChildItem $tmp -Recurse -Filter fbclient.dll | Select-Object -First 1
  if (-not $dll) {
    throw "fbclient.dll no se encontró en el ZIP de Firebird"
  }
  $src = Split-Path $dll.FullName -Parent

  New-Item -ItemType Directory -Force -Path $Destination | Out-Null

  # Restos de una extracción anterior: solo se borra lo que no es del repo, y
  # solo con el ZIP ya verificado y expandido en %TEMP%.
  $keep = @("README.md", "firebird.conf.example")
  Get-ChildItem -Path $Destination -Force |
    Where-Object { $keep -notcontains $_.Name } |
    Remove-Item -Recurse -Force

  Copy-Item (Join-Path $src "*") -Destination $Destination -Recurse -Force

  if (-not (Test-Path (Join-Path $Destination "fbclient.dll"))) {
    throw "fbclient.dll no se copió a $Destination"
  }
  Write-Host "Firebird $Version listo en $Destination"
}
finally {
  Remove-Item $zip -Force -ErrorAction SilentlyContinue
  Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
}
