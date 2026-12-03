import { useCallback, useEffect, useState } from "react";
import { toast } from "sonner";
import {
  getSettings,
  subscribeInvalidation,
  updateSetting,
} from "@/api/client";
import { readSettingFromMap } from "@/lib/aggregations";
import {
  DEFAULT_SETTINGS,
  SETTINGS_KEY,
  type AppSettings,
} from "@/lib/settings";
import { useAuthStore } from "@/store/useAuthStore";

export function useSettings() {
  const user = useAuthStore((s) => s.user);
  const [settings, setSettingsState] = useState<AppSettings>(DEFAULT_SETTINGS);
  const [loaded, setLoaded] = useState(false);

  const refresh = useCallback(async () => {
    if (!user) {
      setSettingsState(DEFAULT_SETTINGS);
      setLoaded(false);
      return;
    }
    try {
      const map = await getSettings();
      const value = readSettingFromMap<AppSettings>(map, SETTINGS_KEY);
      setSettingsState({ ...DEFAULT_SETTINGS, ...(value ?? {}) });
    } catch {
      // Keep current settings on transient error
    } finally {
      setLoaded(true);
    }
  }, [user]);

  useEffect(() => {
    if (!user) {
      setSettingsState(DEFAULT_SETTINGS);
      setLoaded(false);
      return;
    }
    void refresh();
    return subscribeInvalidation(() => {
      void refresh();
    });
  }, [user, refresh]);

  useEffect(() => {
    const html = document.documentElement;
    html.classList.toggle("dark", settings.theme === "dark");
    html.classList.toggle("light", settings.theme === "light");
  }, [settings.theme]);

  const update = useCallback(
    async (patch: Partial<AppSettings>) => {
      let nextSettings: AppSettings = DEFAULT_SETTINGS;
      setSettingsState((prev) => {
        nextSettings = { ...prev, ...patch };
        return nextSettings;
      });
      if (!user) return;
      try {
        await updateSetting(SETTINGS_KEY, nextSettings);
      } catch (err) {
        toast.error("Falha ao salvar preferências", {
          description: (err as Error).message,
        });
      }
    },
    [user],
  );

  return { settings, update, loaded };
}
