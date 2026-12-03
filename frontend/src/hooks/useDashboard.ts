import { useCallback, useEffect, useState } from "react";
import { getDashboard, subscribeInvalidation } from "@/api/client";
import { todayKey } from "@/lib/date";
import { useAuthStore } from "@/store/useAuthStore";
import type { DashboardResponse } from "@/types/domain";

export function useDashboard() {
  const user = useAuthStore((s) => s.user);
  const [dashboard, setDashboard] = useState<DashboardResponse | null>(null);
  const [loading, setLoading] = useState(false);

  const refresh = useCallback(async () => {
    if (!user) {
      setDashboard(null);
      setLoading(false);
      return;
    }
    try {
      const data = await getDashboard(todayKey());
      setDashboard(data);
    } catch (err) {
      console.error("[dashboard] fetch failed", err);
    } finally {
      setLoading(false);
    }
  }, [user]);

  useEffect(() => {
    if (!user) {
      setDashboard(null);
      setLoading(false);
      return;
    }
    setLoading(true);
    void refresh();
    return subscribeInvalidation(() => {
      void refresh();
    });
  }, [user, refresh]);

  return { dashboard, loading, refresh };
}
