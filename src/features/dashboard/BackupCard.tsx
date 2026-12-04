import {
  AlertTriangle,
  CheckCircle2,
  CircleHelp,
  DatabaseBackup,
  Loader2,
} from "lucide-react";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import {
  useCreateBackupNow,
  useServerBackupStatus,
} from "@/hooks/queries/use-backup";
import { usePermissions } from "@/hooks/use-permissions";
import { getErrorMessage } from "@/lib/api";
import { BACKUP_STALE_DAYS, daysSinceBackup } from "@/lib/backup-status";
import { cn, formatDateTime } from "@/lib/utils";

/**
 * Aviso de copia vencida fuera de Ajustes: muestra la última copia registrada
 * en `OPS` y permite copiar ahora sin abrir un diálogo de guardar.
 */
export function BackupCard() {
  const { isAdmin } = usePermissions();
  const status = useServerBackupStatus();
  const createBackup = useCreateBackupNow();

  const lastBackupAt = status.data?.lastBackupAt ?? null;
  const ageDays = daysSinceBackup(lastBackupAt);
  const never = !lastBackupAt;
  const days = ageDays === null ? 0 : Math.floor(ageDays);
  // Con la consulta caída no hay dato: ni «sin copia» ni «vencida», porque no
  // se sabe. La tarjeta lo dice y no avisa.
  const failed = status.isError;
  // Una fecha que no se puede leer también avisa: mejor una copia de más que
  // una tarjeta en verde sin datos detrás.
  const stale =
    !status.isLoading && !failed && (ageDays === null || ageDays > BACKUP_STALE_DAYS);

  const description = status.isLoading
    ? "Comprobando la última copia registrada…"
    : failed
      ? "No se pudo comprobar la última copia: el servidor no responde. No se sabe si está al día."
      : !lastBackupAt
        ? `Sin copias verificadas registradas en esta base. Se recomienda una al menos cada ${BACKUP_STALE_DAYS} días.`
        : ageDays !== null && days >= 1
          ? `Última copia verificada: ${formatDateTime(lastBackupAt)} · hace ${days} día${days === 1 ? "" : "s"}`
          : `Última copia verificada: ${formatDateTime(lastBackupAt)} · hoy`;

  const handleBackupNow = async () => {
    try {
      const result = await createBackup.mutateAsync();
      toast.success("Copia creada y restauración verificada", {
        description: `${result.path} · ${Math.max(1, Math.round(result.sizeBytes / 1024))} KB · esquema v${result.schemaVersion}`,
        duration: 8000,
      });
    } catch (e) {
      toast.error("No se pudo crear la copia de seguridad", {
        description: getErrorMessage(e),
        duration: 10000,
      });
    }
  };

  return (
    <Card
      className={cn(
        "gap-0 p-0",
        stale && !status.isLoading && "border-warning/60",
      )}
    >
      <CardContent className="flex flex-wrap items-center gap-3 p-4">
        <div
          className={cn(
            "flex size-9 shrink-0 items-center justify-center rounded-lg",
            stale
              ? "bg-warning/15 text-warning"
              : failed
                ? "bg-muted text-muted-foreground"
                : "bg-success/15 text-success",
          )}
        >
          <DatabaseBackup className="size-4" />
        </div>
        <div className="min-w-0 flex-1">
          <p className="text-sm font-semibold">Copia de seguridad de la base</p>
          <p className="text-muted-foreground text-xs">{description}</p>
        </div>

        {!status.isLoading &&
          (failed ? (
            <Badge variant="outline" className="text-muted-foreground">
              <CircleHelp className="size-3" />
              Sin comprobar
            </Badge>
          ) : stale ? (
            <Badge variant="warning">
              <AlertTriangle className="size-3" />
              {never ? "Sin copia registrada" : `Copia vencida · ${days} días`}
            </Badge>
          ) : (
            <Badge variant="outline" className="text-success">
              <CheckCircle2 className="size-3" />
              Al día
            </Badge>
          ))}

        {isAdmin && (
          <Button
            size="sm"
            className="gap-2"
            disabled={createBackup.isPending}
            onClick={() => void handleBackupNow()}
          >
            {createBackup.isPending ? (
              <Loader2 className="size-4 animate-spin" />
            ) : (
              <DatabaseBackup className="size-4" />
            )}
            Copiar ahora
          </Button>
        )}
      </CardContent>
    </Card>
  );
}
