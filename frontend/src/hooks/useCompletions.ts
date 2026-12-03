import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { toast } from "sonner";
import {
  getHabitInsights,
  incrementCompletion,
  listCompletions,
  setCompletionNote,
  subscribeInvalidation,
  toggleCompletion,
} from "@/api/client";
import { computeWeeklyCounts } from "@/lib/aggregations";
import { lastNDays, toDateKey } from "@/lib/date";
import { useAuthStore } from "@/store/useAuthStore";
import type {
  CompletionRecord,
  ToggleResult,
  WeeklyCount,
} from "@/types/domain";

export function useCompletions(habitId: number | null, windowDays = 371) {
  const user = useAuthStore((s) => s.user);
  const [completions, setCompletions] = useState<CompletionRecord[]>([]);
  const [weekly, setWeekly] = useState<WeeklyCount[]>([]);
  const [loading, setLoading] = useState(false);

  const { from, to } = useMemo(() => {
    const days = lastNDays(new Date(), windowDays);
    return { from: days[0], to: days[days.length - 1] };
  }, [windowDays]);

  const paramsRef = useRef({ habitId, from, to });
  paramsRef.current = { habitId, from, to };

  const refreshAll = useCallback(async () => {
    const { habitId: hid, from: f, to: t } = paramsRef.current;
    if (!user || hid === null) {
      setCompletions([]);
      setWeekly([]);
      return;
    }
    try {
      const [allRows, insights] = await Promise.all([
        listCompletions({ from: f, to: t, habitId: hid }),
        getHabitInsights(hid, t).catch(() => null),
      ]);
      const records: CompletionRecord[] = allRows
        .filter((r) => r.habitId === hid)
        .sort((a, b) => a.date.localeCompare(b.date))
        .map((r) => ({ date: r.date, count: r.count, note: r.note }));
      setCompletions(records);

      const serverWeekly = insights?.weeklyCounts;
      const hasValidWeekStart =
        Array.isArray(serverWeekly) &&
        serverWeekly.every(
          (w) => typeof w.weekStart === "string" && w.weekStart.length > 0,
        );
      setWeekly(
        hasValidWeekStart && serverWeekly.length > 0
          ? serverWeekly
          : computeWeeklyCounts(records, 12),
      );
    } catch (err) {
      console.error("[completions] fetch failed", err);
      toast.error("Falha ao carregar marcações");
    } finally {
      setLoading(false);
    }
  }, [user]);

  useEffect(() => {
    if (!user || habitId === null) {
      setCompletions([]);
      setWeekly([]);
      setLoading(false);
      return;
    }
    setLoading(true);
    void refreshAll();
    return subscribeInvalidation(() => {
      void refreshAll();
    });
  }, [user, habitId, from, to, refreshAll]);

  const toggle = useCallback(
    async (date: Date): Promise<ToggleResult | null> => {
      if (!user || habitId === null) return null;
      try {
        return await toggleCompletion(habitId, toDateKey(date));
      } catch (err) {
        toast.error("Falha ao atualizar marcação", {
          description: (err as Error).message,
        });
        return null;
      }
    },
    [user, habitId],
  );

  const increment = useCallback(
    async (date: Date, delta: number): Promise<ToggleResult | null> => {
      if (!user || habitId === null) return null;
      try {
        return await incrementCompletion(habitId, toDateKey(date), delta);
      } catch (err) {
        toast.error("Falha ao atualizar contador", {
          description: (err as Error).message,
        });
        return null;
      }
    },
    [user, habitId],
  );

  const updateNote = useCallback(
    async (date: Date, note: string | null) => {
      if (!user || habitId === null) return;
      try {
        await setCompletionNote(habitId, toDateKey(date), note);
      } catch (err) {
        toast.error("Falha ao salvar nota", {
          description: (err as Error).message,
        });
      }
    },
    [user, habitId],
  );

  return { completions, weekly, loading, toggle, increment, updateNote };
}
