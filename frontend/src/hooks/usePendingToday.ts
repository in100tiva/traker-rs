import { useCallback, useEffect, useState } from "react";
import { getDashboard, subscribeInvalidation } from "@/api/client";
import { todayKey } from "@/lib/date";
import { useAuthStore } from "@/store/useAuthStore";
import type { PendingToday } from "@/types/domain";

export function usePendingToday(): PendingToday {
  const user = useAuthStore((s) => s.user);
  const [state, setState] = useState<PendingToday>({ pending: 0, total: 0 });

  const refresh = useCallback(async () => {
    if (!user) {
      setState({ pending: 0, total: 0 });
      return;
    }
    try {
      const dash = await getDashboard(todayKey());
      setState(dash.pendingToday);
    } catch (err) {
      console.error("[usePendingToday] fetch failed", err);
    }
  }, [user]);

  useEffect(() => {
    if (!user) {
      setState({ pending: 0, total: 0 });
      return;
    }
    void refresh();
    return subscribeInvalidation(() => {
      void refresh();
    });
  }, [user, refresh]);

  return state;
}
