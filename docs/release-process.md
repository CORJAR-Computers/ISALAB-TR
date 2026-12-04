# Proceso de release de ISALAB

> Cómo preparar, verificar y publicar una nueva versión. Referencia rápida
> de comandos al final (§9). El texto del popup que ven los usuarios al
> actualizarse vive en `.github/updater-notes.md`; las notas completas de
> cada versión, en `CHANGELOG.md`.

## 0. Requisitos previos

- `master` verde en CI (fmt, clippy, tests Rust sobre Firebird real,
  frontend, E2E) y sincronizado con `origin/master`.
- **No se crea el tag hasta que el CI del commit de release esté verde**
  (Backend, Frontend y E2E del run de `master`; no el de un push anterior).
  El tag dispara un build completo y una release, y un tag rojo ya no se
  retira sin rehacer tag y release. Detalle en §4.
- Acceso que permita empujar el tag y editar el release (branch protection
  exige los 3 checks; con bypass de admin el push pasa y los checks corren
  después).

## 1. Elegir el número de versión

SemVer sobre lo acumulado en `[Unreleased]` del CHANGELOG:

- solo correcciones → patch (`1.4.1`)
- funcionalidad nueva → minor (`1.5.0`) — v1.1.0 fue minor por las
  referencias de referencia manuales
- cambio incompatible → major

## 2. Subir la versión (6 sitios)

`package.json`, `package-lock.json` (raíz y paquete `""`),
`src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` y `src-tauri/Cargo.lock`
(este último se reescribe solo con `cargo check`):

```bash
# package.json + package-lock.json: solo los dos campos del paquete raíz.
npm version 1.5.0 --no-git-tag-version --allow-same-version

# Cargo.toml: ancla ^version, porque las dependencias también traen `version =`.
# tauri.conf.json: el `"version"` del proyecto es único, pero revísalo a mano.
sed -i 's/^version = "1.4.0"/version = "1.5.0"/' src-tauri/Cargo.toml
sed -i 's/"version": "1.4.0"/"version": "1.5.0"/' src-tauri/tauri.conf.json
(cd src-tauri && cargo check -q)
```

**No usar `sed` sobre `package-lock.json`** (esta guía lo recomendaba hasta la
1.4.0). El lock tiene una entrada `"version"` por cada una de las ~540
dependencias: un `sed` de la versión vieja reescribe también las que
casualmente coinciden con ella (`tinyexec` y
`decode-named-character-reference` iban en 1.3.0 cuando el proyecto era
1.3.0), deja dependencias declaradas con la versión del proyecto y rompe el
`npm ci` de CI. `npm version` reescribe solo `version` y
`packages[""].version`. `--allow-same-version` permite repetir el paso si el
commit de release se rehace.

Verificación: no debe quedar rastro de la versión de origen fuera de
historia, y el diff del lock debe contener **solo** esas dos líneas (no una
entrada de dependencia):

```bash
grep -rn '"version": "1.4.0"\|^version = "1.4.0"' package.json package-lock.json src-tauri/tauri.conf.json src-tauri/Cargo.toml
git diff package-lock.json
```

## 3. CHANGELOG + texto del popup

- **`CHANGELOG.md`**: convertir `## [Unreleased]` en
  `## [1.5.0] - YYYY-MM-DD`, con un párrafo-resumen del release arriba
  (formato de v1.3.0/v1.4.0: negrita inicial, tabla de métricas si aplica).
  En el mismo commit, **volver a abrir una `## [Unreleased]` vacía** justo
  debajo de `# Changelog` y encima de la sección recién cerrada: es donde se
  acumula el siguiente release, y sin ella el primero que documente algo
  tiene que inventarse el hueco.
- **`.github/updater-notes.md`**: español, **primera línea exactamente
  `ISALAB 1.5.0`**, una viñeta por novedad (4–6 líneas en total). El
  workflow valida esa primera línea: si quedó vieja, la build usa el texto
  genérico «ISALAB v1.5.0» y emite un `::warning::` en el resumen del run —
  la release no se bloquea, pero el popup sale sin detalle.

## 4. Commit de release, CI verde, tag y push

El tag se crea **después** de que el CI de ese mismo commit esté verde:

```bash
git add -A && git commit -m "chore(release): preparar v1.5.0, ..."
git push origin master

# Esperar el run de CI de ESE commit y confirmarlo (Backend, Frontend, E2E).
gh run list --branch master --limit 1
gh run watch <id-del-run>
```

**Regla: no se taggea con el CI rojo ni en curso.** `release.yml` no consulta
el CI: construiría, firmaría y crearía el borrador igual, y quedaría un tag y
una release sobre un commit que no pasa fmt/clippy/tests, que ya no se puede
retirar sin rehacer tag y release. Si el CI del commit de release falla, se
corrige con commits normales y se repite este paso: el tag aún no existe.

Con el run en verde:

```bash
git tag -a v1.5.0 -m "Release v1.5.0"
git push origin v1.5.0
```

Empujar el **tag** dispara `.github/workflows/release.yml`: build NSIS
nativo en el runner self-hosted → firma minisign del instalador
(`tauri signer sign`) → generación de `latest.json` (notas desde
`.github/updater-notes.md`, con validación de versión) → **GitHub Release
en borrador** con el instalador, el `.sig` y el manifiesto. Si la máquina
del runner está apagada, o el runner falla (ver §10): fallback cross-compile
con `workflow_dispatch` (input `tag`).

## 5. Draft: revisión pre-publicación

Los usuarios no ven nada todavía; el endpoint del updater sigue sirviendo
la versión anterior. El HEAD anónimo de los assets da 404 — es lo esperado
(en un borrador son privados); para revisarlos usar `gh` (autenticado):

1. Esperar el run de Release (~50 min) y confirmar los tres assets en
   estado `uploaded`.
2. **Notas de la página**: reemplazar el cuerpo autogenerado
   (`generate_release_notes` deja «What's Changed» + enlace de
   comparación) por las notas en español de la versión — estilo house:
   párrafo de apertura en negrita, secciones planas sin emojis, y el enlace
   de comparación al final. Fuente: la sección recién escrita del
   CHANGELOG, traducida a lenguaje de usuario.
3. **Auditar el feed del draft**: descargar `latest.json` con `gh` y
   verificar `version`, `notes`, `url` y que la `signature` siga siendo la
   del instalador (el `.sig` es la forma base64 de la firma embebida).

## 6. Publicar y verificar en caliente

Publicar **es** activar el feed: en ese instante el release se vuelve
visible, recibe la insignia Latest, y
`.../releases/latest/download/latest.json` pasa a servir la nueva versión
a toda la base instalada.

```bash
gh release edit v1.5.0 --draft=false
npm run verify-updater
```

`npm run verify-updater` es el dry-run de extremo a extremo
(`scripts/verify-updater.mjs`): fetch del endpoint, comparación semver,
texto del popup que vería el usuario, descarga del instalador y
verificación minisign con la pubkey embebida en `tauri.conf.json`
(algoritmo exacto de `minisign-verify`: Ed25519 sobre blake2b-512 del
instalador + firma global sobre la firma del archivo y el trusted
comment). Debe terminar con todos los checks en ✅ y exit 0, en ~2 minutos.

Notas sobre su salida: contra el feed recién publicado y el repo ya con el
bump, el paso de versión concluye «misma versión» (y valida el resto
igual); contra un feed viejo concluye «hay actualización». Si el feed
estuviera roto (404, firma inválida), falla con exit 1 — en ese caso,
reconvertir el release a borrador (`gh release edit v1.5.0 --draft=true`)
deja de exponerlo de inmediato.

## 7. Post-release

- Vigilar adopción:
  `gh api repos/CORJAR-Computers/ISALAB-TR/releases/latest --jq '.assets[] | {name, downloadCount}'`.
- Las migraciones nuevas (p. ej. 0022/0023/0024) corren solas en el primer
  arranque de cada cliente; la 0023 poda `EVENT_LOG` >30 días, así que los
  backups locales encogen tras la primera ejecución de la nueva versión.
- Si se publica una corrección del proceso o del CHANGELOG, es un commit
  normal en `master`; no toca el tag ya construido.

## 8. Qué control existe y por qué

| Control | Qué garantiza |
|---|---|
| Firma minisign (`.sig` + `signature` del feed) | El binario que instala el cliente salió del pipeline; la clave privada solo vive en los secretos del repo/runner. Verificada contra la pubkey embebida en `tauri.conf.json`. |
| Primera línea de `updater-notes.md` | El popup muestra `notes` textual; el workflow valida la versión y cae al genérico con warning si está vieja. |
| `npm run verify-updater` | La cadena completa (feed coherente + instalador firmado) funciona tal como la vivirá un cliente. |
| Release en borrador | El build puede revisarse sin exponer nada; publicar es un gesto explícito. |

## 9. Referencia rápida

```bash
# 0. master verde y sincronizado
git checkout master && git pull
gh run list --branch master --limit 1

# 1–3. bump, CHANGELOG y popup (ejemplo 1.4.0 → 1.5.0)
npm version 1.5.0 --no-git-tag-version --allow-same-version
sed -i 's/^version = "1.4.0"/version = "1.5.0"/' src-tauri/Cargo.toml
sed -i 's/"version": "1.4.0"/"version": "1.5.0"/' src-tauri/tauri.conf.json
(cd src-tauri && cargo check -q)
git diff package-lock.json   # solo las dos líneas del paquete raíz
$EDITOR CHANGELOG.md .github/updater-notes.md

# 4. commit + push; esperar CI verde del commit; solo entonces tag
git add -A && git commit -m "chore(release): preparar v1.5.0"
git push origin master
gh run list --branch master --limit 1 && gh run watch <id-del-run>
git tag -a v1.5.0 -m "Release v1.5.0"
git push origin v1.5.0

# 5. draft: esperar build, notas de página, auditoría del feed
gh run watch   # workflow Release
gh release edit v1.5.0 --title "v1.5.0" --notes-file notas-v1.5.0.md
gh release download v1.5.0 --pattern "latest.json" && cat latest.json

# 6. publicar y verificar en caliente
gh release edit v1.5.0 --draft=false
npm run verify-updater
```

## 10. Runner self-hosted de release (`isalab-release-win`)

Máquina `SERVCORJAR` (Windows), servicio
`actions.runner.CORJAR-Computers-ISALAB-TR.isalab-release-win`, directorio
`D:\actions-runner`, etiquetas `self-hosted, Windows, X64, isalab-release`.
Solo lo usa `release.yml` (tags y nunca PRs); el runner no está expuesto a
código de terceros.

### Requisitos de la máquina

| Requisito | Por qué |
|---|---|
| Git for Windows **con Git Bash** y `<Git>\bin` accesible | Las acciones compuestas (`dtolnay/rust-toolchain` entre ellas) declaran `shell: bash` |
| Node 24+ y npm | `npm ci`, `npx tauri build` |
| Rust (rustup) con target `x86_64-pc-windows-msvc` y Build Tools C++ | compilación nativa del instalador |
| Escritura en `_work` y `src-tauri\target` | build y caché de cargo |

### Síntoma y causa de `bash: command not found`

Un push de tag falla en `Build & Release` a los pocos segundos, en el paso
`Install Rust`:

```
##[error]bash: command not found
```

`dtolnay/rust-toolchain@stable` es una acción compuesta y sus pasos internos
ejecutan `shell: bash`. El instalador de Git para Windows, con la opción por
defecto («Git from the command line and also from 3rd-party software»), añade
al PATH **solo** `<Git>\cmd` (donde vive `git.exe`), no `<Git>\bin` (donde vive
`bash.exe`). El runner corre como servicio, así que hereda el PATH de máquina:
`git` resuelve y `bash` no.

```powershell
[Environment]::GetEnvironmentVariable('Path','Machine') -split ';' | Select-String 'Git'
# D:\Git\cmd          <- bash.exe NO está en esta carpeta
Test-Path 'D:\Git\bin\bash.exe'   # True: Git Bash está instalado, solo falta en el PATH
```

### Corrección aplicada (en el repo)

`release.yml` ejecuta, antes de `Install Rust` y solo en runners self-hosted de
Windows, el paso **`Expose Git Bash on PATH`**: localiza `bash.exe` partiendo
de la ubicación de `git.exe` (con las rutas estándar de Git for Windows como
alternativa), lo añade al PATH del job con `GITHUB_PATH` e imprime
`bash --version`. Así el workflow no depende de cómo esté configurada la
máquina, y si no hubiera Git Bash el job falla con un mensaje explícito en vez
de con el error opaco de la acción.

El mismo paso está en `runner-smoke.yml`, que sirve para comprobarlo sin
publicar nada:

```bash
gh workflow run runner-smoke.yml
gh run list --workflow=runner-smoke.yml --limit 1
```

### Refuerzo opcional en la máquina

Para que `<Git>\bin` esté disponible en cualquier workflow o acción futura
(sobrevive a cambios de `release.yml`). Requiere administrador y **reiniciar el
servicio**, porque un proceso en marcha no hereda el PATH nuevo:

```powershell
[Environment]::SetEnvironmentVariable('Path',
  [Environment]::GetEnvironmentVariable('Path','Machine') + ';D:\Git\bin', 'Machine')
Restart-Service 'actions.runner.CORJAR-Computers-ISALAB-TR.isalab-release-win'
```

No es necesario para que el release funcione: el paso del workflow ya cubre ese
caso.

### Mientras el runner no esté disponible: el fallback es la vía normal

Si la máquina está apagada o el runner sigue roto, **no** hace falta arreglarlo
para publicar. El job `release-fallback` cross-compila desde `ubuntu-latest`
con cargo-xwin y produce el mismo trío de assets (instalador NSIS, `.sig` y
`latest.json`), sin firma Authenticode de SignPath:

```bash
gh workflow run release.yml -f tag=v1.5.0
```

El run del tag que falló no deja nada a medias: muere antes de
`Create GitHub Release`, así que no existe borrador y el fallback crea el suyo
con `skipIfReleaseExists: true` (ese flag solo evita pisar un borrador que ya
existiera). Revisar después con `gh run list --workflow=release.yml` y seguir
en §5.

### Vigilancia automática del runner

`runner-watchdog.yml` corre todos los días a las 10:00 UTC en un runner
hospedado por GitHub, precisamente para que funcione cuando el self-hosted está
apagado. Mira el historial de `smoke-real.yml` y abre (o actualiza) una
incidencia titulada «Runner del smoke sin señal» cuando:

- la última ejecución falló o lleva más de 2 h en cola,
- el último smoke correcto tiene 8 días o más (la cadencia es semanal),
- o nunca ha habido un smoke correcto.

En cuanto vuelve a haber un smoke correcto, la incidencia se cierra sola. El
job no se marca en rojo: deja un `::warning` en el resumen y usa la incidencia
como aviso durable, para que un fallo del propio watchdog no se confunda con el
runner caído. El smoke lleva además `concurrency: smoke-real` para que un
disparo manual y el semanal se encolen en vez de pisarse en la misma máquina.

Si el repositorio pasa 60 días sin actividad, GitHub desactiva los workflows
programados (el smoke y el watchdog incluidos); se reactivan desde la pestaña
Actions con «Enable workflow».

## 11. Reetiquetar un tag cuyo release nunca se publicó

Un tag solo es inmutable cuando su release es visible: mientras siga en
borrador, ninguna instalación lo conoce (`releases/latest` sirve la versión
anterior) y el build puede rehacerse sobre `master` si quedó atrás. Es el caso
de la 1.4.0, cuyo borrador se había construido 12 commits antes de `master` y
salía sin las correcciones de dependencias:

```bash
# 1. Borrar el borrador y el tag (local y remoto).
gh release delete v1.4.0 --yes
git tag -d v1.4.0
git push origin :refs/tags/v1.4.0

# 2. Tag nuevo sobre el commit de release, ya con el CI verde.
git tag -a v1.4.0 -m "Release v1.4.0"
git push origin v1.4.0

# 3. Ese push encola el job nativo en el runner self-hosted. Si la máquina
#    está apagada el job se queda en cola: cancelarlo antes de lanzar el
#    fallback, porque si el runner se enciende más tarde ese job reharía la
#    release y la devolvería a borrador (el fallback usa
#    skipIfReleaseExists, el job nativo no).
gh run list --workflow=release.yml --limit 1
gh run cancel <id-del-run-en-cola>

# 4. Fallback cross-compile y seguir en §5.
gh workflow run release.yml -f tag=v1.4.0
```

Nunca se reetiqueta un release **publicado**: los clientes ya validaron el
`latest.json` con la firma de ese instalador y el feed cambiaría bajo sus pies.
