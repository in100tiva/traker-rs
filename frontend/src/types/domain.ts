import type { DateKey } from "@/lib/date";

export interface User {
  id: number;
  name: string;
  email: string;
  username?: string | null;
  timezone?: string | null;
  isPublicProfile?: boolean;
  createdAt?: string;
  updatedAt?: string;
}

export interface AuthMeResponse {
  user: User | null;
  allowRegistration: boolean;
}

export interface Habit {
  id: number;
  userId?: number;
  name: string;
  slug?: string;
  description: string | null;
  emoji: string | null;
  color: string;
  targetPerWeek: number;
  targetPerDay: number | null;
  unit: string | null;
  isNegative: boolean;
  tag: string | null;
  schedule: number;
  sortOrder: number;
  triggerType: string | null;
  triggerValue: string | null;
  isPublic?: boolean;
  pausedAt: string | null;
  archivedAt: string | null;
  createdAt: string;
  updatedAt?: string;
}

export interface HabitWithStats extends Habit {
  currentStreak: number;
  longestStreak: number;
  weeklyGoalStreak: number;
  weeklyCount: number;
  completionRate30d: number;
  totalCompletions: number;
  lastCompletionDate: DateKey | null;
  todayCount: number;
  todayNote: string | null;
  isCompletedToday: boolean;
}

export interface HabitFormInput {
  name: string;
  description?: string | null;
  emoji?: string | null;
  color?: string;
  targetPerWeek?: number;
  targetPerDay?: number | null;
  unit?: string | null;
  isNegative?: boolean;
  tag?: string | null;
  schedule?: number;
  triggerType?: string | null;
  triggerValue?: unknown;
  isPublic?: boolean;
}

export interface Completion {
  id: number;
  habitId: number;
  userId?: number;
  date: DateKey;
  count: number;
  note: string | null;
  createdAt?: string;
  updatedAt?: string;
}

export interface CompletionRecord {
  date: DateKey;
  count: number;
  note: string | null;
}

export interface WeeklyCount {
  weekStart: DateKey;
  count: number;
}

export interface WeekdayPoint {
  dow: number;
  label?: string;
  count: number;
  rate?: number;
}

export interface StreakHistoryPoint {
  date: DateKey;
  streak: number;
}

export interface HeatmapCell {
  date: DateKey;
  count: number;
  level: number;
}

export interface Freeze {
  id: number;
  userId?: number;
  habitId: number | null;
  usedAt: string;
  monthKey: string;
  reason: string | null;
  createdAt?: string;
}

export type XpKind =
  | "habit_check"
  | "completion"
  | "streak_bonus"
  | "drop"
  | "milestone"
  | "freeze_grant"
  | "onboarding";

export interface XpLog {
  id: number;
  userId?: number;
  habitId: number | null;
  amount: number;
  kind: XpKind | string;
  payload: unknown;
  createdAt: string;
}

export interface HabitEvent {
  id: number;
  userId?: number;
  type: string;
  payload: unknown;
  createdAt: string;
}

export type AppEvent = HabitEvent;

export interface PendingToday {
  pending: number;
  total: number;
  habitIds?: number[];
}

export interface DashboardLevelInfo {
  level: number;
  title: string;
  avatarTier: string;
  totalXp: number;
  currentLevelXp: number;
  nextLevelXp: number;
  xpIntoLevel: number;
  xpForNextLevel: number;
  progressPct: number;
}

export interface DashboardResponse {
  habits: HabitWithStats[];
  completions: Completion[];
  pendingToday: PendingToday;
  heatmap: HeatmapCell[];
  weekdayHistogram: WeekdayPoint[];
  streakTrend: StreakHistoryPoint[];
  xpTotal: number;
  levelInfo: DashboardLevelInfo;
  recentXp: XpLog[];
  freezes: Freeze[];
  freezesUsedThisMonth: number;
  freezeQuota: number;
  recentEvents: HabitEvent[];
  settings: Record<string, string>;
}

export interface HabitInsightsResponse {
  habit: Habit;
  currentStreak: number;
  longestStreak: number;
  weeklyGoalStreak: number;
  completionRate: number;
  totalCompletions: number;
  lastCompletion: DateKey | null;
  weeklyCounts: WeeklyCount[];
  weekdayHistogram: WeekdayPoint[];
  streakHistory: StreakHistoryPoint[];
  heatmap: HeatmapCell[];
  freezes: Freeze[];
}

export interface ToggleResult {
  completed: boolean;
  count: number;
  xpDelta: number;
  completion: Completion | null;
  currentStreak: number;
  longestStreak: number;
  newlyReachedMilestone: number | null;
}

export interface GamificationResponse {
  xpTotal: number;
  levelInfo: DashboardLevelInfo;
  recentXp: XpLog[];
  freezes: Freeze[];
  freezesUsedThisMonth: number;
  freezeQuota: number;
}

export interface ExportHabitItem {
  id?: string | number;
  name: string;
  description?: string | null;
  emoji?: string | null;
  color?: string;
  targetPerWeek?: number;
  targetPerDay?: number | null;
  unit?: string | null;
  isNegative?: boolean;
  tag?: string | null;
  schedule?: number;
  sortOrder?: number;
  triggerType?: string | null;
  triggerValue?: unknown;
  isPublic?: boolean;
  pausedAt?: string | null;
  archivedAt?: string | null;
  createdAt?: string;
}

export interface ExportPayload {
  version: 1 | 2;
  exportedAt: string;
  habits: ExportHabitItem[];
  completions: {
    habitId: string | number;
    date: DateKey;
    count: number;
    note?: string | null;
  }[];
  settings?: { key: string; value: unknown }[] | Record<string, unknown>;
  xpLog?: unknown[];
  events?: unknown[];
  freezes?: unknown[];
}

export interface ImportResult {
  imported: {
    habits: number;
    completions: number;
    settings: number;
    xpLog?: number;
    events?: number;
    freezes?: number;
  };
}

export interface ApiToken {
  id: number;
  name: string;
  lastUsedAt: string | null;
  expiresAt: string | null;
  createdAt: string;
}

export interface CreateApiTokenResponse {
  token: ApiToken;
  plainTextToken: string;
}
