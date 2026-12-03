/**
 * App bootstrap: ensures install_id and timezone are present in settings,
 * records lifecycle events (install, app_open) on startup. Idempotent.
 */

import { getSettings, recordEvent, updateSetting } from "@/api/client";
import { readSettingFromMap } from "./aggregations";
import { getUserTimezone } from "./timezone";

const INSTALL_KEY = "install";
const REENGAGE_KEY = "lastSeenAt";

interface InstallSettings {
  installId: string;
  installedAt: string;
  timezone: string;
}

function generateInstallId(): string {
  if (typeof crypto !== "undefined" && "randomUUID" in crypto) {
    return crypto.randomUUID();
  }
  return `inst_${Math.random().toString(36).slice(2, 12)}`;
}

/**
 * Returns the install record, creating it (and emitting an "install" event)
 * on first run. Always emits an "app_open" event with timestamp.
 */
export async function bootstrap(
  initialSettings?: Record<string, string>,
): Promise<{ installId: string; firstRun: boolean; daysAway: number }> {
  const settingsMap = initialSettings ?? (await getSettings());
  let install = readSettingFromMap<InstallSettings>(settingsMap, INSTALL_KEY);
  let firstRun = false;

  if (!install) {
    install = {
      installId: generateInstallId(),
      installedAt: new Date().toISOString(),
      timezone: getUserTimezone(),
    };
    await updateSetting(INSTALL_KEY, install, { silent: true });
    await recordEvent({
      type: "install",
      payload: { installId: install.installId, timezone: install.timezone },
    });
    firstRun = true;
  } else if (install.timezone !== getUserTimezone()) {
    install = { ...install, timezone: getUserTimezone() };
    await updateSetting(INSTALL_KEY, install, { silent: true });
  }

  await recordEvent({
    type: "app_open",
    payload: { timezone: install.timezone },
  });

  const lastSeen = readSettingFromMap<{ at: string }>(
    settingsMap,
    REENGAGE_KEY,
  );
  const now = new Date();
  let daysAway = 0;
  if (lastSeen?.at) {
    const ms = now.getTime() - new Date(lastSeen.at).getTime();
    daysAway = Math.max(0, Math.floor(ms / (1000 * 60 * 60 * 24)));
  }
  await updateSetting(REENGAGE_KEY, { at: now.toISOString() }, { silent: true });

  return { installId: install.installId, firstRun, daysAway };
}

export async function trackActivationOnFirstCheck(): Promise<void> {
  await recordEvent({ type: "activation" });
}
