# Changelog

All notable changes to ISALAB will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

### Security

- **Dependencias Rust con avisos de RustSec**: `lettre` 0.11.26, `serde_json`
  1.0.157 y `zbus` 5.19.1 en `Cargo.lock` cierran las 9 vulnerabilidades
  nuevas que hacían fallar `cargo audit` en CI (`RUSTSEC-2026-0665` a
  `RUSTSEC-2026-0669`, `RUSTSEC-2026-0649`/`0650`/`0659` y
  `RUSTSEC-2026-0724`).

### Fixed

- **Nombre por defecto de CSV y copias de seguridad**: usaba la fecha UTC
  (`toISOString`), así que después de las 19:00 en Colombia proponía el día
  siguiente. Ahora usa `localDateISO()`.

## [1.4.0] - 2026-12-04

### 🎯 Release Summary

La 1.4 convierte la copia de seguridad en una copia de verdad: `gbak` escribe
un `.fbk` y la app lo restaura al momento en un temporal para comprobar el
esquema y los conteos, una copia que no restaura se reporta como error y nunca
se da por buena, y el panel muestra la última copia verificada y avisa a los
dos días. El respaldo deja de depender del usuario: en modo remoto corre solo
al arrancar y conserva las 14 últimas, el migrador exige una copia verificada
antes de tocar una base con datos, y en CI la descarga de Firebird pasa a un
único script con checksum compartido por los tres workflows.

| Métrica | v1.3.0 | v1.4.0 |
|--------|-------|-------|
| Tests Rust (Firebird real) | 435 | 448 |
| Tests frontend | 180 | 222 |
| E2E Playwright | 41 | 58 |

### Added

- **Copias de seguridad reales y verificadas**: el botón de Ajustes ya no
  exporta un JSON de configuración con extensión `.zip`. Crea un `.fbk` con
  `gbak` y, en el mismo gesto, lo restaura en un archivo temporal y comprueba
  esquema y conteos; una copia que no restaura se reporta como error con su
  ruta. `gbak.exe` se empaqueta junto a `fbclient.dll`, el runner otorga
  `USE_GBAK_UTILITY` al usuario de la aplicación (Firebird 5 lo exige) y el
  estado del último backup se escribe en `OPS` (antes solo se leía).
- **Aviso de copia vencida en el panel**: el panel de control muestra la
  última copia verificada registrada en `OPS` y avisa cuando tiene más de dos
  días o no hay ninguna. El botón «Copiar ahora» crea el `.fbk` sin pedir
  carpeta (va a `<app_data>/backups`, junto a las automáticas) y lo verifica
  por restauración igual que la copia de Ajustes.
- **Copia automática diaria en modo remoto**: al arrancar, un hilo propio
  comprueba si la última copia verificada del servidor (automática o hecha a
  mano desde Ajustes) tiene más de 24 h; si toca, crea un `.fbk` en
  `<app_data>/backups`, lo restaura para comprobarlo, lo registra en `OPS` y
  retira las copias automáticas sobrantes (se conservan las 14 últimas). La
  copia corre fuera del hilo de la UI, y un fallo queda solo en el log: nunca
  impide abrir la aplicación.
- **Copia previa obligatoria antes de migrar**: `isalab-migrate` crea y
  verifica un `.fbk` antes de aplicar migraciones sobre una base existente. Si
  `gbak` no está disponible o la copia no restaura, se detiene sin tocar el
  esquema. `--backup-dir` cambia la carpeta (por defecto `./isalab-backups`) y
  `--skip-backup` es la salida explícita para quien ya tenga una copia
  verificada.

### Fixed

- **Una copia fallida ya no cuenta como reciente**: tanto la copia de «Copiar
  ahora» como la automática escriben primero un `.fbk.part` y solo lo publican
  como `.fbk` cuando la restauración de prueba pasa. Antes, un `gbak` que
  terminaba pero no restauraba dejaba un `.fbk` con nombre válido que no se
  registraba en `OPS` y retrasaba la copia automática hasta 24 h; ahora queda
  como `.part` (para poder analizarlo), no lo ven la retención ni el aviso de
  caducidad, el siguiente arranque retira los `isalab-*.fbk.part` que dejó una
  copia interrumpida y la automática se reintenta en ese mismo arranque.
- **La tarjeta del panel no confunde «sin datos» con «sin copia»**: si la
  consulta del estado falla (servidor caído), muestra «Sin comprobar» con el
  aviso de que no se pudo comprobar la última copia y no da la copia por
  vencida ni por inexistente.
- **Un saldo de un céntimo que no contaba como cobrado**: `invoice_balance`
  comparaba `total - pagado <= 0.01` con `f64` y la resta binaria da
  `0.0100000000002` cuando quedan justo 0,01 (124.161 de los 399.901 importes
  posibles entre 1,00 y 4.000,00), así que una factura guardada como `PAGADA`
  se devolvía como `ABONADA`. Esa frontera hacía fallar ~1 de cada 100
  corridas del proptest `los_saldos_de_factura_y_caja_cuadran_con_sus_movimientos`
  (48 casos). El estado, el saldo derivado y las consultas SQL de listado,
  conteo por estado, cartera y reporte usan ahora la misma comparación en
  céntimos enteros, y un test determinista cubre el residuo exacto de 0,01.
- **Fin de cita pasado el último día del mes**: `ends_at` sumaba los días sin
  mirar el mes, así que una cita de las 23:59 del 30 de noviembre terminaba en
  `"2026-11-31 00:29:00"` y Firebird rechazaba el INSERT con `conversion error
  from string`. Ahora rueda mes y año (con febrero bisiesto) y el test de la
  ventana usa justo las 23:59.
- **Contraste del texto secundario**: `--muted-foreground` pasa a
  `oklch(0.47 0.04 260)` en el tema claro. Con 0.52 el login daba 4.17:1 sobre
  la tarjeta y 3.88:1 sobre el fondo (el umbral es 4.5:1), y
  `e2e/a11y.spec.ts` tumbaba el job E2E; a veces solo fallaba una de las dos
  pasadas, rozando 4.48:1 mientras corría el fundido de entrada.
- Los tests de Rust ya no dejan bases temporales en `%TEMP%`: la conexión de
  cada prueba se cierra antes de borrar el `.fdb`. En Windows el archivo está
  bloqueado mientras el motor lo tiene abierto, así que el borrado fallaba en
  silencio y cada pasada dejaba ~436 ficheros. Además, la conexión de los
  tests usa un plazo propio de 20 s con reintentos acotados ante errores
  inmediatos: el timeout de 5 s de la app se agotaba bajo la carga de la
  suite y hacía fallar uno o dos tests al azar.

### Security

- **La contraseña de Firebird ya no viaja en la línea de comandos de `gbak`**:
  se pasa al proceso hijo con `ISC_USER`/`ISC_PASSWORD`, que `gbak` respeta
  (comprobado contra Firebird 5 remoto y embedded, con clave correcta e
  incorrecta). Antes `-password` quedaba visible en el administrador de tareas.
  Crear y verificar copias corren además en un hilo bloqueante: la ventana
  sigue respondiendo mientras `gbak` trabaja.
- **Dependencias Rust**: `url` 2.5.9 (`RUSTSEC-2026-0592`, desbordamiento de
  pila en `Url::origin()`) y `cookie` 0.18.3 (`RUSTSEC-2026-0594`, nonces
  repetidos al bifurcar el proceso). `curve25519-dalek` 4.1.3 queda como
  excepción documentada (`--ignore RUSTSEC-2026-0620`): llega por
  `pdf_signer -> ed25519-dalek 2.x`, que exige la serie 4 y no admite el fix
  (5.1.0); `pdf_signer` 0.3.3 es la última publicada y aún declara
  `ed25519-dalek ^2`.

- **La cadena criptográfica migrada a las APIs actuales**: `argon2` 0.6
  ya no recibe el RNG por parámetro —`hash_password` genera el salt de 16
  bytes con el CSPRNG del sistema— y `PasswordHash` se importa de
  `argon2::password_hash::phc`, porque el alias de la raíz está deprecado y
  con `-D warnings` rompe clippy. En el mismo movimiento suben `rand` 0.10
  (`rand::rng()`), `chacha20poly1305` 0.11, `pbkdf2` 0.13, `sha2` 0.11 y
  `p12-keystore` 0.4.1 (validación de certificados), y el árbol deja de tener
  dos `rand_core` enfrentados entre `rand` y `argon2`.
- **`webpki-root-certs` se queda en 1.0.12** (`RUSTSEC-2026-0383`): la
  versión superior entra por `tauri-plugin-updater` y vuelve a dejar el árbol
  con un aviso que no tiene fix compatible. `cargo audit` corre limpio con las
  excepciones documentadas.
- **Los plugins de Tauri suben a la vez en npm y en Cargo**: `tauri` 2.13.0,
  `tauri-build` 2.8.0, `plugin-dialog` 2.9.0, `plugin-opener` 2.7.3,
  `plugin-process` 2.4.0 y `@tauri-apps/api` 2.13.0, con rangos `~` en el
  frontend. El CLI aborta con «Found version mismatched Tauri packages» si
  las dos mitades no coinciden en major/minor, así que una actualización
  parcial rompe el build del instalador.

### Changed

- Los tests de Rust ya no crean y migran una base de datos en cada prueba: un
  molde migrado y limpio se construye una vez por proceso y cada test trabaja
  sobre su propia copia. La suite completa pasa de ~11 min a ~1,6 min sin
  perder aislamiento entre pruebas.
- Los perfiles `dev`/`test` de Rust usan `debug = 1` en lugar de la
  información de depuración completa: la compilación limpia baja de 948 s a
  721 s (−24 %) y de 9,7 GB a 4,5 GB de artefactos. Los backtraces conservan
  nombres y líneas; solo se pierden los locales por variable.

### Internal

- **Vigilancia del runner del smoke**: `runner-watchdog.yml` corre a diario en
  un runner hospedado y abre o cierra una incidencia según el historial de
  `smoke-real.yml` (fallo, job encolado más de 2 h o más de 8 días sin un
  smoke correcto). Un runner apagado deja de pasar desapercibido, y el smoke
  ya no se pisa consigo mismo si alguien lo lanza a mano.
- **Dependabot cubre los crates de Rust**: nuevo ecosistema `cargo` en
  `src-tauri` con menores y parches agrupados, y mensajes `chore(deps)` en
  los tres ecosistemas. Las majors de Tauri quedan fuera porque van acopladas
  a los paquetes del frontend.
- **Firebird se descarga con un solo script y se verifica por SHA256**: los
  jobs `backend` y `tauri-build` comparten `scripts/fetch-firebird.ps1` en vez
  de dos copias del mismo bloque de PowerShell; la URL se deriva de
  `FIREBIRD_VERSION` y el ZIP se contrasta contra `FIREBIRD_ZIP_SHA256` antes
  de expandirse. `release.yml` (job Windows y fallback Linux, este último con
  `scripts/fetch-firebird.sh` y `sha256sum`) y `smoke-real.yml` usan la misma
  pareja versión/checksum del env del workflow, así que la URL ya no está
  escrita literalmente en cuatro sitios. Los árboles `firebird5*` del
  espacio de trabajo quedan en `.gitignore`, los dos scripts vacían el
  destino salvo `README.md` y `firebird.conf.example` (que son del repo, así
  que subir la versión no deja piezas viejas del motor en una máquina
  local), y el paso de PATH deja de duplicar `FIREBIRD_DIR` en `GITHUB_ENV`
  y de imprimir si existe el `fbclient.dll` sin podar.

- **Dependabot no puede desalinear Tauri**: los crates `tauri`,
  `tauri-build` y `tauri-plugin-*` quedan ignorados en `cargo`, igual que
  los `@tauri-apps/*` en npm, porque la actualización va acoplada a las dos
  mitades. Los grupos `vitest` (npm) y `crypto` (cargo) incluyen `major` y
  se declaran antes que los genéricos, para que una cadena que comparte salto
  de versión no llegue partida en varios PRs.
- **El fallback del release instala el target MSVC en el toolchain fijado**:
  `rust-toolchain.toml` fija 1.100.0, así que instalar «stable» con el target
  dejaba la compilación cruzada sin él («Target x86_64-pc-windows-msvc is not
  installed»); el canal se lee del propio archivo y se verifica antes de
  compilar. La caché de Firebird se comprueba antes de podarla, y el bump de
  versión del proceso de release usa `npm version` en vez de `sed` sobre el
  lock.

## [1.3.0] - 2026-11-21

### 🎯 Release Summary

La 1.3 no añade pantallas: cierra los huecos del arnés de pruebas para que las
siguientes fases de dinero y seguridad no lleguen a la clínica sin red. La
migración de una base con datos se prueba de verdad (v35 → actual), los PDFs
legales se verifican por su contenido y no por su nombre, la suite comprueba
también accesibilidad, datos a escala y el binario empaquetado con Firebird
embedded. La cobertura pasa a tener umbral por módulo en dinero, sesión y las
pantallas que ya tienen tests.

| Métrica | v1.2.0 | v1.3.0 |
|--------|-------|-------|
| Tests Vitest | 153 | 180 |
| E2E Playwright | 32 | 41 |
| Tests Rust (Firebird real) | 431 | 435 |

### Added

- **Migración con datos sembrados** (`db/migrations.rs`): un test reproduce una
  base en el esquema anterior (v35) con facturas en los tres estados, la migra
  a head y verifica conteos, sumas, estados y tablas nuevas vacías; repetir el
  runner no duplica ni mueve la versión.
- **PDFs verificados por contenido** (`pdf_templates/financial_content_tests.rs`):
  el recibo y el cierre de caja se generan con printpdf y se leen con `lopdf`;
  el test exige número de factura, titular, importes formateados y la
  diferencia de arqueo con su signo. Cubre nombres largos e importes de siete
  cifras.
- **Accesibilidad** (`e2e/a11y.spec.ts`): `@axe-core/playwright` sobre login,
  panel, recepción, facturación, caja y el modal de factura, con allowlist
  documentada; además comprueba foco atrapado, Escape y recorrido con teclado
  del formulario de apertura de caja.
- **Datos a escala** (`e2e/scale.spec.ts`): Facturación con 2.000 facturas
  dentro de un presupuesto de pintado y con un tope de comandos IPC, para
  detectar un N+1 antes de que lo sufra el mostrador.
- **Smoke del binario real** (`src/bin/isalab-smoke.rs` y
  `.github/workflows/smoke-real.yml`): crea una base, migra a head, verifica
  catálogo, usuario ADMIN y una escritura real; el workflow instala el NSIS en
  silencio y comprueba que la app sigue viva tras 15 s. Manual o semanal en el
  runner self-hosted.
- **Tests de componente de Facturación, Caja y Login**: totales que excluyen
  anuladas, apertura/cierre de caja, historial con faltante, validación del
  login y envío del usuario sin espacios.

### Changed

- **Gate de cobertura por módulo** (`vitest.config.ts`): `money.ts` y los
  helpers de `src/lib` mantienen 95/85/95/70; las tres pantallas nuevas entran
  con el suelo medido hoy (75/75/60/60 en Caja, 65/65/45/65 en Facturación y
  80/80/60/55 en Login). Bajar un umbral exige un cambio explícito.

### Security

- **Dependencias Rust al día con RustSec**: se cierran los 19 advisories que
  tenían parche disponible. `lettre` 0.11.24 (6 avisos de SMTP),
  `zip` 9.8.1 (6 de extracción de archivos), `rustls` 0.23.46,
  `rustls-webpki` 0.103.17, `webpki-root-certs` 1.0.12 y `pdf_signer` 0.3.3.
  Unificar `zip` en 9 obliga a `tauri-plugin-updater` 2.14.1, que a su vez
  sube el stack de Tauri (`wry` 0.57, `webview2-com` 0.39).
  `crypto-bigint` 0.5.5 queda como única excepción documentada
  (`--ignore RUSTSEC-2026-0387`): llega por `pdf_signer → elliptic-curve`
  0.13, que exige la serie 0.5 y no admite el fix (0.7.6).

### Fixed

- **Test del panel dependiente de la hora**: `test_get_stats_clinic_metrics`
  anclaba la visita en atención a `CURRENT_TIMESTAMP - 30 MINUTE`; si el suite
  llegaba a ese test en los primeros 30 minutos del día (el runner corre en
  UTC) la visita caía en la fecha anterior y `visits_today` bajaba a 1,
  tumbando el job `Backend (Rust)`. Ahora usa horas fijas del día actual
  (08:00 → 08:30) y el resultado ya no depende de la hora de ejecución.

## [1.2.0] - 2026-11-20

### 🎯 Release Summary

La 1.2 cierra la clínica completa dentro de ISALAB: agenda, recepción con cola
de espera, historia clínica, peluquería, estancias, inventario con lotes y
vencimientos, catálogo de servicios y cobro con caja —abonos, pagos mixtos,
cierre con arqueo y anulación con reverso auditado—. La base puede vivir en un
servidor Firebird 5 además de embebida, los adjuntos viajan dentro de la base y
la app ya puede diagnosticarse sola: log rotativo en disco y «Exportar
diagnóstico» en ZIP con versión, esquema y estado de Firebird para soporte.

| Métrica | v1.1.0 | v1.2.0 |
|--------|-------|-------|
| Tests Rust (Firebird real) | 304 | 431 |
| Tests frontend | 125 | 153 |
| E2E Playwright | 17 | 32 |

### Added

- **`npm run verify-updater`**: verificación de extremo a extremo del
  auto-updater contra el feed publicado (`scripts/verify-updater.mjs`).
  Replica lo que hace el plugin en una instalación real: fetch del endpoint
  de `tauri.conf.json`, comparación semver contra la versión del repo,
  texto del popup que vería el usuario, descarga del instalador y
  verificación minisign con la pubkey embebida (algoritmo exacto de
  `minisign-verify`: Ed25519 sobre blake2b-512 del instalador + firma
  global sobre la firma del archivo y el trusted comment). Pensado para
  correrlo justo después de publicar el draft (ver docs/release-process.md).
- **`docs/release-process.md`**: checklist completo del proceso de release:
  bump en los 6 sitios, CHANGELOG y popup, tag, draft y auditoría del feed,
  publicación y verificación en caliente con `verify-updater`.
- **Clínica integral**: agenda generalizada (profesional, duración de la cita
  y control de solapamientos), recepción con cola de espera priorizada,
  detalle de visita y cobro en el mismo flujo, peluquería con tablero diario,
  estancias hospitalarias, catálogo de servicios con facturación derivada y
  capacidades por rol aplicadas en la UI y en el backend.
- **Cobros y caja**: abonos y pagos mixtos repartidos entre varias facturas,
  caja con apertura, cierre y arqueo por denominaciones, gastos, retiros y
  ajustes, anulación de pagos con devolución del efectivo y auditoría, y
  reporte de facturación que separa lo emitido de lo cobrado.
- **Inventario de productos**: lotes, fechas de vencimiento y trazabilidad
  del consumo en vacunas y tratamientos.
- **Marca de la clínica**: frase configurable en el login, la barra lateral y
  «Acerca de».
- **Firebird 5 en servidor**: conexión TCP con la configuración guardada en el
  equipo (contraseña cifrada con DPAPI), eventos de servidor y migraciones
  ejecutables desde un runner de administración además del arranque normal.
- **Adjuntos como BLOB** dentro de la base, en lugar de archivos sueltos que se
  perdían al mover el equipo.
- **Diagnóstico**: log rotativo en `<app_data>/logs` (2 MB × 5 copias) escrito
  por el backend y alimentado también por la UI (`onerror`,
  `unhandledrejection` y errores de `QueryCache`/`MutationCache`), y
  «Exportar diagnóstico» en Acerca de, que genera un ZIP con `diagnostico.txt`
  (versión, esquema actual y esperado, estado real de Firebird y conexión) y
  los logs, listo para adjuntar a soporte.

### Changed

- Las fechas y los códigos consecutivos se derivan del día local del equipo,
  no de UTC: la agenda, la cola de recepción y la caducidad de vacunas ya no
  apuntan al día siguiente después de las 19:00.
- Las consultas fallidas muestran un estado de error compartido con motivo y
  botón de reintentar en las doce páginas que antes se quedaban en el
  esqueleto de carga o decían «sin datos».

### Fixed

- Anular un pago de un céntimo en efectivo no registraba la devolución y la
  caja quedaba descuadrada (detectado por los property tests de caja).
- Un fallo al restaurar la sesión, en los eventos Firebird o en una consulta
  ya no se silencia: se muestra el motivo y queda en el log.
- Las ediciones de la configuración se conservan al recargar, y la versión del
  menú coincide con la de «Acerca de».
- El mock de los E2E devolvía campos mal nombrados en cinco comandos; ahora
  cada respuesta se valida contra `bindings.ts` y los tipos de Rust.

### Internal

- Property tests de caja, abonos y anulación con proptest (48 casos por
  corrida) sobre una base Firebird real.
- Inyección de fallos en el mock IPC para probar la UI con la base caída, y
  esquema por comando (mock ↔ `bindings.ts` ↔ Rust) verificado en CI.
- CI fija `TZ=America/Bogota` y lintá los specs E2E junto con su cobertura del
  mock.

## [1.1.0] - 2026-09-10

### 🎯 Release Summary

Primera release post-1.0: el veterinario puede definir rangos de referencia
manuales por resultado (la función más pedida desde el arranque), y la
aplicación queda lista para crecer con los datos: caché de IA acotada,
telemetría con poda, índices en las rutas calientes, consultas por muestra
en lote y refresco de UI dirigido por eventos sin polling redundante.

| Métrica | v1.0.0 | v1.1.0 |
|--------|-------|-------|
| Tests Rust (Firebird real) | 294 | 304 |
| Tests frontend | 120 | 125 |
| E2E Playwright | 14 | 17 |
| Consultas al abrir un panel de 30 analitos | ~61 | 3 |

### Added

- **Rangos de referencia definidos por el veterinario** (migración `0022`):
  en la grilla de resultados, la columna «Rango de Referencia» es editable
  (`min,max`, o solo un límite para rango abierto). Cuando el analito no
  tiene rango en el catálogo —o se quiere otro— el veterinario captura el
  suyo, la validación Normal/Alto/Bajo lo usa con precedencia sobre el
  catálogo y queda persistido en el propio resultado. El informe PDF imprime
  el rango con asterisco y la nota «Rango de referencia definido por el
  veterinario»; el prompt de IA y el CSV exportado también lo respetan.
- **Mantenimiento de la base de datos** (migración `0023` + poda en cada
  arranque): borrado de la telemetría `EVENT_LOG` con más de 30 días (la
  tabla crecía sin límite y eclipsaba los backups locales) e índices para
  las rutas de consulta principales (`LAB_RESULTS.ANALYTE_ID`,
  `LAB_RESULTS.ANALYZED_AT`, `SAMPLES.PATIENT_ID`, `EVENT_LOG.CREATED_AT`).
  La migración `0024` afina lo anterior tras el perfilado con EXPLAIN PLAN
  sobre una base de ~100k resultados: Firebird 5 auto-indexa las FOREIGN
  KEY (a diferencia de FB4), así que `IX_LAB_RESULTS_ANALYTE` e
  `IX_SAMPLES_PATIENT` eran duplicados exactos de índices de sistema que el
  optimizador jamás eligió — se eliminan para no pagar su mantenimiento en
  escritura; se conservan los de fecha (`EVENT_LOG.CREATED_AT`,
  `LAB_RESULTS.ANALYZED_AT`). Con 102k resultados, la ficha de una muestra
  abre en ~10 ms, el delta en lote corre en ~0.2 s y la bandeja de trabajo
  completa en ~0.3 s (medido, no estimado).
- **Cache de IA acotada**: `AiCache` limpia entradas expiradas en cada
  `set()` y expulsa las más antiguas al superar 500 entradas, de modo que la
  memoria queda acotada en sesiones largas (antes el mapa solo crecía).
- **Adjuntos y delta check de una muestra en una sola query**: `list_results`
  cargaba los adjuntos y calculaba la variación contra el resultado previo
  con una consulta por resultado (N+1: ~61 queries en un panel de 30
  analitos). Ahora `list_for_results_of_sample` trae los adjuntos juntos y
  `delta_variations` calcula todos los delta checks con una única query
  `ROW_NUMBER()` (partición por analito, mismo criterio de desempate); la
  ficha de un panel de 30 analitos baja de ~61 a 3 queries, y la historia
  clínica de un paciente con 40 muestras de ~2.400 a ~122. `delta_variation`
  individual queda como envoltorio sobre la versión en lote.
- **Invalidaciones de eventos agrupadas**: los eventos Firebird
  (muestra/resultados) ahora se acumulan 150 ms y se invalidan una vez por
  query y por paciente/muestra. Guardar un panel de 30 analitos refresca la
  UI con un flush en lugar de 30 invalidaciones en ráfaga. El dashboard se
  suma a las queries invalidadas por eventos (cubre la importación por
  carpeta vigilada, que no pasa por mutations del frontend), y su
  `refetchInterval` de 30 s se eliminó. La bandeja de trabajo conserva el
  suyo de 60 s: el tiempo transcurrido desde la recepción avanza con el
  reloj aunque no cambie nada en la base de datos. El modelo completo queda
  documentado en `docs/event-driven-refresh.md`, con la regla de decisión
  de cuándo un `refetchInterval` está justificado.
- **Cobertura E2E y de PDF del rango manual**: nuevo spec Playwright
  (`e2e/custom-reference-ranges.spec.ts`) que recorre el flujo completo con
  un analito sin rango en el catálogo (captura `min,max`, estado en vivo,
  guardado, persistencia tras reabrir, edición del borde y aislamiento de
  los analitos con rango de catálogo) y 3 tests Rust sobre los ops reales
  del PDF que comprueban el rango manual con asterisco, la nota
  «definido por el veterinario» y los rangos abiertos (`>=`/`<=`).

### Fixed

- **Rangos abiertos mal interpretados en la grilla**: al capturar solo el
  límite superior (`,40`) el parser descartaba los segmentos vacíos, de modo
  que `40` se aplicaba como límite *inferior* — el estado en vivo y la
  validación marcaban «Bajo» todo lo que superara 40. El parseo ahora es
  posicional (segmento vacío = límite sin definir) tanto al guardar como en
  la evaluación en vivo.

## [1.0.0] - 2026-09-09

**Primer release estable de producción.** ISALAB cubre el flujo completo del
laboratorio veterinario: recepción de muestras con órdenes de laboratorio,
resultados validados contra el catálogo de valores de referencia (44 analitos
sembrados, con alta de analitos desde la UI), reportes PDF por correo,
historia clínica, RBAC con auditoría y actualizador automático firmado.
Madurez verificada: 294 tests Rust sobre Firebird real, 120 tests frontend,
14 E2E Playwright, CI en 4 jobs y adaptación a portátiles de 14 pulgadas.

### Added

- **Valores de referencia veterinarios desde la guía del laboratorio**: la
  migración `0021` siembra **44 analitos y 124 rangos** del archivo
  `Valores_Referencia_Veterinarios.md` (unidades de laboratorio US) en el
  perfil General, por especie (canino/felino/equino). Al recibir muestras, la
  validación Normal/Alto/Bajo ya tiene datos desde el primer día, sin cargar
  rangos a mano.
- **Alta de analitos desde la UI**: nuevo comando `create_analyte` (RBAC
  `require_admin`) y flujo «Nuevo analito» en Settings → Equipos de
  laboratorio → Nuevo rango: se crea el analito (código, nombre, unidad y
  método) y queda seleccionado en el formulario del rango para guardarlo de
  inmediato. Los analitos que la guía no cubre se ingresan sin tocar la base
  de datos.
- **Test E2E del catálogo de referencia** (`e2e/reference-values.spec.ts`):
  verifica que los rangos sembrados del `.md` son visibles y editables en el
  perfil GENERAL (canino/felino/equino) y que el flujo completo
  crear-analito → seleccionar → guardar-rango funciona desde la UI.

### Fixed

- **El selector de analito se reiniciaba al crear un analito nuevo**: Radix
  Select resetea a `""` un valor fijado por código cuando el listado está
  cerrado (su `<select>` nativo oculto no encuentra la opción y emite
  `onValueChange`). El catálogo ahora se actualiza de forma optimista
  (`setQueryData`) y la selección se confirma abriendo el listado y haciendo
  clic en el ítem recién creado — el mismo camino que la selección manual —,
  de modo que «Crear y seleccionar» funciona de verdad.

## [0.6.0] - 2026-09-08

### Added

- **Persistencia de la geometría de la ventana**: tamaño, posición y estado
  maximizado de la ventana principal se recuerdan entre sesiones
  (`window-state.json` en app_data). Al restaurar se recorta al área de
  trabajo del monitor donde caiga, de modo que es seguro si el usuario cambia
  de monitor o lo desconecta; el maximizado se reaplica cuando la ventana ya
  es visible para no interferir con el splash. En el primer arranque (sin
  estado guardado) se mantiene el recorte al área de trabajo de portátiles
  pequeños.
- **Órdenes de laboratorio**: la UI ya cubre los 8 comandos que el backend
  registraba sin superficie (crear orden con paneles/analitos y prioridad,
  accesionar muestras desde la orden, transiciones de estado, listado con
  contadores y búsqueda, órdenes pendientes del paciente en el historial
  clínico y enlace orden ⇄ muestra).
- **Comprobación manual de actualizaciones** en el diálogo "Acerca de"
  (botón "Buscar actualizaciones"): vuelve a consultar GitHub Releases bajo
  demanda con feedback (hay novedad → diálogo de actualización; al día →
  aviso; error de red → error).
- **Re-chequeo periódico de actualizaciones** mientras la app permanece
  abierta: cada 4 horas se vuelve a consultar silenciosamente el endpoint del
  updater (además del chequeo inicial al arrancar), de modo que una versión
  nueva publicada se detecta sin reiniciar la aplicación.
- **Versión instalada visible** en el diálogo "Acerca de": badge de cabecera
  y pie con `vX.Y.Z` real de la app instalada (antes aparecía un valor fijo
  incorrecto), leída del runtime Tauri con respaldo de `package.json`.

### Changed

- **Adaptación a portátiles pequeños (14")**: la ventana principal se recorta
  al área de trabajo del monitor donde arranca (p. ej. 1366×768 con escalado
  125 % ≈ 1093×576 px lógicos tras la barra de tareas), tamaño y posición, sin
  tocar nada en pantallas grandes. El mínimo configurable baja de
  1024×640 a 560×480 px para que la ventana siempre pueda caber en la
  pantalla (el recorte de arranque respeta un piso de 560×480).
- **Splash instantáneo**: la ventana de splash ya no arranca el bundle de
  React; usa un HTML estático con CSS inline que se pinta en cuanto carga el
  webview, eliminando el rectángulo vacío de ~1 s del arranque.

### Fixed

- **Bindings IPC sincronizados**: `src/bindings.ts` venía desactualizado
  (faltaban `register_lab_results`, `delete_lab_result` y los 8 comandos de
  lab orders); se regeneró y el nuevo paso de CI `check:bindings` falla si
  Rust registra comandos que la copia comprometida no conoce.
- **Paneles Dashboard/QC con valores nulos**: el turnaround por tipo de
  muestra y los z-scores/SD del control de calidad pueden ser `null` en los
  bindings regenerados; las vistas ahora lo manejan en vez de no compilar.

## [0.3.4] - 2026-08-07

### Added

- **Etiquetas de tubos de muestras** (`generate_sample_labels`): hoja Carta
  con grilla 2×4 de etiquetas adhesivas, cada una con el código de
  trazabilidad en grande + código de barras Code 128 (escaneable), datos del
  paciente, tipo de muestra, fecha de recepción y responsable. Botón
  individual en el detalle de muestra y selección múltiple por checkboxes en
  la mesa de trabajo (máx. 100 por hoja). Reutiliza printpdf/barcoders.
- **Exportación CSV de muestras y resultados** (`export_samples_csv`,
  `export_results_csv`): guarda a disco con diálogo nativo, separador `;` y
  BOM UTF-8 para apertura directa en Excel hispano. Filtros de la mesa de
  trabajo (estado/búsqueda) aplican a la exportación.
- **Métricas de laboratorio en el panel de control**: tiempo promedio de
  procesamiento (recepción→finalización en horas), % de muestras finalizadas
  con valores fuera de rango, tendencia de volumen diario de los últimos 7
  días y ranking de los 5 analitos más solicitados.
- **Bandeja de trabajo diaria** (`get_worklist`): vista dedicada que agrupa
  las muestras pendientes (RECIBIDA/EN_PROCESO) por tipo de muestra, con el
  tiempo transcurrido desde la recepción y colores de urgencia (<2 h normal,
  2–6 h aviso, >6 h crítica). Separa las recibidas hoy de las de días
  anteriores (requieren atención) y se auto-refresca cada minuto; clic en una
  muestra abre su ficha completa.
- **Adjuntos por resultado de laboratorio** (`attach_result_file`,
  `delete_result_attachment`): fotos de placas, frotis o electroforesis
  asociadas a cada analito. El archivo se copia a `app_data/attachments` con
  nombre único (uuid), miniaturas en la tabla de resultados, vista previa en
  pantalla completa, apertura del original y eliminación con confirmación
  (auditada). Se incluye la migración 0009 (`RESULT_ATTACHMENTS`).
- **Búsqueda global (paleta Ctrl+K)** (`global_search`): salta a un
  paciente, muestra, factura o cirugía por código (PAC-, M-, FAC-) o nombre.
  Búsqueda con debounce, navegación por teclado (↑↓/↵/Esc), apertura de la
  ficha de muestra/factura y resaltado de la cirugía en la agenda. Botón
  "Buscar… Ctrl K" en la barra superior.

## [0.3.3] - 2026-08-06

### Changed

- **Migración a Zod 4** (`zod 3→4.4` + `@hookform/resolvers 5.0→5.7`):
  los schemas con `z.coerce` exigen el patrón de tres genéricos en
  `useForm<z.input, unknown, z.output>`, se renombró
  `invalid_type_error → error` y `z.string().email() → z.email()`. Incluido
  en el PR #1 de Dependabot junto con `lucide-react 0.525→1.28`.
- **Toolchain de build modernizada**: `vite 7→8` (minifier Oxc en lugar de
  esbuild), `vitest 3→4`, `@vitejs/plugin-react 4→6`, `jsdom 26→30`,
  `@types/node 22→26`, `@vitest/coverage-v8 3→4` y
  `@testing-library/jest-dom 6→7`. TypeScript se mantiene en 5.8 a
  propósito: `typescript-eslint` aún no soporta TS 7 (rewrite en Go);
  llegará en su propio PR individual.
- **Dependabot**: los grupos ahora agrupan solo `minor`/`patch`; los majors
  llegan en PRs individuales para no bloquear las actualizaciones seguras.

### Added

- **Escáner de paciente por código** (`PatientScanner.tsx`): input con
  autofocus en Pacientes que resuelve el código PAC-… al pulsar Enter
  (envío del escáner) mediante el nuevo hook `usePatientByCode` y el comando
  `get_patient_by_code` expuesto en `api.ts`. Si el paciente existe abre su
  ficha (Historial Clínico); si no, muestra «no encontrado» con el código
  consultado. Incluye tests de `renderHook` (`usePatientByCode.test.tsx`:
  trim, query deshabilitada con código vacío y datos del paciente).
- **Smoke test E2E con Playwright** (`e2e/` + `playwright.config.ts`):
  `npm run test:e2e` valida login → dashboard → flujo completo de una
  muestra (RECIBIDA → EN PROCESO → resultado → FINALIZADA) contra la UI
  real en el dev server de Vite con el IPC de Tauri mockeado
  (`e2e/ipc-mock.script.js`). Nuevo job `e2e` en `ci.yml` con
  `playwright install --with-deps chromium`; el backend real sigue cubierto
  por `cargo test`.
- **Código de barras Code 128 en el carnet de vacunación** (`vaccines.rs` +
  `layout.rs`): el código del paciente (PAC-…) se imprime como barras
  vectoriales (crate `barcoders` 2.0.0, sin incrustar fuentes) y es
  escaneable desde el escáner de Pacientes para abrir la ficha al instante.
- **Firmado Authenticode con SignPath Foundation en el pipeline de release**
  (`release.yml`): elimina el aviso SmartScreen del instalador NSIS. Los
  pasos de firmado son condicionales a los secretos `SIGNPATH_*` (si no
  están configurados, el release sale sin firmar como hasta ahora). Tras
  recibir el instalador firmado se vuelve a firmar con minisign
  (`tauri signer sign`) y se regenera `latest.json`, porque la firma
  Authenticode modifica el `.exe` e invalidaría la firma del auto-updater.

## [0.3.2] - 2026-08-05

### Added

- **Auto-actualización (plugin oficial de Tauri Updater)**: al iniciar la app
  (solo builds de producción) se comprueba si hay una versión nueva en GitHub
  Releases; si existe, un diálogo permite descargarla, instalarla y reiniciar
  (`use-app-updater.ts` + `UpdateDialog.tsx` con barra de progreso).
  - `createUpdaterArtifacts: true` → `tauri build` genera el instalador, su
    firma `.sig` y el manifiesto `latest.json` (endpoint
    `…/releases/latest/download/latest.json`).
  - Instalación silenciosa: NSIS `currentUser` + updater `passive`.
  - Clave de firma minisign (`isalab.key`) guardada como secreto
    `TAURI_SIGNING_PRIVATE_KEY` en GitHub; la clave pública va embebida en
    `tauri.conf.json` y el cliente verifica cada actualización.
  - `release.yml` ahora adjunta `bundle/**/*` (incluye `.sig` y
    `latest.json`); `ci.yml` inyecta la clave de firma en el job `tauri-build`.

### Security

- **Auditoría de dependencias Rust** (`cargo audit` 0.22.2): 0 vulnerabilidades
  explotables. `lopdf` 0.36 (alto 7.5, vía `pdf_signer` para firmas PKCS#12)
  y `rsa` 0.9.10 (medio, Marvin Attack) no tienen fix disponible; el riesgo
  real es bajo: la app solo firma PDFs generados por ella misma y nunca
  parsea PDFs de terceros. `pdf_signer` (GPL-3.0) es compatible con la
  licencia AGPL-3.0 del proyecto (sección 13).
- **`cargo audit` en CI**: el job `backend` de `ci.yml` ejecuta la auditoría
  de dependencias en cada push/PR. Los dos advisories conocidos sin fix
  (`RUSTSEC-2026-0187` lopdf y `RUSTSEC-2023-0071` rsa) se ignoran de forma
  explícita y documentada, de modo que el pipeline falla solo si aparece una
  vulnerabilidad nueva en el árbol de dependencias.

## [0.3.1] - 2026-08-05

### Security & Hardening

- **Secretos cifrados en la BD local (DPAPI de Windows)**: la clave de IA
  (Groq) ya no se almacena en texto plano. Nuevo módulo `crypto.rs` la cifra
  con `CryptProtectData` (ámbito del usuario de Windows) y la persiste como
  `enc:v1:<base64>` en `CLINIC_SETTINGS`. Los valores legacy en texto plano se
  re-cifran automáticamente en el primer acceso; si la BD se mueve a otro
  usuario o máquina, la clave no se expone (se pide de nuevo en Ajustes). En
  builds de desarrollo no-Windows el módulo es un passthrough documentado (el
  producto de producción es Windows).

### Added

- Tests de cifrado en `crypto.rs` (roundtrip, legacy, corrupto) y de
  repositorio (`test_groq_api_key_is_encrypted_at_rest`,
  `test_legacy_plaintext_key_is_migrated_on_read`). Total de tests Rust:
  202 → **208**.

### Build & CI

- **Instalador más pequeño**: nuevo `scripts/prune-firebird.mjs` reduce el
  motor Firebird al subconjunto embedded (fbclient + ICU + plugins + intl +
  tzdata + SECURITY5.FDB), eliminando las herramientas de servidor
  (firebird.exe, gbak, gfix…), docs y el instalador de runtime (~68 MB →
  ~49 MB). Se ejecuta en el pipeline de CI (release + tauri-build) y en
  `npm run tauri:build`; el instalador NSIS baja de ~20 MB a ~16 MB.
- **Actions de GitHub a Node 24**: checkout v7, setup-node v7, cache v6,
  upload-artifact v7 y action-gh-release v3 (runtime `node24`, sin aviso de
  deprecación) y `node-version: 24` en todos los jobs.

## [0.3.0] - 2026-08-05

### 🎯 Release Summary

Production-hardening release: full RBAC enforcement across every command,
login rate limiting, an expanded audit trail with an admin UI, secondary
clinic logos for PDF reports, a shared PDF layout module, and a CI pipeline
that produces installers with the Firebird embedded engine bundled.

| Metric | Before | After | Change |
|--------|--------|-------|--------|
| Rust tests | 30 | 202 | **+573%** |
| TypeScript tests | 102 | 102 | - |
| Clippy warnings | 28 | 0 | **-100%** |
| Repositories tested | 2 | 11 | **+450%** |
| AI features | Basic | Enhanced + Cached | ✅ |
| Commands with RBAC | — | 35/35 | ✅ |

### Security & Hardening

- **RBAC completo**: `require_session()` aplicado a los 35 comandos Tauri; `require_admin()` para acciones sensibles (usuarios, configuración, auditoría, logos, certificado PKCS#12, copias de seguridad)
- **Guard consolidado**: se eliminó el `current_user()` duplicado; todo pasa por `auth::require_session()`
- **Rate limiting de login**: 5 intentos fallidos → bloqueo de 5 minutos por usuario (`LoginAttempts` en `AppState`)

### Audit Log

- Nuevo modelo `AuditLogEntry` y repositorio con paginación `FIRST ? SKIP ?`
- Comando `list_audit_log` protegido con `require_admin()`
- UI **AuditLogPage**: tabla paginada (50/página), badges semánticos por acción y vista exclusiva de administradores
- Eventos registrados: `LOGIN`, `LOGIN_FAILED` (usuario inexistente, inactivo o contraseña incorrecta), `USER_CREATED`, `PASSWORD_CHANGED`, `SETTINGS_CHANGED`, `LOGO_IMPORTED`, `SECONDARY_LOGO_*`, `CERTIFICATE_IMPORTED`, `SAMPLE_STATUS_CHANGE`, `INVOICE_STATUS_CHANGE`, `CONSULTATION_STATUS_CHANGE`, `SURGERY_STATUS_CHANGE`

### Features

- **Logos secundarios** (migraciones `0007_secondary_logos` + `0008_patient_preferred_logo`): importación, listado y borrado de logos adicionales para los reportes PDF; **logo preferido por paciente**; selector de logo en el diálogo de generación de reportes con opción de guardar la preferencia

### PDF Refactor

- Nuevo `pdf_templates/layout.rs` con helpers compartidos: `section_title`, `draw_grid`, `draw_patient_block`, `draw_results`, `draw_signature`, `draw_lab_note`, `draw_footer` y `ReportSignature`
- Plantillas `clinical`, `surgical`, `financial` y `vaccines` reescritas sobre `layout.rs` (menos duplicación, firma consistente)

### Production Build & CI

- **Instalador con Firebird embebido**: los jobs `release` y `tauri-build` de GitHub Actions ahora descargan el runtime Firebird 5 y lo colocan en `src-tauri/binaries/firebird/` para que el glob de recursos lo empaquete (el motor está gitignored, así que sin este paso el instalador salía sin base de datos)
- **Code-splitting del frontend**: bundle principal de 1266 kB → 207 kB en chunks cacheables (react, charts, markdown, icons, vendor); resuelto el ciclo `vendor ↔ react-vendor` causado por `@floating-ui/react`
- **Lint y clippy limpios**: eliminados los últimos `any` del diálogo de reportes (tipado estricto), `ptr_arg` y `unnecessary_cast`; build release sin warnings (import de `specta` gated por `debug_assertions`)

### Fixed

- **Rust clippy warnings (28 errors → 0)**: Resolved all `cargo clippy -- -D warnings` errors across the backend
  - `clippy::type-complexity` (21): Added type aliases for complex tuple types in repositories (`PatientRow`, `SampleRow`, `LabResultRow`, `SurgeryRow`, `VaccineRow`, `InvoiceRow`, `InvoiceListItemRow`, `SampleListItemRow`, `VaccineListItemRow`, `ConsultationRow`, `ConsultationListItemRow`, `UserRow`, `AuditLogRow`, `OwnerRow`, `TrendPointRow`, `SpeciesRow`, `BreedRow`, `AnalyteRow`)
  - `clippy::needless-borrow` (3): Removed unnecessary `&` references in `clinical_history.rs`, `invoices.rs`, `vaccines.rs`
  - `clippy::useless-format` (1): Replaced `format!()` with string literal in `samples.rs`
  - `clippy::useless-vec` (2): Replaced `vec![]` with array literals in `layout.rs`
  - `clippy::new-without-default` (1): Added `impl Default for PdfBuilder` in `builder.rs`

- **Unsafe `unwrap()` in production code**: Replaced `unwrap()` with proper error handling in `commands/db.rs` (`create_local_backup`)

- **Settings repository bug fix**: Fixed `get()` function to return `None` for empty optional fields instead of `Some("")`. Previously, fields like `address`, `phone`, `city`, `logo_path`, `vet_license`, and `groq_api_key` would return `Some("")` when not set, causing incorrect behavior in the frontend.

### Added

#### Integration Tests (89 new tests)

| Repository | Tests | Coverage |
|------------|-------|----------|
| `patient.rs` | 7 | CRUD, search, owner relations |
| `samples.rs` | 5 | Status transitions, filters |
| `vaccines.rs` | 3 | Create, by_patient, list |
| `surgeries.rs` | 5 | Status transitions, filters |
| `invoices.rs` | 5 | Items, tax calculation, status |
| `clinical_history.rs` | 12 | Consultations, agenda, lab results |
| `settings.rs` | 6 | Get/save, null handling |
| `users.rs` | 15 | CRUD, password changes, validation |
| `dashboard.rs` | 11 | Stats, upcoming lists |
| `auth.rs` | 10 | Find user, audit log |
| `catalog.rs` | 10 | Species, breeds, analytes |
| **Total** | **89** | |

- **`test_helpers.rs`**: New module with temp database setup, migration runner, demo data cleanup, and fixture helpers (`insert_test_patient`, `insert_test_sample_type`, `insert_test_analyte`, `insert_test_reference_range`)

#### AI Improvements

- **AI interpretation cache** (`ai_cache.rs`):
  - In-memory cache with 24-hour TTL
  - Cache key: `sample_id` + hash of lab results
  - Auto-invalidation when results are updated
  - 8 unit tests for cache operations

- **Enhanced AI prompt** with clinical context:
  - Patient details (neutered, color, notes)
  - Recent consultation history (last 3)
  - Vaccination status (last 5)
  - Previous lab results for trend comparison (last 20)
  - Structured table format with emoji indicators
  - System message for expert veterinary context

- **TypeScript bindings**: Added `interpretLabResults` to `bindings.ts`

#### Unit Tests (133 new tests)

- **Repository mapping tests** (21): Patient, sample, lab result, surgery, vaccine, invoice mappers
- **AI command tests** (13): Prompt construction, response parsing
- **AI cache tests** (8): Set/get, TTL expiration, invalidation, hash functions
- **Auth tests** (2): Password hashing, role logic
- **PDF builder tests** (28): Layout, formatting, calculations
- **Error tests** (3): Display, serialization, conversions

#### Frontend Improvements

- **Zod validation schemas** for 3 forms:
  - `LoginPage.tsx`: Username/password validation
  - `NewInvoiceDialog.tsx`: Dynamic items with `useFieldArray`
  - `SampleDetailDialog.tsx`: Lab result validation

### Changed

- **CI pipeline now passes**: `cargo clippy -- -D warnings` succeeds
- **Test coverage**: Rust backend tests increased from 30 to 202 (+573%), TypeScript tests at 102
- **Version**: Updated to 0.3.0 in `package.json`, `Cargo.toml`, `tauri.conf.json`

### Test Infrastructure

- **Firebird Embedded**: Integration tests use temporary databases with unique names
- **Auto-cleanup**: Test databases are deleted after each test
- **Fixture helpers**: Reusable functions for test data setup
- **Generator management**: Properly reset Firebird generators between tests

## [0.1.0] - Previous releases

See [README.md](README.md) for information about prior milestones (Hito 1-4).
