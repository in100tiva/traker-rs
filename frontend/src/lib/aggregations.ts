import { addDays, differenceInCalendarDays } from "date-fns";
import { fromDateKey, toDateKey, weekStartKey, type DateKey } from "./date";
import { ALL_DAYS_SCHEDULE, isScheduledOn } from "./schedule";
import type {
  CompletionRecord,
  Habit,
  PendingToday,
  StreakHistoryPoint,
  WeekdayPoint,
  WeeklyCount,
} from "@/types/domain";

/** Parse raw setting value (JSON-encoded string from DB or already parsed value). */
export function parseSettingValue<T>(raw: unknown): T | null {
  if (raw === undefined || raw === null) return null;
  if (typeof raw === "string") {
    try {
      return JSON.parse(raw) as T;
    } catch {
      return raw as unknown as T;
    }
  }
  return raw as T;
}

export function readSettingFromMap<T>(
  settings: Record<string, unknown> | undefined | null,
  key: string,
): T | null {
  if (!settings || !(key in settings)) return null;
  return parseSettingValue<T>(settings[key]);
}

/** Group completions by ISO week (Monday start), oldest first, capped to `weeks`. */
export function computeWeeklyCounts(
  completions: CompletionRecord[],
  weeks = 12,
): WeeklyCount[] {
  const byWeek = new Map<DateKey, number>();
  for (const c of completions) {
    if (c.count <= 0) continue;
    const wk = weekStartKey(fromDateKey(c.date));
    byWeek.set(wk, (byWeek.get(wk) ?? 0) + 1);
  }
  const sorted = Array.from(byWeek.entries())
    .sort(([a], [b]) => a.localeCompare(b))
    .map(([weekStart, count]) => ({ weekStart, count }));
  return sorted.slice(-weeks);
}

/** Completion ratio (0..1) over [from..to] inclusive. */
export function computeCompletionRate(
  completions: CompletionRecord[],
  from: DateKey,
  to: DateKey,
): number {
  const windowDays = differenceInCalendarDays(fromDateKey(to), fromDateKey(from)) + 1;
  if (windowDays <= 0) return 0;
  const doneDays = new Set(
    completions
      .filter((c) => c.count > 0 && c.date >= from && c.date <= to)
      .map((c) => c.date),
  );
  return doneDays.size / windowDays;
}

const DOW_LABELS = ["Dom", "Seg", "Ter", "Qua", "Qui", "Sex", "Sáb"];

/** Array of 7 entries [0..6] = [Sun..Sat] with count and rate. */
export function computeWeekdayHistogram(
  completions: CompletionRecord[],
  today: Date = new Date(),
): WeekdayPoint[] {
  const buckets: WeekdayPoint[] = Array.from({ length: 7 }, (_, dow) => ({
    dow,
    label: DOW_LABELS[dow],
    count: 0,
    rate: 0,
  }));

  const positive = completions.filter((c) => c.count > 0);
  if (positive.length === 0) return buckets;

  let earliest = positive[0].date;
  for (const c of positive) {
    if (c.date < earliest) earliest = c.date;
    const dow = fromDateKey(c.date).getDay();
    buckets[dow].count += 1;
  }

  const totalDays = Math.max(
    1,
    differenceInCalendarDays(today, fromDateKey(earliest)) + 1,
  );
  const occurrences = Math.max(1, Math.round(totalDays / 7));
  for (const b of buckets) {
    b.rate = Math.min(1, b.count / occurrences);
  }
  return buckets;
}

/** Daily streak value at end of each day for the last N days. */
export function computeStreakHistory(
  completions: CompletionRecord[],
  days = 90,
  today: Date = new Date(),
): StreakHistoryPoint[] {
  const set = new Set(completions.filter((c) => c.count > 0).map((c) => c.date));
  const out: StreakHistoryPoint[] = [];
  for (let i = days - 1; i >= 0; i--) {
    const d = addDays(today, -i);
    const dKey = toDateKey(d);
    let streak = 0;
    const cursor = new Date(d);
    while (set.has(toDateKey(cursor))) {
      streak += 1;
      cursor.setDate(cursor.getDate() - 1);
    }
    out.push({ date: dKey, streak });
  }
  return out;
}

/** Pending active/unpaused habits scheduled for `todayKey`. */
export function computePendingToday(
  habits: Habit[],
  completedHabitIdsToday: Set<number>,
  todayKeyStr: DateKey,
): PendingToday {
  const todayDate = fromDateKey(todayKeyStr);
  const scheduled = habits.filter(
    (h) =>
      !h.archivedAt &&
      !h.pausedAt &&
      isScheduledOn(h.schedule ?? ALL_DAYS_SCHEDULE, todayDate),
  );
  const pendingIds = scheduled
    .filter((h) => !completedHabitIdsToday.has(h.id))
    .map((h) => h.id);
  return {
    total: scheduled.length,
    pending: pendingIds.length,
    habitIds: pendingIds,
  };
}
