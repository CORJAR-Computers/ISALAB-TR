import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { api } from "@/lib/api";

/**
 * Última copia verificada registrada en `OPS` (la escriben la copia manual de
 * Ajustes y la automática del arranque). Sin `retry`: con la base caída el
 * panel ya muestra su propio error y no interesa insistir.
 */
export function useServerBackupStatus() {
  return useQuery({
    queryKey: ["backup-status"],
    queryFn: api.getServerBackupStatus,
    retry: false,
  });
}

/**
 * Crea una copia sin pedir ruta: el backend la deja en `<app_data>/backups`
 * junto a las automáticas y la verifica restaurándola en un temporal.
 */
export function useCreateBackupNow() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: () => api.createDatabaseBackup(""),
    onSuccess: () => {
      qc.invalidateQueries({ queryKey: ["backup-status"] });
    },
  });
}
