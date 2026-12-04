import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { HabitForm, type HabitFormInput } from "@/components/HabitForm";
import { HabitCreatorBJFogg } from "@/components/HabitCreatorBJFogg";
import { ExportImport } from "@/components/ExportImport";
import { Reminders } from "@/components/Reminders";
import { TodayView } from "@/components/TodayView";
import { OnboardingFlow } from "@/components/OnboardingFlow";
import { XpBurstHost, fireXpBurst } from "@/components/XpBurst";
import { LevelBadge } from "@/components/LevelBadge";
import { RecoveryDialog } from "@/components/RecoveryDialog";
import { InAppBanner, type BannerTone } from "@/components/InAppBanner";
import { IdentityProfileDialog } from "@/components/IdentityProfileDialog";
import { CommunityFeed } from "@/components/CommunityFeed";
import { AdminDashboard } from "@/components/AdminDashboard";
import { HabitsManagementView } from "@/components/HabitsManagementView";
import { AnalyticsView } from "@/components/AnalyticsView";
import { CalendarView } from "@/components/CalendarView";
import { AchievementsView } from "@/components/AchievementsView";
import { AuthView } from "@/components/AuthView";
import {
  ShortcutsHelp,
  ShortcutsHelpButton,
} from "@/components/ShortcutsHelp";
import { DayNoteDialog } from "@/components/DayNoteDialog";
import { CommandPalette } from "@/components/CommandPalette";
import { Sidebar } from "@/components/Sidebar";
import { Topbar } from "@/components/Topbar";
import { BottomNav } from "@/components/BottomNav";
import { HabitGridLoader } from "@/components/HabitGridLoader";
import { Button } from "@/components/ui/button";
import { useDb } from "@/hooks/useDb";
import { useHabits } from "@/hooks/useHabits";
import { useCompletions } from "@/hooks/useCompletions";
import { useSettings } from "@/hooks/useSettings";
import { useDashboard } from "@/hooks/useDashboard";
import { useHotkeys } from "@/hooks/useHotkeys";
import { useMediaQuery } from "@/hooks/useMediaQuery";
import { useUIStore } from "@/store/useUIStore";
import { fromDateKey, toDateKey, todayKey, type DateKey } from "@/lib/date";
import {
  createFreeze,
  logout,
  recordEvent,
  toggleCompletion,
} from "@/api/client";
import { Capacitor } from "@capacitor/core";
import { App as CapApp } from "@capacitor/app";
import { haptics } from "@/lib/haptics";
import { bootstrap, trackActivationOnFirstCheck } from "@/lib/bootstrap";
import { ALL_DAYS_SCHEDULE, isScheduledOn } from "@/lib/schedule";
import { calculateCurrentStreak } from "@/lib/streak";
import { maybeDrop, type DropContext } from "@/lib/random-rewards";
import { reEngagementCopyFor } from "@/lib/notifications-engine";
import { FREE_TIER_QUOTA } from "@/lib/streak-freeze";
import { celebrateMilestone } from "@/lib/milestones";
import { cn } from "@/lib/utils";
import { toast } from "sonner";
import type { Habit, ToggleResult } from "@/types/domain";

export default function App() {
  const {
    ready: authReady,
    user,
    allowRegistration,
    error: authError,
    retry: retryAuth,
  } = useDb();
  const [showLoader, setShowLoader] = useState(true);

  useEffect(() => {
    if (authError) setShowLoader(false);
  }, [authError]);

  const { settings, update: updateSettings, loaded: settingsLoaded } =
    useSettings();

  const {
    activeView,
    selectedHabitId,
    setSelectedHabit,
    isCreateOpen,
    openCreate,
    closeCreate,
    showArchived,
    toggleShowArchived,
    editingHabit,
    setEditing,
    shortcutsOpen,
    setShortcutsOpen,
    sidebarOpen,
    setSidebarOpen,
    toggleSidebar,
    setView,
  } = useUIStore();

  const isMobile = useMediaQuery("(max-width: 759px)");
  const isTablet = useMediaQuery("(min-width: 760px) and (max-width: 1099px)");

  const [commandOpen, setCommandOpen] = useState(false);
  const [bjFoggOpen, setBjFoggOpen] = useState(false);
  const [profileOpen, setProfileOpen] = useState(false);
  const [communityOpen, setCommunityOpen] = useState(false);
  const [adminOpen, setAdminOpen] = useState(false);
  const [recovery, setRecovery] = useState<{
    habit: Habit;
    brokenStreak: number;
  } | null>(null);
  const [reEngageBanner, setReEngageBanner] = useState<{
    tone: BannerTone;
    title: string;
    body: string;
  } | null>(null);

  const {
    habits,
    loading,
    create,
    update,
    archive,
    unarchive,
    pause,
    resume,
    remove,
    hardDelete,
    reorder,
  } = useHabits({ includeArchived: true, includePaused: true });

  const { dashboard } = useDashboard();

  const visibleHabits = useMemo(
    () => (showArchived ? habits : habits.filter((h) => !h.archivedAt)),
    [habits, showArchived],
  );

  const activeHabits = useMemo(
    () => habits.filter((h) => !h.archivedAt),
    [habits],
  );

  const selected = habits.find((h) => h.id === selectedHabitId) ?? null;

  useEffect(() => {
    const firstActive = habits.find((h) => !h.archivedAt);
    if (selectedHabitId === null && firstActive) {
      setSelectedHabit(firstActive.id);
    }
    if (
      selectedHabitId !== null &&
      !habits.some((h) => h.id === selectedHabitId)
    ) {
      setSelectedHabit(firstActive?.id ?? null);
    }
  }, [habits, selectedHabitId, setSelectedHabit]);

  const { completions, weekly, increment, updateNote } = useCompletions(
    selected?.id ?? null,
  );

  const [noteDate, setNoteDate] = useState<DateKey | null>(null);
  const noteEntry = useMemo(
    () => (noteDate ? completions.find((c) => c.date === noteDate) : null),
    [noteDate, completions],
  );

  const dashboardCompletions = dashboard?.completions ?? [];
  const dashboardHabits = dashboard?.habits ?? [];
  const pendingToday = dashboard?.pendingToday?.pending ?? 0;
  const heroXpTotal = dashboard?.xpTotal ?? 0;
  const freezeRemaining = dashboard
    ? Math.max(0, dashboard.freezeQuota - dashboard.freezesUsedThisMonth)
    : FREE_TIER_QUOTA;

  const heroStreak = useMemo(() => {
    let maxCurrent = 0;
    let maxRecord = 0;
    for (const h of dashboardHabits) {
      if (h.archivedAt) continue;
      if (h.currentStreak > maxCurrent) maxCurrent = h.currentStreak;
      if (h.longestStreak > maxRecord) maxRecord = h.longestStreak;
    }
    return { current: maxCurrent, record: maxRecord };
  }, [dashboardHabits]);

  // Botão voltar do Android: fecha overlays/diálogos na ordem, volta para a
  // view "Hoje" e, só então, minimiza o app (comportamento nativo esperado).
  const backHandlerRef = useRef<() => boolean>(() => false);
  backHandlerRef.current = () => {
    if (commandOpen) {
      setCommandOpen(false);
      return true;
    }
    if (shortcutsOpen) {
      setShortcutsOpen(false);
      return true;
    }
    if (bjFoggOpen) {
      setBjFoggOpen(false);
      return true;
    }
    if (profileOpen) {
      setProfileOpen(false);
      return true;
    }
    if (communityOpen) {
      setCommunityOpen(false);
      return true;
    }
    if (adminOpen) {
      setAdminOpen(false);
      return true;
    }
    if (recovery) {
      setRecovery(null);
      return true;
    }
    if (noteDate) {
      setNoteDate(null);
      return true;
    }
    if (editingHabit) {
      setEditing(null);
      return true;
    }
    if (isCreateOpen) {
      closeCreate();
      return true;
    }
    if (sidebarOpen) {
      setSidebarOpen(false);
      return true;
    }
    if (activeView !== "today") {
      setView("today");
      return true;
    }
    return false;
  };
  useEffect(() => {
    if (!Capacitor.isNativePlatform()) return;
    const sub = CapApp.addListener("backButton", () => {
      if (!backHandlerRef.current()) {
        CapApp.minimizeApp().catch(() => {});
      }
    });
    return () => {
      sub.then((h) => h.remove()).catch(() => {});
    };
  }, []);

  // Bootstrap lifecycle events once per logged-in user
  const bootstrappedUserIdRef = useRef<number | null>(null);
  useEffect(() => {
    if (!user) {
      bootstrappedUserIdRef.current = null;
      return;
    }
    if (bootstrappedUserIdRef.current === user.id || !dashboard) return;
    bootstrappedUserIdRef.current = user.id;

    let cancelled = false;
    bootstrap(dashboard.settings)
      .then(({ daysAway }) => {
        if (cancelled) return;
        const copy = reEngagementCopyFor(daysAway);
        if (copy) {
          setReEngageBanner({
            tone: copy.tone,
            title: copy.title,
            body: copy.body,
          });
        }
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [user, dashboard]);

  // Detect recently-broken streak when dashboard loads
  useEffect(() => {
    if (!user || !dashboard || habits.length === 0) return;

    const todayD = new Date();
    const yesterday = new Date(todayD);
    yesterday.setDate(yesterday.getDate() - 1);
    const yKey = toDateKey(yesterday);
    const tKey = toDateKey(todayD);

    const lastShown = window.localStorage.getItem("traker.recovery.shownAt");
    if (lastShown === tKey) return;

    const datesByHabit = new Map<number, DateKey[]>();
    for (const c of dashboard.completions) {
      if (c.count <= 0) continue;
      if (!datesByHabit.has(c.habitId)) datesByHabit.set(c.habitId, []);
      datesByHabit.get(c.habitId)!.push(c.date);
    }

    const frozenYesterday = new Set(
      (dashboard.freezes ?? [])
        .filter((f) => f.usedAt.slice(0, 10) === yKey && f.habitId !== null)
        .map((f) => f.habitId as number),
    );

    const before = new Date(yesterday);
    before.setDate(before.getDate() - 1);
    const beforeKey = toDateKey(before);

    let candidate: { habit: Habit; brokenStreak: number } | null = null;
    for (const h of habits) {
      if (h.archivedAt || h.pausedAt) continue;
      if (frozenYesterday.has(h.id)) continue;
      const sch = h.schedule ?? ALL_DAYS_SCHEDULE;
      if (!isScheduledOn(sch, yesterday)) continue;
      const dates = datesByHabit.get(h.id) ?? [];
      if (dates.includes(yKey) || dates.includes(tKey)) continue;
      const broken = calculateCurrentStreak(dates, beforeKey, sch);
      if (broken >= 3 && (!candidate || broken > candidate.brokenStreak)) {
        candidate = { habit: h, brokenStreak: broken };
      }
    }

    if (candidate) {
      window.localStorage.setItem("traker.recovery.shownAt", tKey);
      setRecovery(candidate);
    }
  }, [user, dashboard, habits]);

  const handleToggleFeedback = useCallback(
    async (
      habit: Habit,
      result: ToggleResult,
      sourceEl?: Element | null,
    ) => {
      if (!result.completed) return;

      const xpShown = result.xpDelta > 0 ? result.xpDelta : 10;
      fireXpBurst(xpShown, sourceEl);
      haptics.tap();

      if (result.newlyReachedMilestone) {
        celebrateMilestone(result.newlyReachedMilestone, habit.name);
      }

      const recentEvents = dashboard?.recentEvents ?? [];
      const hadCheckBefore = recentEvents.some((e) => e.type === "habit_check");
      if (!hadCheckBefore) {
        void trackActivationOnFirstCheck().catch(() => {});
      }

      const lastDropEvent = recentEvents.find((e) => e.type === "drop_grant");
      const lastDropMs = lastDropEvent
        ? new Date(lastDropEvent.createdAt).getTime()
        : 0;
      const checksSinceLastDrop = recentEvents.filter(
        (e) =>
          e.type === "habit_check" &&
          new Date(e.createdAt).getTime() > lastDropMs,
      ).length;
      const dropCtx: DropContext = {
        checksSinceLastDrop,
        hoursSinceLastDrop: lastDropEvent
          ? (Date.now() - lastDropMs) / 3_600_000
          : 9999,
      };
      const drop = maybeDrop(dropCtx);
      if (drop) {
        await recordEvent({
          type: "drop_grant",
          payload: {
            rarity: drop.rarity,
            dropId: drop.id,
            bonusXp: drop.bonusXp,
          },
        }).catch(() => {});
        toast.success(`${drop.emoji} ${drop.message}`, {
          description: `+${drop.bonusXp} XP bônus`,
          duration: 5000,
        });
        fireXpBurst(drop.bonusXp);
      }
    },
    [dashboard],
  );

  const handleToggleAny = useCallback(
    async (habitId: number, date: Date, sourceEl?: Element | null) => {
      const habit = habits.find((h) => h.id === habitId);
      if (!habit) return;
      try {
        const res = await toggleCompletion(habitId, toDateKey(date));
        await handleToggleFeedback(habit, res, sourceEl);
      } catch (err) {
        toast.error("Falha ao atualizar marcação", {
          description: (err as Error).message,
        });
      }
    },
    [habits, handleToggleFeedback],
  );

  const handleCreate = useCallback(
    async (input: HabitFormInput) => create(input),
    [create],
  );

  const handleUpdate = useCallback(
    async (id: number, patch: HabitFormInput) => update(id, patch),
    [update],
  );

  const handleLogout = useCallback(async () => {
    setProfileOpen(false);
    setCommunityOpen(false);
    setAdminOpen(false);
    setCommandOpen(false);
    setReEngageBanner(null);
    setRecovery(null);
    await logout();
  }, []);

  const handleCellClick = useCallback((date: Date) => {
    setNoteDate(toDateKey(date));
  }, []);

  const existingTags = useMemo(() => {
    const set = new Set<string>();
    for (const h of habits) if (h.tag) set.add(h.tag);
    return Array.from(set).sort();
  }, [habits]);

  useHotkeys(
    useMemo(
      () => [
        {
          key: "n",
          description: "Novo",
          handler: () => {
            if (user) openCreate();
          },
        },
        {
          key: "t",
          description: "Hoje",
          handler: () => {
            if (user) setView("today");
          },
        },
        {
          key: "h",
          description: "Hábitos",
          handler: () => {
            if (user) setView("habits");
          },
        },
        {
          key: "a",
          description: "Análise",
          handler: () => {
            if (user) setView("stats");
          },
        },
        {
          key: "c",
          description: "Calendário",
          handler: () => {
            if (user) setView("calendar");
          },
        },
        {
          key: "?",
          shift: true,
          description: "Atalhos",
          handler: () => {
            if (user) setShortcutsOpen(!shortcutsOpen);
          },
        },
        {
          key: "A",
          shift: true,
          ctrl: true,
          description: "Painel admin",
          handler: () => {
            if (user) setAdminOpen((o) => !o);
          },
        },
        {
          key: "A",
          shift: true,
          meta: true,
          description: "Painel admin",
          handler: () => {
            if (user) setAdminOpen((o) => !o);
          },
        },
        {
          key: " ",
          description: "Marcar hoje",
          handler: () => {
            if (user && selected && activeView === "today") {
              haptics.tap();
              void handleToggleAny(selected.id, new Date());
            }
          },
        },
        {
          key: "j",
          description: "Próximo hábito",
          handler: () => {
            if (!user || activeHabits.length === 0) return;
            const idx =
              selectedHabitId !== null
                ? activeHabits.findIndex((h) => h.id === selectedHabitId)
                : -1;
            const next = activeHabits[(idx + 1) % activeHabits.length];
            setSelectedHabit(next.id);
          },
        },
        {
          key: "k",
          description: "Hábito anterior",
          handler: () => {
            if (!user || activeHabits.length === 0) return;
            const idx =
              selectedHabitId !== null
                ? activeHabits.findIndex((h) => h.id === selectedHabitId)
                : 0;
            const prev =
              activeHabits[
                (idx - 1 + activeHabits.length) % activeHabits.length
              ];
            setSelectedHabit(prev.id);
          },
        },
      ],
      [
        user,
        openCreate,
        setView,
        setShortcutsOpen,
        shortcutsOpen,
        selected,
        handleToggleAny,
        activeHabits,
        selectedHabitId,
        setSelectedHabit,
        activeView,
      ],
    ),
  );

  const showOnboarding =
    Boolean(user) &&
    settingsLoaded &&
    !loading &&
    !settings.onboardingDone &&
    habits.length === 0;

  const exportImportRef = useRef<{
    triggerExport: () => void;
    triggerImport: () => void;
  } | null>(null);

  const topbarActions = (
    <>
      <button
        type="button"
        onClick={() => setProfileOpen(true)}
        className="rounded-pill outline-none transition-transform hover:scale-105 focus-visible:ring-2 focus-visible:ring-accent"
        aria-label="Abrir perfil"
      >
        <LevelBadge totalXp={heroXpTotal} compact className="mr-1" />
      </button>
      <Reminders pendingCount={pendingToday} />
      <ExportImport disabled={!user} ref={exportImportRef} />
      {!isMobile && (
        <ShortcutsHelpButton onOpen={() => setShortcutsOpen(true)} />
      )}
    </>
  );

  const loaderOverlay = showLoader ? (
    <HabitGridLoader
      ready={authReady}
      onFinished={() => setShowLoader(false)}
    />
  ) : null;

  if (authReady && authError && !user) {
    return (
      <>
        <div className="flex min-h-screen w-full items-center justify-center bg-bg px-4 text-ink">
          <div className="w-full max-w-sm rounded-xl border border-border bg-surface p-6 text-center">
            <h1 className="font-display text-lg font-bold tracking-tight">
              Sem conexão com o servidor
            </h1>
            <p className="mt-2 text-sm text-ink-dim">{authError.message}</p>
            <Button
              variant="primary"
              size="md"
              className="mt-4 w-full"
              onClick={retryAuth}
            >
              Tentar novamente
            </Button>
          </div>
        </div>
        {loaderOverlay}
      </>
    );
  }

  if (authReady && !user) {
    return (
      <>
        <AuthView allowRegistration={allowRegistration} />
        {loaderOverlay}
      </>
    );
  }

  return (
    <>
      <div className="flex min-h-screen w-full bg-bg text-ink">
        {/* Sidebar — visible desktop/tablet, drawer mobile */}
        {!isMobile && (
          <Sidebar
            habits={activeHabits}
            loading={loading}
            onReorder={reorder}
            currentStreak={heroStreak.current}
            recordStreak={heroStreak.record}
            collapsed={isTablet}
            user={user}
            onOpenProfile={() => setProfileOpen(true)}
            onLogout={handleLogout}
          />
        )}
        {isMobile && sidebarOpen && (
          <>
            <div
              className="fixed inset-0 z-30 bg-black/60 backdrop-blur-sm"
              onClick={() => setSidebarOpen(false)}
            />
            <div
              className="fixed inset-y-0 left-0 z-40"
              style={{ paddingTop: "env(safe-area-inset-top, 0px)" }}
            >
              <Sidebar
                habits={activeHabits}
                loading={loading}
                onReorder={reorder}
                currentStreak={heroStreak.current}
                recordStreak={heroStreak.record}
                user={user}
                onOpenProfile={() => {
                  setSidebarOpen(false);
                  setProfileOpen(true);
                }}
                onLogout={handleLogout}
              />
            </div>
          </>
        )}

        <main
          className={cn(
            "flex min-w-0 flex-1 flex-col",
            isMobile && "pb-[92px]",
          )}
        >
          <Topbar
            onOpenCreate={openCreate}
            showSidebarToggle={isMobile}
            onToggleSidebar={toggleSidebar}
            actions={topbarActions}
          />

          <section className="flex-1">
            <div className="mx-auto flex w-full max-w-[1320px] flex-col gap-4 px-4 py-5 md:px-6 md:py-6 lg:px-7">
              {reEngageBanner && (
                <InAppBanner
                  tone={reEngageBanner.tone}
                  title={reEngageBanner.title}
                  body={reEngageBanner.body}
                  ctaLabel="Marcar algo agora"
                  onCta={() => {
                    setView("today");
                    setReEngageBanner(null);
                  }}
                  onDismiss={() => setReEngageBanner(null)}
                  dismissKey="traker.banner.reengage"
                />
              )}
              {activeView === "today" && (
                <TodayView
                  userName={user?.name}
                  habits={visibleHabits}
                  habitsWithStats={dashboardHabits}
                  completions={dashboardCompletions}
                  selected={selected}
                  detailCompletions={completions}
                  detailWeekly={weekly}
                  retroactiveLimitDays={settings.retroactiveLimitDays}
                  onSelectHabit={(id) => setSelectedHabit(id)}
                  onToggleAny={handleToggleAny}
                  onToggleDetailToday={() =>
                    selected && void handleToggleAny(selected.id, new Date())
                  }
                  onIncrementDetailToday={async (d) => {
                    if (!selected) return;
                    const res = await increment(new Date(), d);
                    if (res) await handleToggleFeedback(selected, res);
                  }}
                  onEditDetail={() => selected && setEditing(selected)}
                  onArchiveDetail={() =>
                    selected && archive(selected.id, selected.name)
                  }
                  onUnarchiveDetail={() => selected && unarchive(selected.id)}
                  onPauseDetail={() => selected && pause(selected.id)}
                  onResumeDetail={() => selected && resume(selected.id)}
                  onDeleteDetail={() =>
                    selected && remove(selected.id, selected.name)
                  }
                  onCellClickDetail={handleCellClick}
                  onOpenCreate={openCreate}
                />
              )}

              {activeView === "habits" && (
                <HabitsManagementView
                  habits={habits}
                  onOpenCreate={openCreate}
                  onEdit={(h) => setEditing(h)}
                  onArchive={archive}
                  onUnarchive={unarchive}
                  onPause={pause}
                  onResume={resume}
                  onDelete={async (id) => {
                    await hardDelete(id);
                  }}
                  onSelect={(id) => {
                    setSelectedHabit(id);
                    setView("today");
                  }}
                />
              )}

              {activeView === "stats" && (
                <AnalyticsView
                  habits={activeHabits}
                  habitsWithStats={dashboardHabits}
                  completions={dashboardCompletions}
                />
              )}

              {activeView === "calendar" && (
                <CalendarView habits={activeHabits} />
              )}

              {activeView === "achievements" && (
                <AchievementsView
                  habits={activeHabits}
                  habitsWithStats={dashboardHabits}
                  completions={dashboardCompletions}
                />
              )}
            </div>
          </section>
        </main>

        {isMobile && <BottomNav />}

        <HabitForm
          onCreate={handleCreate}
          onUpdate={handleUpdate}
          editing={editingHabit}
          existingTags={existingTags}
          onCreated={(id) => {
            setSelectedHabit(id);
            setView("today");
          }}
          onCloseEdit={() => setEditing(null)}
        />

        <ShortcutsHelp open={shortcutsOpen} onOpenChange={setShortcutsOpen} />

        <DayNoteDialog
          open={noteDate !== null}
          onOpenChange={(open) => !open && setNoteDate(null)}
          date={noteDate}
          initialNote={noteEntry?.note ?? null}
          habitName={selected?.name ?? ""}
          done={Boolean(noteEntry && noteEntry.count > 0)}
          onSave={(note) =>
            noteDate && updateNote(fromDateKey(noteDate), note)
          }
          onToggleDone={() => {
            if (noteDate && selected) {
              void handleToggleAny(selected.id, fromDateKey(noteDate));
            }
          }}
        />

        <CommandPalette
          open={commandOpen}
          onOpenChange={setCommandOpen}
          habits={habits}
          theme={settings.theme}
          showArchived={showArchived}
          onOpenCreate={openCreate}
          onOpenShortcuts={() => setShortcutsOpen(true)}
          onToggleTheme={() =>
            void updateSettings({
              theme: settings.theme === "dark" ? "light" : "dark",
            })
          }
          onToggleArchivedView={toggleShowArchived}
          onSelectHabit={(id) => {
            setSelectedHabit(id);
            setView("today");
          }}
          onArchive={archive}
          onUnarchive={unarchive}
          onPause={pause}
          onResume={resume}
          onExport={() => exportImportRef.current?.triggerExport()}
          onImport={() => exportImportRef.current?.triggerImport()}
          onGoToday={() => setView("today")}
          onOpenCommunity={() => setCommunityOpen(true)}
          onOpenAdmin={() => setAdminOpen(true)}
          onOpenProfile={() => setProfileOpen(true)}
          onOpenBjFogg={() => setBjFoggOpen(true)}
          onLogout={handleLogout}
        />

        <HabitCreatorBJFogg
          open={bjFoggOpen}
          onOpenChange={setBjFoggOpen}
          anchorOptions={activeHabits.map((h) => ({
            id: h.id,
            name: h.name,
            emoji: h.emoji,
          }))}
          onCreate={async (input) => {
            const created = await create(input);
            if (!created) return;
            await recordEvent({
              type: "habit_create",
              payload: { method: "bj_fogg", triggerType: input.triggerType },
            }).catch(() => {});
            toast.success("Hábito guiado criado", {
              description: "Gatilho + ação mínima + recompensa pronta.",
            });
          }}
        />

        {showOnboarding && (
          <OnboardingFlow
            open={showOnboarding}
            onSkip={async () => {
              await updateSettings({ onboardingDone: true });
              await recordEvent({ type: "onboarding_skipped" }).catch(() => {});
            }}
            onComplete={async ({ name, declaredGoal, habit }) => {
              const created = await create(habit);
              await updateSettings({ onboardingDone: true });
              await recordEvent({
                type: "onboarding_completed",
                payload: { declaredGoal },
              }).catch(() => {});
              if (created) {
                const res = await toggleCompletion(created.id, todayKey()).catch(
                  () => null,
                );
                if (res?.completed) {
                  fireXpBurst(res.xpDelta > 0 ? res.xpDelta : 10);
                }
              }
              toast.success(`Bem-vindo, ${name}! Primeiro passo registrado.`);
            }}
          />
        )}

        {recovery && (
          <RecoveryDialog
            open
            habit={recovery.habit}
            brokenStreak={recovery.brokenStreak}
            freezesRemaining={freezeRemaining}
            onClose={() => setRecovery(null)}
            onResetWithoutGuilt={() => {
              setRecovery(null);
              toast("Recomeço sem culpa", {
                description: "Marca hoje pra começar uma nova sequência.",
              });
            }}
            onUseFreeze={async () => {
              const y = new Date();
              y.setDate(y.getDate() - 1);
              try {
                await createFreeze({
                  habitId: recovery.habit.id,
                  date: toDateKey(y),
                  reason: "streak_break",
                });
                await recordEvent({
                  type: "freeze_used",
                  payload: {
                    habitId: recovery.habit.id,
                    brokenStreak: recovery.brokenStreak,
                  },
                }).catch(() => {});
                setRecovery(null);
                toast.success("Sequência protegida 💜", {
                  description: `${recovery.habit.name} segue intacto.`,
                });
              } catch (err) {
                toast.error("Falha ao aplicar proteção", {
                  description: (err as Error).message,
                });
              }
            }}
          />
        )}

        <IdentityProfileDialog
          open={profileOpen}
          onOpenChange={setProfileOpen}
          user={user}
          habits={activeHabits}
          habitsWithStats={dashboardHabits}
          totalXp={heroXpTotal}
          recentXp={dashboard?.recentXp}
          settings={settings}
          onUpdateSettings={updateSettings}
          onLogout={handleLogout}
        />

        <CommunityFeed
          open={communityOpen}
          onOpenChange={setCommunityOpen}
          habits={activeHabits}
        />

        <AdminDashboard open={adminOpen} onOpenChange={setAdminOpen} />

        <XpBurstHost />
      </div>
      {loaderOverlay}
    </>
  );
}
