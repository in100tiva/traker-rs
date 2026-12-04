import { useEffect, useMemo, useState } from "react";
import { format } from "date-fns";
import { ptBR } from "date-fns/locale";
import { toast } from "sonner";
import type { CompletionRecord, Habit, WeeklyCount } from "@/types/domain";
import { updateHabit } from "@/api/client";
import { useAuthStore } from "@/store/useAuthStore";
import { Button } from "@/components/ui/button";
import { Switch } from "@/components/ui/switch";
import { Label } from "@/components/ui/label";
import { StatCard } from "./StatCard";
import { WeekStrip } from "./WeekStrip";
import { Heatmap } from "./Heatmap";
import { IconTile } from "./IconTile";
import { HIcon } from "./icons/HIcon";
import { HabitInsights } from "./HabitInsights";
import { MonthlyHeatmap } from "./MonthlyHeatmap";
import { useMediaQuery } from "@/hooks/useMediaQuery";
import {
  calculateCurrentStreak,
  calculateLongestStreak,
  calculateWeeklyGoalStreak,
} from "@/lib/streak";
import { checkAndCelebrateMilestone } from "@/lib/milestones";
import { haptics } from "@/lib/haptics";
import { parseDateValue, todayKey, type DateKey } from "@/lib/date";
import {
  ALL_DAYS_SCHEDULE,
  isScheduledOn,
  scheduleLabel,
} from "@/lib/schedule";
import { cn, copyToClipboard, getPublicOrigin } from "@/lib/utils";

interface Props {
  habit: Habit;
  completions: CompletionRecord[];
  weekly: WeeklyCount[];
  retroactiveLimitDays: number;
  onToggleToday: () => void;
  onIncrementToday: (delta: number) => void;
  onCellClick: (date: Date) => void;
  onArchive: () => void;
  onUnarchive: () => void;
  onPause: () => void;
  onResume: () => void;
  onDelete: () => void;
  onEdit: () => void;
}

export function HabitDetail({
  habit,
  completions,
  weekly,
  retroactiveLimitDays,
  onToggleToday,
  onIncrementToday,
  onCellClick,
  onArchive,
  onUnarchive,
  onPause,
  onResume,
  onDelete,
  onEdit,
}: Props) {
  const user = useAuthStore((s) => s.user);
  const [togglingPublic, setTogglingPublic] = useState(false);

  const today = todayKey();
  const completedDates = useMemo(
    () => completions.map((c) => c.date as DateKey),
    [completions],
  );
  const todayEntry = completions.find((c) => c.date === today);
  const doneToday = Boolean(todayEntry);
  const todayCount = todayEntry?.count ?? 0;
  const habitSchedule = habit.schedule ?? ALL_DAYS_SCHEDULE;
  const scheduledToday = isScheduledOn(habitSchedule, new Date());

  const { current, longest, weeklyGoalStreak } = useMemo(
    () => ({
      current: calculateCurrentStreak(completedDates, today, habitSchedule),
      longest: calculateLongestStreak(completedDates, habitSchedule),
      weeklyGoalStreak: calculateWeeklyGoalStreak(
        completedDates,
        habit.targetPerWeek,
        today,
      ),
    }),
    [completedDates, today, habit.targetPerWeek, habitSchedule],
  );

  useEffect(() => {
    checkAndCelebrateMilestone(habit.id, habit.name, current);
  }, [habit.id, habit.name, current]);

  const isMobile = useMediaQuery("(max-width: 767px)");
  const isArchived = Boolean(habit.archivedAt);
  const isPaused = Boolean(habit.pausedAt);

  const badgeMarkdown =
    user?.isPublicProfile && habit.isPublic && user.username && habit.slug
      ? `![Streak](${getPublicOrigin()}/u/${user.username}/habits/${habit.slug}.svg?theme=dark)`
      : null;

  async function handleTogglePublic(checked: boolean) {
    setTogglingPublic(true);
    try {
      await updateHabit(habit.id, { isPublic: checked });
      toast.success(
        checked ? "Badge SVG ativado para este hábito" : "Hábito tornado privado",
      );
    } catch (err) {
      toast.error("Falha ao atualizar visibilidade", {
        description: (err as Error).message,
      });
    } finally {
      setTogglingPublic(false);
    }
  }

  const categoryLabel = habit.tag ?? "Hábito";
  const subLabel =
    habitSchedule === ALL_DAYS_SCHEDULE
      ? habit.targetPerWeek === 7
        ? "Diário"
        : `${habit.targetPerWeek}×/semana`
      : scheduleLabel(habitSchedule);

  const goalText =
    habit.targetPerDay && habit.unit
      ? `${habit.targetPerDay} ${habit.unit} · ${subLabel.toLowerCase()}`
      : habit.targetPerDay
        ? `${habit.targetPerDay} · ${subLabel.toLowerCase()}`
        : subLabel;

  return (
    <div className="flex flex-col gap-5 rounded-xl border border-border bg-surface p-5 md:p-6">
      {isArchived && (
        <div className="flex items-center gap-2 rounded-md border border-dashed border-border bg-surface-2 px-3 py-2 font-mono text-[11px] text-ink-dim">
          <HIcon name="archive" size={14} />
          Arquivado em{" "}
          {format(parseDateValue(habit.archivedAt!), "dd/MM/yyyy", { locale: ptBR })}
        </div>
      )}
      {isPaused && !isArchived && (
        <div className="flex items-center gap-2 rounded-md border border-dashed border-border bg-surface-2 px-3 py-2 font-mono text-[11px] text-ink-dim">
          <HIcon name="pause" size={14} />
          Pausado em {format(parseDateValue(habit.pausedAt!), "dd/MM/yyyy", { locale: ptBR })}
        </div>
      )}
      {!isArchived && !isPaused && !scheduledToday && (
        <div className="rounded-md border border-dashed border-border bg-surface-2 px-3 py-2 font-mono text-[11px] text-ink-dim">
          Hoje não é um dia programado — marcar conta como bônus.
        </div>
      )}

      {/* Header — ícone + título empilham; ações em linha separada */}
      <div className="flex flex-col gap-4">
        <div className="flex min-w-0 items-start gap-3 md:gap-4">
          <IconTile
            emoji={habit.emoji}
            iconName={habit.emoji ? undefined : "check"}
            size={56}
            accent
          />
          <div className="min-w-0 flex-1">
            <div className="flex flex-wrap items-center gap-2">
              <div className="font-mono text-[10px] font-semibold uppercase tracking-wider text-accent">
                {categoryLabel}
              </div>
              <div className="h-[3px] w-[3px] rounded-full bg-ink-mute" />
              <div className="font-mono text-[10px] uppercase tracking-wider text-ink-mute">
                {subLabel}
              </div>
            </div>
            <div className="mt-1 break-words font-display text-[22px] font-bold leading-tight text-ink tracking-tighter sm:text-[24px] lg:text-[28px]">
              {habit.name}
            </div>
            <div className="mt-1 font-mono text-[12px] text-ink-dim">
              {goalText}
            </div>
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          {!isArchived && !isPaused && (
            <Button
              variant={doneToday ? "secondary" : "primary"}
              size="md"
              onClick={() => {
                haptics.tap();
                onToggleToday();
              }}
            >
              <HIcon name="check" size={16} strokeWidth={2.25} />
              {doneToday
                ? `Feito${todayCount > 1 ? ` (${todayCount})` : ""}`
                : habit.isNegative
                  ? "Dia sem"
                  : "Marcar feito"}
            </Button>
          )}
          {doneToday && habit.targetPerDay && !isArchived && !isPaused && (
            <>
              <Button
                variant="ghost"
                size="icon"
                onClick={() => onIncrementToday(-1)}
                aria-label="Diminuir"
              >
                <HIcon name="minus" size={14} />
              </Button>
              <Button
                variant="ghost"
                size="icon"
                onClick={() => onIncrementToday(1)}
                aria-label="Aumentar"
              >
                <HIcon name="plus" size={14} />
              </Button>
            </>
          )}
          {!isArchived && (
            <Button variant="outline" size="md" onClick={onEdit}>
              <HIcon name="settings" size={15} />
              <span className="hidden sm:inline">Editar</span>
            </Button>
          )}
          {!isArchived &&
            (isPaused ? (
              <Button
                variant="outline"
                size="icon"
                onClick={onResume}
                aria-label="Retomar"
              >
                <HIcon name="play" size={14} />
              </Button>
            ) : (
              <Button
                variant="ghost"
                size="icon"
                onClick={onPause}
                aria-label="Pausar"
              >
                <HIcon name="pause" size={14} />
              </Button>
            ))}
          {isArchived ? (
            <Button variant="outline" size="md" onClick={onUnarchive}>
              <HIcon name="archive-restore" size={15} />
              Restaurar
            </Button>
          ) : (
            <Button
              variant="ghost"
              size="icon"
              onClick={onArchive}
              aria-label="Arquivar"
            >
              <HIcon name="archive" size={14} />
            </Button>
          )}
          <Button
            variant="ghost"
            size="icon"
            onClick={onDelete}
            aria-label="Excluir"
          >
            <HIcon name="trash" size={14} />
          </Button>
        </div>
      </div>

      {/* Stats row — 2 colunas em qualquer container, 4 só em telas bem largas */}
      <div className="grid grid-cols-2 gap-2.5 2xl:grid-cols-4">
        <StatCard value={`${current} dias`} label="Sequência atual" />
        <StatCard value={`${longest} dias`} label="Recorde" accent />
        <StatCard
          value={`${todayCount}${habit.targetPerDay ? `/${habit.targetPerDay}` : ""}`}
          label={`${habit.unit ?? "hoje"}`}
        />
        <StatCard value={`${weeklyGoalStreak}s`} label="Meta semanal" />
      </div>

      {/* Week strip */}
      <div className="rounded-md border border-border bg-bg p-4">
        <div className="mb-3 font-mono text-[10px] uppercase tracking-wider text-ink-mute">
          Esta semana
        </div>
        <WeekStrip
          completedDates={completedDates}
          schedule={habitSchedule}
          size={34}
        />
      </div>

      {/* Insights */}
      <HabitInsights
        completions={completions}
        weekly={weekly}
        targetPerWeek={habit.targetPerWeek}
        color="rgb(var(--accent))"
      />

      {/* Badge SVG público */}
      {!isArchived && (
        <div className="rounded-md border border-border bg-bg p-3.5">
          <div className="flex items-center justify-between gap-3">
            <div className="min-w-0">
              <Label
                htmlFor={`habit-public-${habit.id}`}
                className="flex items-center gap-1.5 text-[13px] font-medium text-ink"
              >
                <HIcon name="globe" size={14} className="text-accent" />
                Hábito público (SVG)
              </Label>
              <p className="mt-0.5 text-[11px] text-ink-dim">
                {user?.isPublicProfile && user.username
                  ? "Exibe badge de streak para incorporar em README."
                  : "Ative seu perfil público e defina um usuário no Perfil para liberar a URL."}
              </p>
            </div>
            <Switch
              id={`habit-public-${habit.id}`}
              checked={Boolean(habit.isPublic)}
              disabled={togglingPublic}
              onCheckedChange={handleTogglePublic}
            />
          </div>

          {badgeMarkdown && (
            <div className="mt-3 flex items-center gap-2 rounded-sm border border-border bg-surface p-2">
              <code className="min-w-0 flex-1 truncate font-mono text-[11px] text-ink-dim">
                {badgeMarkdown}
              </code>
              <Button
                type="button"
                variant="secondary"
                size="sm"
                onClick={async () => {
                  const ok = await copyToClipboard(badgeMarkdown);
                  if (ok) toast.success("Markdown do badge copiado");
                  else toast.error("Não foi possível copiar");
                }}
              >
                <HIcon name="copy" size={13} />
                Copiar Markdown
              </Button>
            </div>
          )}
        </div>
      )}

      {/* Full heatmap */}
      <div>
        <div className="mb-3 flex items-center justify-between">
          <div>
            <div className="font-display text-[15px] font-semibold text-ink">
              Consistência
            </div>
            <div className="mt-0.5 font-mono text-[10.5px] text-ink-dim">
              Clique num dia para adicionar nota ou marcar
            </div>
          </div>
        </div>
        <div
          className={cn(
            "rounded-md border border-border bg-bg p-4",
            isMobile && "p-3",
          )}
        >
          {isMobile ? (
            <MonthlyHeatmap
              entries={completions}
              color="rgb(var(--accent))"
              onCellClick={onCellClick}
              retroactiveLimitDays={retroactiveLimitDays}
            />
          ) : (
            <Heatmap
              entries={completions}
              onCellClick={onCellClick}
              retroactiveLimitDays={retroactiveLimitDays}
            />
          )}
        </div>
      </div>
    </div>
  );
}
