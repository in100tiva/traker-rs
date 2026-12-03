import { describe, it, expect } from "vitest";
import {
  computeCompletionRate,
  computePendingToday,
  computeStreakHistory,
  computeWeekdayHistogram,
  computeWeeklyCounts,
  parseSettingValue,
  readSettingFromMap,
} from "@/lib/aggregations";
import { parseDateValue, todayKey } from "@/lib/date";
import type { Habit } from "@/types/domain";

function fakeHabit(over: Partial<Habit> = {}): Habit {
  return {
    id: 1,
    name: "Ler",
    description: null,
    emoji: null,
    color: "#22c55e",
    targetPerWeek: 7,
    targetPerDay: null,
    unit: null,
    isNegative: false,
    tag: null,
    schedule: 127,
    sortOrder: 1,
    triggerType: null,
    triggerValue: null,
    pausedAt: null,
    archivedAt: null,
    createdAt: "2026-04-01T00:00:00.000Z",
    ...over,
  };
}

describe("aggregations helpers", () => {
  it("groups completions by ISO week Monday-based", () => {
    const weeks = computeWeeklyCounts([
      { date: "2026-04-14", count: 1, note: null },
      { date: "2026-04-16", count: 1, note: null },
      { date: "2026-04-20", count: 1, note: null },
    ]);
    const byWeek = Object.fromEntries(weeks.map((w) => [w.weekStart, w.count]));
    expect(byWeek["2026-04-13"]).toBe(2);
    expect(byWeek["2026-04-20"]).toBe(1);
  });

  it("computes completion rate over date window", () => {
    const rate = computeCompletionRate(
      [
        { date: "2026-04-14", count: 1, note: null },
        { date: "2026-04-16", count: 1, note: null },
        { date: "2026-04-20", count: 1, note: null },
      ],
      "2026-04-14",
      "2026-04-20",
    );
    expect(rate).toBeCloseTo(3 / 7, 5);
  });

  it("buckets completions by weekday (0=Sun..6=Sat)", () => {
    const hist = computeWeekdayHistogram(
      [
        { date: "2026-04-13", count: 1, note: null }, // Mon
        { date: "2026-04-15", count: 1, note: null }, // Wed
        { date: "2026-04-20", count: 1, note: null }, // Mon
      ],
      parseDateValue("2026-04-20"),
    );
    expect(hist).toHaveLength(7);
    expect(hist[1].count).toBe(2);
    expect(hist[3].count).toBe(1);
    expect(hist[0].count).toBe(0);
  });

  it("computes streak history over N days", () => {
    const today = todayKey();
    const hist = computeStreakHistory(
      [{ date: today, count: 1, note: null }],
      7,
    );
    expect(hist).toHaveLength(7);
    expect(hist[hist.length - 1].date).toBe(today);
    expect(hist[hist.length - 1].streak).toBe(1);
  });

  it("computes pending today excluding archived, paused, and unscheduled habits", () => {
    const today = todayKey();
    const dow = parseDateValue(today).getDay();
    const excludingToday = 127 & ~(1 << dow);

    const habits: Habit[] = [
      fakeHabit({ id: 1, name: "Ativo done" }),
      fakeHabit({ id: 2, name: "Ativo pending" }),
      fakeHabit({ id: 3, name: "Pausado", pausedAt: today }),
      fakeHabit({ id: 4, name: "Arquivado", archivedAt: "2026-04-01T00:00:00Z" }),
      fakeHabit({ id: 5, name: "Outro dia", schedule: excludingToday }),
    ];

    const res = computePendingToday(habits, new Set([1]), today);
    expect(res.total).toBe(2);
    expect(res.pending).toBe(1);
    expect(res.habitIds).toEqual([2]);
  });

  it("parses JSON-serialized and object settings safely", () => {
    expect(parseSettingValue<{ theme: string }>('{"theme":"dark"}')).toEqual({
      theme: "dark",
    });
    expect(readSettingFromMap<{ theme: string }>({ app: '{"theme":"light"}' }, "app")).toEqual({
      theme: "light",
    });
    expect(readSettingFromMap({}, "missing")).toBeNull();
  });

  it("parseDateValue parses YYYY-MM-DD in local time without UTC shift", () => {
    const d = parseDateValue("2026-04-20");
    expect(d.getFullYear()).toBe(2026);
    expect(d.getMonth()).toBe(3);
    expect(d.getDate()).toBe(20);
  });
});
