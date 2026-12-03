import { useCallback, useEffect, useState } from "react";
import { toast } from "sonner";
import {
  archiveHabit,
  createHabit,
  deleteHabit,
  listHabits,
  pauseHabit,
  reorderHabits,
  resumeHabit,
  subscribeInvalidation,
  unarchiveHabit,
  updateHabit,
} from "@/api/client";
import { useAuthStore } from "@/store/useAuthStore";
import type { Habit, HabitFormInput } from "@/types/domain";

export interface UseHabitsOptions {
  includeArchived?: boolean;
  includePaused?: boolean;
}

export function useHabits(options: UseHabitsOptions = {}) {
  const { includeArchived = false, includePaused = true } = options;
  const user = useAuthStore((s) => s.user);
  const [habits, setHabits] = useState<Habit[]>([]);
  const [loading, setLoading] = useState(true);

  const refresh = useCallback(async () => {
    if (!user) {
      setHabits([]);
      setLoading(false);
      return;
    }
    try {
      const rows = await listHabits({
        archived: includeArchived ? "all" : "false",
      });
      const filtered = includePaused ? rows : rows.filter((h) => !h.pausedAt);
      setHabits(filtered);
    } catch (err) {
      console.error("[habits] fetch failed", err);
      toast.error("Falha ao carregar hábitos");
    } finally {
      setLoading(false);
    }
  }, [user, includeArchived, includePaused]);

  useEffect(() => {
    if (!user) {
      setHabits([]);
      setLoading(false);
      return;
    }
    setLoading(true);
    void refresh();
    return subscribeInvalidation(() => {
      void refresh();
    });
  }, [user, refresh]);

  const create = useCallback(
    async (input: HabitFormInput) => {
      if (!user) return null;
      try {
        const row = await createHabit(input);
        toast.success(`Hábito "${row.name}" criado`);
        return row;
      } catch (err) {
        toast.error("Falha ao criar hábito", {
          description: (err as Error).message,
        });
        return null;
      }
    },
    [user],
  );

  const update = useCallback(
    async (id: number, patch: Partial<HabitFormInput>) => {
      if (!user) return;
      try {
        await updateHabit(id, patch);
      } catch (err) {
        toast.error("Falha ao atualizar hábito", {
          description: (err as Error).message,
        });
      }
    },
    [user],
  );

  const archiveWithUndo = useCallback(
    async (id: number, name: string) => {
      if (!user) return;
      try {
        await archiveHabit(id);
        toast("Hábito arquivado", {
          description: name,
          action: {
            label: "Desfazer",
            onClick: () => {
              void unarchiveHabit(id);
            },
          },
        });
      } catch (err) {
        toast.error("Falha ao arquivar", {
          description: (err as Error).message,
        });
      }
    },
    [user],
  );

  const unarchive = useCallback(
    async (id: number) => {
      if (!user) return;
      try {
        await unarchiveHabit(id);
        toast.success("Hábito restaurado");
      } catch (err) {
        toast.error("Falha ao restaurar", {
          description: (err as Error).message,
        });
      }
    },
    [user],
  );

  const pause = useCallback(
    async (id: number) => {
      if (!user) return;
      try {
        await pauseHabit(id);
        toast("Hábito pausado", {
          description: "Não quebra streak; não aparece em 'Hoje'.",
          action: {
            label: "Retomar",
            onClick: () => {
              void resumeHabit(id);
            },
          },
        });
      } catch (err) {
        toast.error("Falha ao pausar", {
          description: (err as Error).message,
        });
      }
    },
    [user],
  );

  const resume = useCallback(
    async (id: number) => {
      if (!user) return;
      try {
        await resumeHabit(id);
        toast.success("Hábito retomado");
      } catch (err) {
        toast.error("Falha ao retomar", {
          description: (err as Error).message,
        });
      }
    },
    [user],
  );

  const remove = useCallback(
    async (id: number, name: string) => {
      if (!user) return;
      try {
        await archiveHabit(id);
        toast("Hábito excluído", {
          description: `"${name}" foi movido para arquivados.`,
          action: {
            label: "Desfazer",
            onClick: () => {
              void unarchiveHabit(id);
            },
          },
        });
      } catch (err) {
        toast.error("Falha ao excluir", {
          description: (err as Error).message,
        });
      }
    },
    [user],
  );

  const hardDelete = useCallback(
    async (id: number) => {
      if (!user) return;
      try {
        await deleteHabit(id);
        toast.success("Hábito removido permanentemente");
      } catch (err) {
        toast.error("Falha ao remover hábito", {
          description: (err as Error).message,
        });
      }
    },
    [user],
  );

  const reorder = useCallback(
    async (orderedIds: number[]) => {
      if (!user) return;
      setHabits((prev) => {
        const orderMap = new Map(orderedIds.map((id, i) => [id, i]));
        return [...prev].sort(
          (a, b) =>
            (orderMap.get(a.id) ?? a.sortOrder) -
            (orderMap.get(b.id) ?? b.sortOrder),
        );
      });
      try {
        await reorderHabits(orderedIds);
      } catch (err) {
        toast.error("Falha ao reordenar hábitos", {
          description: (err as Error).message,
        });
      }
    },
    [user],
  );

  return {
    habits,
    loading,
    refresh,
    create,
    update,
    archive: archiveWithUndo,
    unarchive,
    pause,
    resume,
    remove,
    hardDelete,
    reorder,
  };
}
