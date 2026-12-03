import { useCallback, useEffect } from "react";
import { toast } from "sonner";
import { getAuthMe } from "@/api/client";
import { useAuthStore } from "@/store/useAuthStore";

export function useDb() {
  const { user, allowRegistration, ready, error, setSession, setError, resetForRetry } =
    useAuthStore();

  const loadSession = useCallback(async () => {
    try {
      const data = await getAuthMe();
      setSession(data.user ?? null, Boolean(data.allowRegistration));
    } catch (err) {
      console.error("[auth] session check failed", err);
      const e = err instanceof Error ? err : new Error(String(err));
      setError(e);
      toast.error("Falha ao conectar com o servidor", {
        description: e.message,
      });
    }
  }, [setSession, setError]);

  useEffect(() => {
    let cancelled = false;
    getAuthMe()
      .then((data) => {
        if (!cancelled) {
          setSession(data.user ?? null, Boolean(data.allowRegistration));
        }
      })
      .catch((err) => {
        if (cancelled) return;
        console.error("[auth] session check failed", err);
        const e = err instanceof Error ? err : new Error(String(err));
        setError(e);
        toast.error("Falha ao conectar com o servidor", {
          description: e.message,
        });
      });
    return () => {
      cancelled = true;
    };
  }, [setSession, setError]);

  const retry = useCallback(() => {
    resetForRetry();
    void loadSession();
  }, [resetForRetry, loadSession]);

  return {
    ready,
    user,
    allowRegistration,
    error,
    retry,
  };
}
