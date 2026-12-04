import { describe, it, expect, vi, beforeEach } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { BACKUP_STALE_DAYS } from "@/lib/backup-status";
import { BackupCard } from "./BackupCard";

const mockStatus = vi.fn();
const mockCreateBackup = vi.fn();

vi.mock("@/hooks/queries/use-backup", () => ({
  useServerBackupStatus: () => mockStatus(),
  useCreateBackupNow: () => mockCreateBackup(),
}));

vi.mock("@/hooks/use-permissions", () => ({
  usePermissions: () => ({ isAdmin: true }),
}));

/** Hora al estilo de `OPS` (`CURRENT_TIMESTAMP` de Firebird). */
function opsStamp(daysAgo: number): string {
  const d = new Date(Date.now() - daysAgo * 86_400_000);
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}.0000`;
}

beforeEach(() => {
  mockStatus.mockReset();
  mockCreateBackup.mockReset();
  mockCreateBackup.mockReturnValue({ mutateAsync: vi.fn(), isPending: false });
});

describe("BackupCard", () => {
  it("avisa cuando la última copia supera los días configurados", () => {
    mockStatus.mockReturnValue({
      data: { lastBackupAt: opsStamp(BACKUP_STALE_DAYS + 3), lastBackupFile: null },
      isLoading: false,
    });

    render(<BackupCard />);

    expect(screen.getByText(/Copia vencida/)).toBeInTheDocument();
    expect(screen.queryByText(/Al día/)).not.toBeInTheDocument();
  });

  it("no avisa si la copia es de hoy y permite copiar ahora", async () => {
    const mutateAsync = vi.fn().mockResolvedValue({
      path: "C:/datos/backups/isalab-20261203-101500.fbk",
      sizeBytes: 2048,
      schemaVersion: 38,
      patients: 1,
      invoices: 0,
      payments: 0,
      users: 1,
    });
    mockCreateBackup.mockReturnValue({ mutateAsync, isPending: false });
    mockStatus.mockReturnValue({
      data: { lastBackupAt: opsStamp(0), lastBackupFile: null },
      isLoading: false,
    });

    render(<BackupCard />);

    expect(screen.getByText(/Al día/)).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /Copiar ahora/i }));
    await waitFor(() => expect(mutateAsync).toHaveBeenCalledTimes(1));
  });

  it("no da la copia por vencida ni por inexistente si la consulta falla", () => {
    mockStatus.mockReturnValue({
      data: undefined,
      isLoading: false,
      isError: true,
    });

    render(<BackupCard />);

    expect(screen.getByText(/No se pudo comprobar la última copia/)).toBeInTheDocument();
    expect(screen.getByText(/Sin comprobar/)).toBeInTheDocument();
    expect(screen.queryByText(/Copia vencida/)).not.toBeInTheDocument();
    expect(screen.queryByText(/Sin copia registrada/)).not.toBeInTheDocument();
    expect(screen.queryByText(/Al día/)).not.toBeInTheDocument();
  });

  it("muestra 'sin copia registrada' cuando OPS no tiene fecha", () => {
    mockStatus.mockReturnValue({
      data: { lastBackupAt: null, lastBackupFile: null },
      isLoading: false,
    });

    render(<BackupCard />);

    expect(screen.getByText(/Sin copias verificadas registradas/)).toBeInTheDocument();
    expect(screen.getByText(/Sin copia registrada/)).toBeInTheDocument();
  });
});
