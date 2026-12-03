import { useMemo, useState } from "react";
import type {
  Completion,
  CompletionRecord,
  Habit,
  HabitWithStats,
  WeeklyCount,
} from "@/types/domain";
import { Hero } from "./Hero";
import { HabitGridCard } from "./HabitGridCard";
import { HabitDetail } from "./HabitDetail";
import { HabitGlyph } from "./HabitGlyph";
import { Button } from "@/components/ui/button";
import { HIcon } from "./icons/HIcon";
import { toDateKey, todayKey, type DateKey } from "@/lib/date";
import { addDays, startOfWeek } from "date-fns";
import {
  ALL_DAYS_SCHEDULE,
  isScheduledOn,
} from "@/lib/schedule";
import {
  calculateCurrentStreak,
  calculateLongestStreak,
} from "@/lib/streak";
import { cn } from "@/lib/utils";

interface Props {
  userName?: string;
  habits: Habit[];
  habitsWithStats?: HabitWithStats[];
  completions: Completion[];
  selected: Habit | null;
  detailCompletions: CompletionRecord[];
  detailWeekly: WeeklyCount[];
  retroactiveLimitDays: number;
  onSelectHabit: (id: number) => void;
  onToggleAny: (
    habitId: number,
    date: Date,
    sourceEl?: Element | null,
  ) => Promise<void>;
  onToggleDetailToday: () => void;
  onIncrementDetailToday: (delta: number) => void;
  onEditDetail: () => void;
  onArchiveDetail: () => void;
  onUnarchiveDetail: () => void;
  onPauseDetail: () => void;
  onResumeDetail: () => void;
  onDeleteDetail: () => void;
  onCellClickDetail: (date: Date) => void;
  onOpenCreate: () => void;
}

interface AllDatesMap {
  [habitId: number]: DateKey[];
}

/**
 * Dashboard view — hero + habits grid + detail panel.
 * Handles both "today" and "archived" (via the Sidebar's toggle; we check
 * the habit list passed in).
 */
export function TodayView({
  userName,
  habits,
  habitsWithStats,
  completions,
  selected,
  detailCompletions,
  detailWeekly,
  retroactiveLimitDays,
  onSelectHabit,
  onToggleAny,
  onToggleDetailToday,
  onIncrementDetailToday,
  onEditDetail,
  onArchiveDetail,
  onUnarchiveDetail,
  onPauseDetail,
  onResumeDetail,
  onDeleteDetail,
  onCellClickDetail,
  onOpenCreate,
}: Props) {
  const today = todayKey();
  const [filter, setFilter] = useState<string>("Todos");

  const statsMap = useMemo(() => {
    const map = new Map<number, HabitWithStats>();
    for (const hw of habitsWithStats ?? []) map.set(hw.id, hw);
    return map;
  }, [habitsWithStats]);

  const { todayMap, allDates } = useMemo(() => {
    const tMap = new Map<number, { count: number }>();
    const datesMap: AllDatesMap = {};
    for (const c of completions) {
      if (c.count <= 0) continue;
      if (c.date === today) {
        tMap.set(c.habitId, { count: c.count });
      }
      if (!datesMap[c.habitId]) datesMap[c.habitId] = [];
      datesMap[c.habitId].push(c.date);
    }
    for (const id of Object.keys(datesMap)) {
      datesMap[Number(id)].sort();
    }
    return { todayMap: tMap, allDates: datesMap };
  }, [completions, today]);

  // Computed metrics
  const todaysHabits = useMemo(
    () =>
      habits.filter(
        (h) =>
          !h.archivedAt &&
          !h.pausedAt &&
          isScheduledOn(h.schedule ?? ALL_DAYS_SCHEDULE, new Date()),
      ),
    [habits],
  );
  const offDayHabits = useMemo(
    () =>
      habits.filter(
        (h) =>
          !h.archivedAt &&
          !h.pausedAt &&
          !isScheduledOn(h.schedule ?? ALL_DAYS_SCHEDULE, new Date()) &&
          (h.schedule ?? ALL_DAYS_SCHEDULE) !== ALL_DAYS_SCHEDULE,
      ),
    [habits],
  );
  const done = todaysHabits.filter(
    (h) => todayMap.has(h.id) || statsMap.get(h.id)?.isCompletedToday,
  ).length;
  const total = todaysHabits.length;

  const streakByHabit = useMemo(() => {
    const out: { [id: number]: { current: number; longest: number } } = {};
    for (const h of habits) {
      const hw = statsMap.get(h.id);
      if (hw) {
        out[h.id] = { current: hw.currentStreak, longest: hw.longestStreak };
      } else {
        const dates = allDates[h.id] ?? [];
        out[h.id] = {
          current: calculateCurrentStreak(
            dates,
            today,
            h.schedule ?? ALL_DAYS_SCHEDULE,
          ),
          longest: calculateLongestStreak(
            dates,
            h.schedule ?? ALL_DAYS_SCHEDULE,
          ),
        };
      }
    }
    return out;
  }, [habits, statsMap, allDates, today]);

  const maxCurrent = useMemo(() => {
    let best: { id: number; streak: number; name: string } | null = null;
    for (const h of habits) {
      const s = streakByHabit[h.id]?.current ?? 0;
      if (!best || s > best.streak) best = { id: h.id, streak: s, name: h.name };
    }
    return best ?? { id: 0, streak: 0, name: "" };
  }, [habits, streakByHabit]);

  // (recordStreak is computed in App.tsx/Sidebar via its own query; leaving
  // this block out avoids a duplicate pass here.)

  // Week summary: done/goal + dots
  const weekInfo = useMemo(() => {
    const weekStart = startOfWeek(new Date(), { weekStartsOn: 0 });
    const todayDate = new Date();
    let weekDone = 0;
    let weekGoal = 0;
    const dots: boolean[] = Array.from({ length: 7 }, () => false);
    for (const h of habits) {
      if (h.archivedAt || h.pausedAt) continue;
      const sch = h.schedule ?? ALL_DAYS_SCHEDULE;
      const dates = allDates[h.id] ?? [];
      const set = new Set(dates);
      for (let i = 0; i < 7; i++) {
        const d = addDays(weekStart, i);
        if (d > todayDate) continue;
        const key = toDateKey(d);
        if (isScheduledOn(sch, d)) {
          weekGoal += 1;
          if (set.has(key)) {
            weekDone += 1;
            dots[i] = true;
          }
        } else if (set.has(key)) {
          dots[i] = true;
        }
      }
    }
    return { weekDone, weekGoal, dots };
  }, [habits, allDates]);

  const percentsByHabit = useMemo(() => {
    const out: { [id: number]: number } = {};
    for (const h of habits) {
      const hw = statsMap.get(h.id);
      if (hw && typeof hw.completionRate30d === "number") {
        out[h.id] = Math.round(
          hw.completionRate30d <= 1 ? hw.completionRate30d * 100 : hw.completionRate30d,
        );
        continue;
      }
      const dates = allDates[h.id] ?? [];
      const sch = h.schedule ?? ALL_DAYS_SCHEDULE;
      // Completion rate on the last 30 scheduled days
      let marked = 0;
      let scheduled = 0;
      const todayDate = new Date();
      for (let i = 0; i < 30; i++) {
        const d = addDays(todayDate, -i);
        if (isScheduledOn(sch, d)) {
          scheduled += 1;
          if (dates.includes(toDateKey(d))) marked += 1;
        }
      }
      out[h.id] = scheduled === 0 ? 0 : Math.round((marked / scheduled) * 100);
    }
    return out;
  }, [habits, statsMap, allDates]);

  // Tags for filters
  const tags = useMemo(() => {
    const set = new Set<string>();
    for (const h of habits) if (h.tag) set.add(h.tag);
    return ["Todos", ...Array.from(set).sort()];
  }, [habits]);

  const filteredHabits = useMemo(() => {
    if (filter === "Todos") return habits;
    return habits.filter((h) => h.tag === filter);
  }, [habits, filter]);

  return (
    <div className="flex flex-col gap-5 md:gap-6">
      <Hero
        userName={userName}
        total={total}
        done={done}
        maxStreak={maxCurrent.streak}
        maxStreakHabit={maxCurrent.name}
        weekDone={weekInfo.weekDone}
        weekGoal={weekInfo.weekGoal}
        weekCompleted={weekInfo.dots}
      />

      {habits.length === 0 ? (
        <EmptyState onCreate={onOpenCreate} />
      ) : (
        <div className="grid grid-cols-1 gap-5 xl:grid-cols-[minmax(0,1.05fr)_minmax(0,1.45fr)] xl:gap-6">
          {/* Left: habit grid */}
          <div className="min-w-0">
            <div className="mb-3.5 flex flex-wrap items-start justify-between gap-3">
              <div className="min-w-0">
                <div className="font-display text-[17px] font-semibold text-ink tracking-tighter">
                  Hábitos de hoje{" "}
                  <span className="font-medium text-ink-mute">
                    ({todaysHabits.length})
                  </span>
                </div>
                <div className="mt-0.5 font-mono text-[10.5px] text-ink-dim">
                  Clique em um card para ver detalhes
                </div>
              </div>
              <div className="flex flex-wrap gap-1.5">
                {tags.slice(0, 4).map((f) => (
                  <button
                    key={f}
                    type="button"
                    onClick={() => setFilter(f)}
                    className={cn(
                      "h-7 rounded-pill border px-3 text-[12px] font-medium transition-colors",
                      filter === f
                        ? "border-border-strong bg-surface-3 text-ink"
                        : "border-border bg-transparent text-ink-dim hover:bg-surface-2 hover:text-ink",
                    )}
                  >
                    {f}
                  </button>
                ))}
              </div>
            </div>
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
              {filteredHabits.map((h) => (
                <HabitGridCard
                  key={h.id}
                  habit={h}
                  done={
                    todayMap.has(h.id) ||
                    Boolean(statsMap.get(h.id)?.isCompletedToday)
                  }
                  streakDays={streakByHabit[h.id]?.current ?? 0}
                  completionPct={percentsByHabit[h.id] ?? 0}
                  entries={(allDates[h.id] ?? []).map((d) => ({
                    date: d,
                    count: 1,
                  }))}
                  selected={selected?.id === h.id}
                  onSelect={() => onSelectHabit(h.id)}
                  onToggle={async (sourceEl) => {
                    await onToggleAny(h.id, new Date(), sourceEl);
                  }}
                />
              ))}
            </div>

            {offDayHabits.length > 0 && (
              <div className="mt-6">
                <div className="mb-2 font-mono text-[10px] uppercase tracking-wider text-ink-mute">
                  Outros dias da semana
                </div>
                <ul className="flex flex-col gap-2">
                  {offDayHabits.map((h) => (
                    <li key={h.id}>
                      <button
                        type="button"
                        onClick={() => onSelectHabit(h.id)}
                        className="flex w-full items-center gap-3 rounded-lg border border-dashed border-border bg-surface-2/50 px-4 py-3 text-left text-[13px] opacity-80 transition-colors hover:opacity-100"
                      >
                        <HabitGlyph emoji={h.emoji} size={16} />
                        <span className="flex-1 truncate text-ink-dim">
                          {h.name}
                        </span>
                        <HIcon
                          name="chevron-right"
                          size={14}
                          color="rgb(var(--text-mute))"
                        />
                      </button>
                    </li>
                  ))}
                </ul>
              </div>
            )}
          </div>

          {/* Right: detail panel */}
          <div className="min-w-0">
            {selected ? (
              <HabitDetail
                habit={selected}
                completions={detailCompletions}
                weekly={detailWeekly}
                retroactiveLimitDays={retroactiveLimitDays}
                onToggleToday={onToggleDetailToday}
                onIncrementToday={onIncrementDetailToday}
                onCellClick={onCellClickDetail}
                onArchive={onArchiveDetail}
                onUnarchive={onUnarchiveDetail}
                onPause={onPauseDetail}
                onResume={onResumeDetail}
                onDelete={onDeleteDetail}
                onEdit={onEditDetail}
              />
            ) : (
              <div className="flex h-60 items-center justify-center rounded-xl border border-dashed border-border bg-surface/30 font-mono text-[11px] text-ink-mute">
                Selecione um hábito para ver detalhes
              </div>
            )}
          </div>
        </div>
      )}
    </div>
  );
}

function EmptyState({ onCreate }: { onCreate: () => void }) {
  return (
    <div className="flex flex-col items-center justify-center rounded-xl border border-dashed border-border bg-surface/30 p-12 text-center">
      <div className="grid h-14 w-14 place-items-center rounded-lg bg-accent-soft ring-1 ring-accent-ring">
        <HIcon name="check" size={24} color="rgb(var(--accent))" strokeWidth={2} />
      </div>
      <h3 className="mt-4 font-display text-[17px] font-semibold tracking-tighter text-ink">
        Comece com um hábito
      </h3>
      <p className="mt-1 max-w-xs text-[13px] leading-[1.5] text-ink-dim">
        Pequenas consistências compõem grandes mudanças. Crie seu primeiro
        hábito e marque hoje.
      </p>
      <Button variant="primary" size="md" className="mt-4" onClick={onCreate}>
        <HIcon name="plus" size={14} strokeWidth={2} />
        Novo hábito
      </Button>
    </div>
  );
}
