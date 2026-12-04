// @vitest-environment jsdom
import { describe, it, expect, beforeEach, vi } from "vitest";
import { render, screen, fireEvent, waitFor } from "@testing-library/react";
import { HabitDetail } from "@/components/HabitDetail";
import { IdentityProfileDialog } from "@/components/IdentityProfileDialog";
import { DEFAULT_SETTINGS } from "@/lib/settings";
import { useAuthStore } from "@/store/useAuthStore";
import type { Habit } from "@/types/domain";

function makeHabit(over: Partial<Habit> = {}): Habit {
  return {
    id: 5,
    name: "Meditar",
    slug: "meditar",
    description: null,
    emoji: "🧘",
    color: "#22c55e",
    targetPerWeek: 7,
    targetPerDay: null,
    unit: null,
    isNegative: false,
    tag: "foco",
    schedule: 127,
    sortOrder: 1,
    triggerType: null,
    triggerValue: null,
    isPublic: true,
    pausedAt: null,
    archivedAt: null,
    createdAt: "2026-12-01T00:00:00Z",
    ...over,
  };
}

describe("HabitDetail SVG badge & visibility", () => {
  beforeEach(() => {
    vi.restoreAllMocks();
    document.cookie = "XSRF-TOKEN=tok; path=/";
    useAuthStore.setState({
      user: {
        id: 1,
        name: "Ana",
        email: "ana@exemplo.com",
        username: "ana",
        isPublicProfile: true,
      },
      allowRegistration: true,
      ready: true,
      error: null,
    });
  });

  it("shows copyable SVG badge markdown when profile and habit are public", () => {
    render(
      <HabitDetail
        habit={makeHabit({ isPublic: true })}
        completions={[]}
        weekly={[]}
        retroactiveLimitDays={0}
        onToggleToday={() => {}}
        onIncrementToday={() => {}}
        onCellClick={() => {}}
        onArchive={() => {}}
        onUnarchive={() => {}}
        onPause={() => {}}
        onResume={() => {}}
        onDelete={() => {}}
        onEdit={() => {}}
      />,
    );

    expect(
      screen.getByText(/\/u\/ana\/habits\/meditar\.svg\?theme=dark/),
    ).toBeInTheDocument();
  });

  it("hides SVG badge markdown when habit is private", () => {
    render(
      <HabitDetail
        habit={makeHabit({ isPublic: false })}
        completions={[]}
        weekly={[]}
        retroactiveLimitDays={0}
        onToggleToday={() => {}}
        onIncrementToday={() => {}}
        onCellClick={() => {}}
        onArchive={() => {}}
        onUnarchive={() => {}}
        onPause={() => {}}
        onResume={() => {}}
        onDelete={() => {}}
        onEdit={() => {}}
      />,
    );

    expect(
      screen.queryByText(/\/u\/ana\/habits\/meditar\.svg/),
    ).toBeNull();
  });
});

describe("IdentityProfileDialog Conta & Integrações", () => {
  beforeEach(() => {
    vi.restoreAllMocks();
    document.cookie = "XSRF-TOKEN=tok; path=/";
    useAuthStore.setState({
      user: {
        id: 1,
        name: "Ana",
        email: "ana@exemplo.com",
        username: "ana",
        isPublicProfile: true,
      },
      allowRegistration: true,
      ready: true,
      error: null,
    });
  });

  it("renders heatmap SVG markdown and manages PAT tokens + scheduler automations", async () => {
    const fetchMock = vi
      .spyOn(globalThis, "fetch")
      .mockImplementation(async (url, init) => {
        const u = String(url);
        const m = init?.method ?? "GET";
        if (u.endsWith("/api/tokens") && m === "GET") {
          return new Response(JSON.stringify({ tokens: [] }), { status: 200 });
        }
        if (u.endsWith("/api/tokens") && m === "POST") {
          return new Response(
            JSON.stringify({
              token: {
                id: 77,
                name: "Cron",
                lastUsedAt: null,
                expiresAt: null,
                createdAt: "2026-12-03T12:00:00Z",
              },
              plainTextToken: "trk_once_xyz",
            }),
            { status: 201 },
          );
        }
        if (u.endsWith("/api/tokens/77") && m === "DELETE") {
          return new Response(JSON.stringify({ ok: true }), { status: 200 });
        }
        return new Response(JSON.stringify({}), { status: 200 });
      });

    const onUpdateSettings = vi.fn().mockResolvedValue(undefined);

    render(
      <IdentityProfileDialog
        open={true}
        onOpenChange={() => {}}
        user={useAuthStore.getState().user}
        habits={[makeHabit()]}
        totalXp={120}
        recentXp={[]}
        settings={DEFAULT_SETTINGS}
        onUpdateSettings={onUpdateSettings}
      />,
    );

    // Switch to Conta & SVG tab (Radix Tabs activates on mouseDown/focus or pointerDown/click)
    const accountTab = screen.getByRole("tab", { name: /Conta & SVG/i });
    fireEvent.mouseDown(accountTab, { button: 0 });
    fireEvent.click(accountTab);
    expect(
      await screen.findByText(/\/u\/ana\/heatmap\.svg\?theme=dark/),
    ).toBeInTheDocument();

    // Switch to Integrações tab
    const integrationsTab = screen.getByRole("tab", { name: /Integrações/i });
    fireEvent.mouseDown(integrationsTab, { button: 0 });
    fireEvent.click(integrationsTab);

    fireEvent.change(await screen.findByLabelText("Nome do token"), {
      target: { value: "Cron" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Gerar" }));

    expect(await screen.findByText("trk_once_xyz")).toBeInTheDocument();
    expect(screen.getByText(/Bearer trk_once_xyz/)).toBeInTheDocument();

    // Revoke created token
    fireEvent.click(screen.getByRole("button", { name: "Revogar" }));
    await waitFor(() => {
      expect(fetchMock).toHaveBeenCalledWith(
        "/api/tokens/77",
        expect.objectContaining({ method: "DELETE" }),
      );
    });

    // Save scheduler automations
    fireEvent.click(screen.getByLabelText("Auto-freeze automático"));
    fireEvent.change(screen.getByLabelText("Webhook / ntfy URL"), {
      target: { value: "https://ntfy.sh/traker-test" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Salvar automações" }));

    await waitFor(() => {
      expect(onUpdateSettings).toHaveBeenCalledWith(
        expect.objectContaining({
          autoFreezeEnabled: true,
          webhookUrl: "https://ntfy.sh/traker-test",
        }),
      );
    });
  });
});
