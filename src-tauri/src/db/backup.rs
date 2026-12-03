//! Copias de seguridad **reales** de la base Firebird y ensayo de restauración.
//!
//! Hasta ahora el botón «Copia de seguridad» de Ajustes exportaba solo un JSON
//! de configuración con extensión `.zip`, y el estado de backup leía claves de
//! `OPS` que nadie escribía. Este módulo usa `gbak` (la herramienta oficial de
//! Firebird) para producir un `.fbk` restaurable y, en el mismo gesto, prueba
//! que la copia **restaura**: la lleva a un archivo temporal, abre ese archivo
//! y comprueba el esquema y los conteos. Una copia que no restaura no es una
//! copia.
//!
//! `gbak` se busca en este orden: `ISALAB_GBAK`, `FIREBIRD_DIR`, junto a
//! `fbclient.dll` (el instalador empaqueta `gbak.exe` en esa carpeta), junto
//! al ejecutable y, por último, el `PATH`.
//!
//! En modo **embedded** dos procesos no pueden abrir el mismo `.fdb`, así que
//! la app rechaza crear la copia mientras tiene la base abierta (la interfaz
//! lo explica); en la clínica la base es remota y el servidor acepta la
//! conexión de `gbak` sin interrumpir a los clientes.

use std::ffi::OsString;
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use rsfbclient::prelude::*;
use rsfbclient::SimpleConnection;

use super::config::{DbConfig, DbMode};
use crate::error::AppError;
use crate::logging;

/// Variable de entorno para indicar un `gbak` concreto.
const GBAK_ENV: &str = "ISALAB_GBAK";

/// Copia creada en disco.
#[derive(Debug, Clone)]
pub struct BackupArtifact {
    pub path: PathBuf,
    pub size_bytes: u64,
}

/// Resultado del ensayo de restauración de una copia.
#[derive(Debug, Clone)]
pub struct RestoreReport {
    pub backup_file: PathBuf,
    pub schema_version: i32,
    pub patients: i64,
    pub invoices: i64,
    pub payments: i64,
    pub users: i64,
}

fn gbak_exe_name() -> &'static str {
    if cfg!(windows) {
        "gbak.exe"
    } else {
        "gbak"
    }
}

/// Comprueba si `dir/gbak.exe` existe y lo devuelve.
fn gbak_in(dir: &Path) -> Option<PathBuf> {
    let candidate = dir.join(gbak_exe_name());
    candidate.is_file().then_some(candidate)
}

/// Directorios donde puede vivir `gbak`, en orden de preferencia.
fn gbak_search_dirs(cfg: &DbConfig) -> Vec<PathBuf> {
    let mut dirs = Vec::new();

    if let Some(explicit) = std::env::var_os(GBAK_ENV) {
        let explicit = PathBuf::from(explicit);
        if explicit.is_dir() {
            dirs.push(explicit);
        }
    }

    if let Some(dir) = std::env::var_os("FIREBIRD_DIR") {
        dirs.push(PathBuf::from(dir));
    }
    if let Some(dir) = cfg.fbclient.parent() {
        dirs.push(dir.to_path_buf());
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            dirs.push(dir.to_path_buf());
            dirs.push(dir.join("firebird"));
        }
    }

    dirs
}

/// Ruta a `gbak` o `None` si no está instalado.
///
/// El `PATH` se consulta al final: en un servidor con Firebird instalado
/// `gbak` suele estar ahí, pero el bundle de la app trae el suyo y debe ganar.
pub fn gbak_path(cfg: &DbConfig) -> Option<PathBuf> {
    // La ruta explícita puede apuntar a un ejecutable con otro nombre: se
    // respeta tal cual. Si apunta a una carpeta, se busca `gbak` dentro.
    if let Some(explicit) = std::env::var_os(GBAK_ENV) {
        let explicit = PathBuf::from(explicit);
        if explicit.is_file() {
            return Some(explicit);
        }
    }

    for dir in gbak_search_dirs(cfg) {
        if let Some(found) = gbak_in(&dir) {
            return Some(found);
        }
    }

    for dir in std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()) {
        if let Some(found) = gbak_in(&dir) {
            return Some(found);
        }
    }

    None
}

/// Mensaje accionable cuando `gbak` no aparece.
fn missing_gbak_message() -> String {
    format!(
        "No se encontró {}. Instale Firebird 5 completo en este equipo, \
         copie {} junto a la aplicación o indique su ruta en la variable ISALAB_GBAK.",
        gbak_exe_name(),
        gbak_exe_name()
    )
}

/// Cadena de conexión que entiende `gbak` (`host/puerto:base` o la ruta local).
fn target(cfg: &DbConfig) -> String {
    match cfg.mode {
        DbMode::Embedded => cfg.embedded_path.to_string_lossy().replace('\\', "/"),
        DbMode::Remote => format!("{}/{}:{}", cfg.host.trim(), cfg.port, cfg.database.trim()),
    }
}

/// Credenciales para `gbak`, por entorno y **nunca** por argumentos.
///
/// `gbak` respeta `ISC_USER`/`ISC_PASSWORD` (comprobado contra Firebird 5
/// remoto y embedded): así la contraseña no aparece en la línea de comandos,
/// que cualquier usuario del equipo puede leer desde el administrador de
/// tareas o un volcado de procesos. En embedded basta identificar a `SYSDBA`
/// sin contraseña.
fn auth_env(cfg: &DbConfig) -> Vec<(&'static str, String)> {
    match cfg.mode {
        DbMode::Embedded => vec![("ISC_USER", "SYSDBA".to_string())],
        DbMode::Remote => {
            let mut env = vec![("ISC_USER", cfg.user.clone())];
            if !cfg.password.is_empty() {
                env.push(("ISC_PASSWORD", cfg.password.clone()));
            }
            env
        }
    }
}

/// Argumentos del backup. No incluyen credenciales a propósito.
///
/// Se usan `OsString` para no corromper rutas de Windows que no sean UTF-8.
fn backup_args(cfg: &DbConfig, dest: &Path) -> Vec<OsString> {
    vec![
        OsString::from("-b"),
        OsString::from("-t"),
        OsString::from(target(cfg)),
        dest.as_os_str().to_os_string(),
    ]
}

/// Ejecuta `gbak` sin abrir una consola y devuelve su salida estándar.
///
/// La entrada estándar se cierra: si `gbak` pidiera credenciales, falla en vez
/// de quedarse esperando en una ventana invisible.
fn run_gbak(cfg: &DbConfig, args: &[OsString]) -> Result<String, AppError> {
    let exe = gbak_path(cfg).ok_or_else(|| AppError::Db(missing_gbak_message()))?;

    let mut cmd = Command::new(&exe);
    cmd.args(args)
        // Sin credenciales en argv: se pasan al hijo por entorno. Se elimina
        // cualquier ISC_PASSWORD heredado para no reutilizar una clave ajena.
        .env_remove("ISC_PASSWORD")
        .envs(auth_env(cfg))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // La app es GUI: sin esto Windows abre una consola negra mientras corre
    // gbak. CREATE_NO_WINDOW evita ese parpadeo.
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000);

    let output = cmd.output().map_err(|e| {
        AppError::Db(format!(
            "No se pudo ejecutar {} ({}): {e}",
            exe.display(),
            gbak_exe_name()
        ))
    })?;

    if !output.status.success() {
        let mut detail = String::from_utf8_lossy(&output.stderr).trim().to_string();
        if detail.is_empty() {
            detail = String::from_utf8_lossy(&output.stdout).trim().to_string();
        }
        if detail.is_empty() {
            detail = format!("código de salida {:?}", output.status.code());
        }
        let last = args.last().map(|a| a.to_string_lossy()).unwrap_or_default();
        return Err(AppError::Db(format!(
            "gbak falló al procesar «{last}»: {detail}"
        )));
    }

    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

/// Crea una copia `.fbk` restaurable en `dest`.
///
/// Si `gbak` falla se borra el archivo parcial: un `.fbk` a medias no debe
/// quedar en disco como si fuera una copia válida.
pub fn create_backup(cfg: &DbConfig, dest: &Path) -> Result<BackupArtifact, AppError> {
    if dest.as_os_str().is_empty() {
        return Err(AppError::Validation(
            "Indique dónde guardar la copia de seguridad".into(),
        ));
    }

    // Sin esta guarda, elegir por error el propio `.fdb` borraría la base viva
    // antes de que gbak pudiera leerla.
    if cfg.mode == DbMode::Embedded && same_path(dest, &cfg.embedded_path) {
        return Err(AppError::Validation(
            "La copia no puede apuntar a la base de datos en uso; elija otro archivo (.fbk)".into(),
        ));
    }

    if let Some(parent) = dest.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| {
                AppError::Internal(format!(
                    "No se pudo crear la carpeta {}: {e}",
                    parent.display()
                ))
            })?;
        }
    }

    // Un archivo previo haría que gbak preguntara o reemplazara sin avisar.
    if dest.exists() {
        std::fs::remove_file(dest).map_err(|e| {
            AppError::Internal(format!(
                "No se pudo reemplazar la copia anterior {}: {e}",
                dest.display()
            ))
        })?;
    }

    let args = backup_args(cfg, dest);

    logging::info(
        "backup",
        &format!(
            "creando copia real en {} (destino {})",
            target(cfg),
            dest.display()
        ),
    );

    if let Err(e) = run_gbak(cfg, &args) {
        let _ = std::fs::remove_file(dest);
        logging::error("backup", &format!("la copia falló: {e}"));
        return Err(e);
    }

    let size_bytes = std::fs::metadata(dest)
        .map_err(|e| {
            AppError::Internal(format!(
                "gbak terminó pero no se pudo leer {}: {e}",
                dest.display()
            ))
        })?
        .len();

    if size_bytes == 0 {
        let _ = std::fs::remove_file(dest);
        return Err(AppError::Db(
            "gbak generó un archivo vacío; la copia no es válida".into(),
        ));
    }

    logging::info(
        "backup",
        &format!("copia creada: {} ({size_bytes} bytes)", dest.display()),
    );

    Ok(BackupArtifact {
        path: dest.to_path_buf(),
        size_bytes,
    })
}

/// Borra el `.fdb` temporal al salir del ámbito, incluso si algo falla.
struct TempDb(PathBuf);

impl Drop for TempDb {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
        let _ = std::fs::remove_file(self.0.with_extension("fdb.lock"));
        let _ = std::fs::remove_file(self.0.with_extension("fdb.tmp"));
    }
}

fn temp_restore_path() -> PathBuf {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    std::env::temp_dir().join(format!(
        "isalab-restore-drill-{}-{stamp}.fdb",
        std::process::id()
    ))
}

/// Restaura `backup` en un archivo temporal y comprueba que la base abre, que
/// el esquema está registrado y que las tablas principales responden.
///
/// Devuelve los conteos leídos **de la copia restaurada**, no de la base viva:
/// es la única forma de demostrar que los datos están dentro del `.fbk`.
pub fn verify_backup(cfg: &DbConfig, backup: &Path) -> Result<RestoreReport, AppError> {
    if !backup.is_file() {
        return Err(AppError::Validation(format!(
            "No existe la copia de seguridad {}",
            backup.display()
        )));
    }

    // El guard existe antes de lanzar gbak: si falla a mitad, el `.fdb`
    // parcial también se borra.
    let temp = TempDb(temp_restore_path());
    let _ = std::fs::remove_file(&temp.0);

    let args = vec![
        OsString::from("-c"),
        backup.as_os_str().to_os_string(),
        temp.0.as_os_str().to_os_string(),
    ];

    logging::info(
        "backup",
        &format!("verificando copia {} por restauración", backup.display()),
    );

    run_gbak(cfg, &args)?;

    // Se abre con el motor embedded del propio equipo (el bundle lo incluye):
    // no depende de que el servidor siga disponible para el ensayo.
    let restore_cfg = DbConfig::embedded(&temp.0, &cfg.fbclient);
    let mut conn = super::connect(&restore_cfg)?;

    let schema_version: i32 = conn
        .query_first(
            "SELECT COALESCE(MAX(VERSION), 0) FROM SCHEMA_MIGRATIONS WHERE STATUS = 'DONE'",
            (),
        )
        .map_err(|e| {
            AppError::Db(format!(
                "La copia se restauró pero no contiene un esquema ISALAB legible: {e}"
            ))
        })?
        .map(|(v,)| v)
        .unwrap_or(0);

    if schema_version == 0 {
        return Err(AppError::Db(
            "La copia se restauró pero no registra ninguna migración aplicada; \
             no parece una base de ISALAB válida."
                .into(),
        ));
    }

    let patients = count(&mut conn, "PATIENTS")?;
    let invoices = count(&mut conn, "INVOICES")?;
    let payments = count(&mut conn, "PAYMENTS")?;
    let users = count(&mut conn, "USERS")?;

    logging::info(
        "backup",
        &format!(
            "restauración verificada: esquema v{schema_version}, {patients} pacientes, \
             {invoices} facturas, {payments} recibos, {users} usuarios"
        ),
    );

    Ok(RestoreReport {
        backup_file: backup.to_path_buf(),
        schema_version,
        patients,
        invoices,
        payments,
        users,
    })
}

/// `true` si ambas rutas designan el mismo archivo.
///
/// Se comparan las rutas canónicas cuando existen; si aún no existen, la
/// comparación textual cubre el caso normal del diálogo de guardar.
fn same_path(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(left), Ok(right)) => left == right,
        _ => a == b,
    }
}

fn count(conn: &mut SimpleConnection, table: &str) -> Result<i64, AppError> {
    let sql = format!("SELECT COUNT(*) FROM {table}");
    let row: Option<(i32,)> = conn
        .query_first(&sql, ())
        .map_err(|e| AppError::Db(format!("La copia restaurada no permite leer {table}: {e}")))?;
    Ok(row.map(|(n,)| i64::from(n)).unwrap_or(0))
}

/// Guarda en `OPS` la ruta y la hora de la última copia verificada.
///
/// Es best-effort desde el punto de vista del llamador: la copia ya está hecha
/// y probada; no poder registrar la fecha no la invalida.
pub fn record_last_backup(conn: &mut SimpleConnection, path: &Path) -> Result<(), AppError> {
    let stamp: Option<(String,)> = conn
        .query_first(
            "SELECT CAST(CURRENT_TIMESTAMP AS VARCHAR(30)) FROM RDB$DATABASE",
            (),
        )
        .map_err(AppError::from)?;
    let stamp = stamp.map(|(s,)| s).unwrap_or_default();
    let file = path.to_string_lossy().to_string();

    conn.execute(
        "UPDATE OR INSERT INTO OPS (KEY_NAME, VALUE_TEXT, UPDATED_AT)
         VALUES ('ops.last_backup_at', ?, CURRENT_TIMESTAMP) MATCHING (KEY_NAME)",
        (stamp.as_str(),),
    )
    .map_err(AppError::from)?;

    conn.execute(
        "UPDATE OR INSERT INTO OPS (KEY_NAME, VALUE_TEXT, UPDATED_AT)
         VALUES ('ops.last_backup_file', ?, CURRENT_TIMESTAMP) MATCHING (KEY_NAME)",
        (file.as_str(),),
    )
    .map_err(AppError::from)?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::config::DbConfig;
    use crate::db::migrations::{run_migrations_with, MigrationContext};
    use crate::test_helpers::{cleanup_test_db, fbclient_path};

    fn remote() -> DbConfig {
        DbConfig {
            mode: DbMode::Remote,
            host: "192.168.1.10".into(),
            port: 3050,
            database: "ISALAB".into(),
            user: "ISALAB_APP".into(),
            password: "secreta".into(),
            connect_timeout: std::time::Duration::from_secs(5),
            fbclient: PathBuf::from("binaries/firebird/fbclient.dll"),
            embedded_path: PathBuf::from("isalab.fdb"),
        }
    }

    #[test]
    fn builds_the_connection_string_gbak_understands() {
        assert_eq!(target(&remote()), "192.168.1.10/3050:ISALAB");

        let embedded = DbConfig::embedded(
            PathBuf::from(r"C:\datos\isalab.fdb"),
            PathBuf::from("fbclient.dll"),
        );
        assert_eq!(target(&embedded), "C:/datos/isalab.fdb");
    }

    #[test]
    fn credentials_travel_in_the_environment_not_in_the_command_line() {
        let embedded = DbConfig::embedded(PathBuf::from("x.fdb"), PathBuf::from("fbclient.dll"));
        assert_eq!(
            auth_env(&embedded),
            vec![("ISC_USER", "SYSDBA".to_string())]
        );

        assert_eq!(
            auth_env(&remote()),
            vec![
                ("ISC_USER", "ISALAB_APP".to_string()),
                ("ISC_PASSWORD", "secreta".to_string())
            ]
        );

        // Lo importante: ni la contraseña ni los flags de credenciales pueden
        // aparecer en la línea de comandos del proceso hijo.
        let args = backup_args(&remote(), Path::new("copia.fbk"));
        let joined = args
            .iter()
            .map(|a| a.to_string_lossy())
            .collect::<Vec<_>>()
            .join(" ");
        assert!(!joined.contains("secreta"));
        assert!(!args
            .iter()
            .any(|a| a.to_string_lossy() == "-password" || a.to_string_lossy() == "-user"));
        assert_eq!(joined, "-b -t 192.168.1.10/3050:ISALAB copia.fbk");
    }

    #[test]
    fn refuses_to_overwrite_the_live_embedded_database() {
        let cfg = DbConfig::embedded(PathBuf::from("isalab.fdb"), PathBuf::from("fbclient.dll"));
        let err = create_backup(&cfg, &cfg.embedded_path)
            .expect_err("no debe aceptar la base viva como destino");
        assert!(err.to_string().contains("base de datos en uso"), "{err}");
    }

    #[test]
    fn finds_gbak_next_to_the_client_library() {
        let dir = std::env::temp_dir().join(format!("isalab_gbak_probe_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(gbak_exe_name()), b"probe").unwrap();

        // Buscador directo: prueba que la carpeta junto a fbclient se mira.
        assert_eq!(gbak_in(&dir), Some(dir.join(gbak_exe_name())));

        // `gbak_path` puede preferir FIREBIRD_DIR en CI, pero debe devolver un
        // archivo real (nunca una ruta inventada).
        let cfg = DbConfig::embedded(PathBuf::from("x.fdb"), dir.join("fbclient.dll"));
        let found = gbak_path(&cfg).expect("gbak debería localizarse en la carpeta de pruebas");
        assert!(found.is_file(), "gbak_path devolvió {}", found.display());

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Ida y vuelta real: crea una base, migra, copia con `gbak` y restaura la
    /// copia en otro archivo. Se omite si la máquina no tiene `gbak`.
    #[test]
    fn backup_restores_the_schema_and_the_counts() {
        let fbclient = fbclient_path();
        let probe = DbConfig::embedded(PathBuf::from("x.fdb"), fbclient.clone());
        if gbak_path(&probe).is_none() {
            eprintln!("backup: gbak no disponible en esta máquina; prueba omitida");
            return;
        }

        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let db_path = std::env::temp_dir().join(format!("isalab_backup_{stamp}.fdb"));
        let dest = std::env::temp_dir().join(format!("isalab_backup_{stamp}.fbk"));

        let mut conn = crate::db::create_database(&db_path, &fbclient).expect("crear base");
        // Con datos: la copia debe restaurar filas, no solo el esquema.
        run_migrations_with(
            &mut conn,
            MigrationContext {
                allow_demo_data: true,
            },
        )
        .expect("migrar base de prueba");
        drop(conn);

        let cfg = DbConfig::embedded(&db_path, &fbclient);
        let artifact = create_backup(&cfg, &dest).expect("crear copia");
        assert!(artifact.size_bytes > 0, "la copia no puede estar vacía");

        let report = verify_backup(&cfg, &dest).expect("restaurar la copia");
        assert_eq!(
            report.schema_version,
            crate::db::migrations::expected_version()
        );
        assert!(report.patients > 0, "la copia perdió los pacientes");
        assert!(report.users > 0, "la copia perdió los usuarios");

        let _ = std::fs::remove_file(&dest);
        cleanup_test_db(&db_path);
    }
}
