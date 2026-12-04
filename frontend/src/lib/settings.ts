export type Theme = "light" | "dark";

export interface AppSettings {
  theme: Theme;
  retroactiveLimitDays: number; // 0 = unlimited
  onboardingDone: boolean;
  defaultView: "today" | "habit";
  autoFreezeEnabled?: boolean;
  emailRemindersEnabled?: boolean;
  webhookUrl?: string;
  reminderTime?: string;
}

export const DEFAULT_SETTINGS: AppSettings = {
  theme: "dark",
  retroactiveLimitDays: 0,
  onboardingDone: false,
  defaultView: "today",
  autoFreezeEnabled: false,
  emailRemindersEnabled: false,
  webhookUrl: "",
  reminderTime: "20:00",
};

export const SETTINGS_KEY = "app";
