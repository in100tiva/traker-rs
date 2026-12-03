import { useEffect, useMemo, useState } from "react";
import { motion } from "framer-motion";
import CountUp from "react-countup";
import { toast } from "sonner";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Switch } from "@/components/ui/switch";
import { HIcon } from "./icons/HIcon";
import { LevelAvatar } from "./LevelAvatar";
import { cn } from "@/lib/utils";
import {
  LEVEL_THRESHOLDS,
  avatarForLevel,
  levelFromXp,
  nextAvatarTier,
  nextTitleForLevel,
  titleForLevel,
} from "@/lib/gamification";
import type { Habit, HabitWithStats, User, XpLog } from "@/types/domain";
import { getGamification, updateProfile } from "@/api/client";
import { getUserTimezone } from "@/lib/timezone";

/**
 * IdentityProfileDialog — reinforces who the user is becoming, not just
 * what they do. Avatar evolves with level, identity title is shown big,
 * and the user sees a "you 30 days ago vs you today" visual contrast.
 *
 * Opens via click on the LevelBadge in the topbar or user tile in sidebar.
 */

interface Props {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  user: User | null;
  habits: Habit[];
  habitsWithStats?: HabitWithStats[];
  totalXp: number;
  recentXp?: XpLog[];
  onLogout?: () => void;
}

interface HabitStreak {
  habit: Habit;
  current: number;
  longest: number;
}

interface DropEntry {
  id: number;
  amount: number;
  createdAt: Date | string;
  rarity: "common" | "rare" | "epic" | "unknown";
}

const DROP_AVATAR: Record<DropEntry["rarity"], string> = {
  common: "✨",
  rare: "💎",
  epic: "👑",
  unknown: "🎁",
};

const DROP_LABEL: Record<DropEntry["rarity"], string> = {
  common: "Drop comum",
  rare: "Drop raro",
  epic: "Drop épico",
  unknown: "Drop",
};

export function IdentityProfileDialog({
  open,
  onOpenChange,
  user,
  habits,
  habitsWithStats,
  totalXp,
  recentXp,
  onLogout,
}: Props) {
  const info = levelFromXp(totalXp);
  const avatar = avatarForLevel(info.level);
  const title = titleForLevel(info.level);

  const [drops, setDrops] = useState<DropEntry[]>([]);
  const [name, setName] = useState(user?.name ?? "");
  const [username, setUsername] = useState(user?.username ?? "");
  const [isPublicProfile, setIsPublicProfile] = useState(
    Boolean(user?.isPublicProfile),
  );
  const [savingProfile, setSavingProfile] = useState(false);

  useEffect(() => {
    if (!open) return;
    setName(user?.name ?? "");
    setUsername(user?.username ?? "");
    setIsPublicProfile(Boolean(user?.isPublicProfile));
  }, [open, user]);

  const streaks = useMemo<HabitStreak[]>(() => {
    const active = habits.filter((x) => !x.archivedAt);
    const statsMap = new Map<number, HabitWithStats>();
    for (const hw of habitsWithStats ?? []) statsMap.set(hw.id, hw);
    return active.map((h) => {
      const hw = statsMap.get(h.id);
      return {
        habit: h,
        current: hw?.currentStreak ?? 0,
        longest: hw?.longestStreak ?? 0,
      };
    });
  }, [habits, habitsWithStats]);

  // Load drop history (variable rewards) when dialog opens
  useEffect(() => {
    if (!open) return;
    const mapDrops = (rows: XpLog[]): DropEntry[] =>
      rows
        .filter((r) => r.kind === "drop")
        .map<DropEntry>((r) => {
          const p = r.payload as { rarity?: string } | null;
          const rarity =
            p?.rarity === "common" || p?.rarity === "rare" || p?.rarity === "epic"
              ? p.rarity
              : "unknown";
          return {
            id: r.id,
            amount: r.amount,
            createdAt: r.createdAt,
            rarity,
          };
        });

    if (recentXp && recentXp.length > 0) {
      setDrops(mapDrops(recentXp));
      return;
    }

    let cancelled = false;
    getGamification()
      .then((res) => {
        if (!cancelled) setDrops(mapDrops(res.recentXp ?? []));
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [open, recentXp]);

  async function handleSaveProfile(e: React.FormEvent) {
    e.preventDefault();
    if (!name.trim()) return;
    setSavingProfile(true);
    try {
      await updateProfile({
        name: name.trim(),
        username: username.trim() || null,
        timezone: user?.timezone || getUserTimezone(),
        isPublicProfile,
      });
      toast.success("Perfil atualizado");
    } catch (err) {
      toast.error("Falha ao atualizar perfil", {
        description: (err as Error).message,
      });
    } finally {
      setSavingProfile(false);
    }
  }

  // Pick the best streak for the identity sentence
  const champion = useMemo(() => {
    if (streaks.length === 0) return null;
    let best = streaks[0];
    for (const s of streaks) {
      if (s.current > best.current) best = s;
    }
    return best;
  }, [streaks]);

  // Next tier — preview of what you're working toward.
  const nextTier = useMemo(() => nextAvatarTier(info.level), [info.level]);
  const nextTitle = useMemo(
    () => nextTitleForLevel(info.level),
    [info.level],
  );
  // XP gap from current total to the floor of the next tier (not next level).
  const xpToNextTier = useMemo(() => {
    if (!nextTier) return 0;
    const tierFloorXp = LEVEL_THRESHOLDS[nextTier.minLevel - 1] ?? 0;
    return Math.max(0, tierFloorXp - totalXp);
  }, [nextTier, totalXp]);

  const totalChecks = useMemo(
    () => streaks.reduce((s, x) => s + (x.longest > 0 ? x.longest : 0), 0),
    [streaks],
  );

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="sm:max-w-md">
        <DialogHeader>
          <DialogTitle className="sr-only">Seu perfil</DialogTitle>
          <DialogDescription className="sr-only">
            Identidade e progresso
          </DialogDescription>
        </DialogHeader>

        {/* Hero avatar */}
        <div className="flex flex-col items-center text-center">
          <motion.div
            initial={{ scale: 0.7, opacity: 0 }}
            animate={{ scale: 1, opacity: 1 }}
            transition={{ type: "spring", stiffness: 200 }}
          >
            <LevelAvatar tier={avatar} size={96} />
          </motion.div>

          <div className="mt-4 font-mono text-[10px] font-semibold uppercase tracking-wider text-ink-mute">
            Nv. {info.level}
          </div>
          <div className="font-display text-[26px] font-bold leading-tight tracking-tightest text-ink">
            Você é uma pessoa{" "}
            <span style={{ color: avatar.color }}>{title}</span>
          </div>
        </div>

        {/* Identity sentence */}
        {champion && champion.current > 0 && (
          <div className="rounded-md border border-border bg-bg p-4 text-center">
            <p className="text-[14px] leading-[1.5] text-ink-dim">
              <span className="text-ink">
                Você é uma pessoa que{" "}
                <span className="font-semibold">
                  {champion.habit.name.toLowerCase()}
                </span>{" "}
                há{" "}
              </span>
              <span
                className="font-display font-bold tracking-tighter text-ink"
                style={{ fontSize: 24 }}
              >
                <CountUp end={champion.current} duration={0.8} preserveValue />
              </span>{" "}
              <span className="text-ink-dim">
                {champion.current === 1 ? "dia" : "dias"}.
              </span>
            </p>
          </div>
        )}

        {/* Hoje vs próximo tier */}
        <div className="space-y-2">
          <div className="font-mono text-[10px] uppercase tracking-wider text-ink-mute">
            {nextTier
              ? "Você está virando outra pessoa"
              : "Você atingiu o tier final"}
          </div>
          <div className="grid grid-cols-2 gap-2.5">
            <div
              className="flex flex-col items-center rounded-md border p-4"
              style={{
                background: `${avatar.color}10`,
                borderColor: `${avatar.color}50`,
              }}
            >
              <LevelAvatar tier={avatar} size={64} />
              <div
                className="mt-2 font-mono text-[9px] font-semibold uppercase tracking-wider"
                style={{ color: avatar.color }}
              >
                Hoje (Nv. {info.level})
              </div>
              <div className="mt-0.5 text-[11px] text-ink">{title}</div>
            </div>
            {nextTier ? (
              <div className="relative flex flex-col items-center rounded-md border border-dashed border-border bg-surface-2 p-4">
                <LevelAvatar tier={nextTier} size={64} locked />
                <div className="absolute right-2 top-2 grid h-5 w-5 place-items-center rounded-full bg-bg/80 text-ink-mute backdrop-blur">
                  <HIcon name="archive" size={10} />
                </div>
                <div className="mt-2 font-mono text-[9px] uppercase tracking-wider text-ink-mute">
                  Próximo (Nv. {nextTier.minLevel})
                </div>
                <div className="mt-0.5 text-[11px] text-ink-dim">
                  {nextTitle}
                </div>
                {xpToNextTier > 0 && (
                  <div
                    className="mt-1.5 font-mono text-[9.5px]"
                    style={{ color: nextTier.color }}
                  >
                    faltam {xpToNextTier.toLocaleString("pt-BR")} XP
                  </div>
                )}
              </div>
            ) : (
              <div className="flex flex-col items-center justify-center rounded-md border border-dashed border-border bg-surface-2 p-4 text-center">
                <div className="text-[28px]">🏁</div>
                <div className="mt-2 font-mono text-[10px] uppercase tracking-wider text-ink-mute">
                  Tier máximo
                </div>
                <div className="mt-0.5 text-[11px] text-ink-dim">
                  Continue marcando — XP infinito
                </div>
              </div>
            )}
          </div>
        </div>

        {/* Stats grid */}
        <div className="grid grid-cols-3 gap-2">
          <ProfileStat
            label="XP total"
            value={
              <CountUp end={totalXp} duration={0.6} preserveValue />
            }
          />
          <ProfileStat
            label="Maior streak"
            value={
              <CountUp
                end={Math.max(...streaks.map((s) => s.longest), 0)}
                duration={0.6}
                preserveValue
              />
            }
          />
          <ProfileStat
            label="Hábitos ativos"
            value={
              <CountUp
                end={streaks.length}
                duration={0.6}
                preserveValue
              />
            }
          />
        </div>

        {/* XP toward next level */}
        <div className="space-y-1.5">
          <div className="flex items-center justify-between font-mono text-[10px] uppercase tracking-wider text-ink-mute">
            <span>Progresso até Nv. {info.level + 1}</span>
            <span className="tabular-nums">
              {info.xpInto}/{info.xpForNext} XP
            </span>
          </div>
          <div className="h-1.5 overflow-hidden rounded-pill bg-surface-3">
            <motion.div
              className="h-full"
              style={{ background: avatar.color }}
              initial={{ width: 0 }}
              animate={{ width: `${info.pct * 100}%` }}
              transition={{ duration: 0.7, ease: "easeOut" }}
            />
          </div>
        </div>

        {/* Drop history — variable rewards received */}
        {drops.length > 0 && (
          <div className="space-y-2">
            <div className="flex items-center justify-between font-mono text-[10px] uppercase tracking-wider text-ink-mute">
              <span>Drops recebidos</span>
              <span className="tabular-nums">
                {drops.length} {drops.length === 1 ? "item" : "itens"}
              </span>
            </div>
            <div className="grid grid-cols-1 gap-1.5 max-h-40 overflow-y-auto rounded-md border border-border bg-bg p-2">
              {drops.slice(0, 12).map((d) => (
                <div
                  key={d.id}
                  className={cn(
                    "flex items-center gap-2.5 rounded-sm px-2 py-1.5",
                    d.rarity === "epic" && "bg-accent/5",
                  )}
                >
                  <div className="grid h-7 w-7 shrink-0 place-items-center rounded-sm bg-surface-2 text-base">
                    {DROP_AVATAR[d.rarity]}
                  </div>
                  <div className="min-w-0 flex-1">
                    <div className="font-display text-[12px] font-semibold tracking-tighter text-ink">
                      {DROP_LABEL[d.rarity]}
                    </div>
                    <div className="font-mono text-[9.5px] text-ink-mute">
                      {new Date(d.createdAt).toLocaleString("pt-BR", {
                        month: "short",
                        day: "numeric",
                        hour: "2-digit",
                        minute: "2-digit",
                      })}
                    </div>
                  </div>
                  <div className="font-mono text-[11px] font-semibold tabular-nums text-accent">
                    +{d.amount} XP
                  </div>
                </div>
              ))}
            </div>
          </div>
        )}

        {/* Footer note */}
        {totalChecks > 0 && (
          <div className="text-center font-mono text-[10.5px] text-ink-dim">
            <HIcon name="flame" size={12} className="mr-1 inline-block" />
            Você acumulou {totalChecks} dias dentro de sequências.
          </div>
        )}

        {/* Conta e sessão */}
        {user && (
          <form
            onSubmit={handleSaveProfile}
            className="space-y-3 border-t border-border pt-4"
          >
            <div className="flex items-center justify-between">
              <div className="font-mono text-[10px] font-semibold uppercase tracking-wider text-ink-mute">
                Sua conta
              </div>
              <span className="font-mono text-[10px] text-ink-dim">
                {user.email}
              </span>
            </div>
            <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
              <div className="space-y-1">
                <Label htmlFor="profile-name" className="text-[11px]">
                  Nome
                </Label>
                <Input
                  id="profile-name"
                  value={name}
                  onChange={(e) => setName(e.target.value)}
                  required
                />
              </div>
              <div className="space-y-1">
                <Label htmlFor="profile-username" className="text-[11px]">
                  Usuário
                </Label>
                <Input
                  id="profile-username"
                  value={username}
                  onChange={(e) => setUsername(e.target.value)}
                  placeholder="seu-usuario"
                />
              </div>
            </div>
            <div className="flex items-center justify-between rounded-md border border-border bg-bg px-3 py-2">
              <Label
                htmlFor="profile-public"
                className="cursor-pointer text-[12px] font-normal text-ink-dim"
              >
                Perfil público (/u/{username || user.username || "..."})
              </Label>
              <Switch
                id="profile-public"
                checked={isPublicProfile}
                onCheckedChange={setIsPublicProfile}
              />
            </div>
            <div className="flex items-center justify-between gap-2">
              {onLogout && (
                <Button
                  type="button"
                  variant="ghost"
                  size="sm"
                  className="text-danger hover:bg-danger/10 hover:text-danger"
                  onClick={() => {
                    onOpenChange(false);
                    onLogout();
                  }}
                >
                  <HIcon name="log-out" size={14} />
                  Sair
                </Button>
              )}
              <Button
                type="submit"
                variant="secondary"
                size="sm"
                className="ml-auto"
                disabled={savingProfile || !name.trim()}
              >
                {savingProfile ? "Salvando…" : "Salvar perfil"}
              </Button>
            </div>
          </form>
        )}
      </DialogContent>
    </Dialog>
  );
}

function ProfileStat({
  label,
  value,
}: {
  label: string;
  value: React.ReactNode;
}) {
  return (
    <div className={cn("rounded-md border border-border bg-surface-2 p-3 text-center")}>
      <div className="font-display text-[20px] font-bold leading-none tracking-tighter text-ink tabular-nums">
        {value}
      </div>
      <div className="mt-1 font-mono text-[9px] font-semibold uppercase tracking-wider text-ink-mute">
        {label}
      </div>
    </div>
  );
}
