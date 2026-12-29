/**
 * Lectura del estado de copias de seguridad que escribe la app en `OPS`.
 *
 * Vive fuera del componente para no mezclar exports de datos con
 * componentes (regla react-refresh) y para poder probarlo/importarlo desde
 * cualquier pantalla que muestre el aviso.
 */

/**
 * Días sin copia verificada antes de avisar en el panel. La copia automática
 * corre al arrancar cuando la última tiene más de 24 h, así que dos días sin
 * copia significan que esa rutina está fallando.
 */
export const BACKUP_STALE_DAYS = 2;

const DAY_MS = 86_400_000;

/**
 * `OPS` guarda `CURRENT_TIMESTAMP` de Firebird (`AAAA-MM-DD HH:MM:SS.0000`).
 * Se parsea a mano: la fracción de cuatro dígitos no la acepta `Date` en todos
 * los motores, y con ella `daysSinceBackup` daría `NaN` y nunca avisaría.
 */
function parseBackupTime(raw: string): Date | null {
  const m = /^(\d{4})-(\d{2})-(\d{2})[ T](\d{2}):(\d{2}):(\d{2})/.exec(raw);
  if (!m) return null;
  return new Date(
    Number(m[1]),
    Number(m[2]) - 1,
    Number(m[3]),
    Number(m[4]),
    Number(m[5]),
    Number(m[6]),
  );
}

/** Días transcurridos desde la última copia, o `null` si no se puede leer. */
export function daysSinceBackup(raw: string | null | undefined): number | null {
  if (!raw) return null;
  const at = parseBackupTime(raw);
  if (!at) return null;
  return (Date.now() - at.getTime()) / DAY_MS;
}
