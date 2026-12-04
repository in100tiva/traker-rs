// @vitest-environment jsdom
import { describe, it, expect, beforeEach, vi } from "vitest";
import {
  apiRequest,
  buildApiUrl,
  createApiToken,
  getXsrfToken,
  invalidateAll,
  listApiTokens,
  reorderHabits,
  revokeApiToken,
  subscribeInvalidation,
  toggleCompletion,
} from "@/api/client";
import { useAuthStore } from "@/store/useAuthStore";

describe("api/client", () => {
  beforeEach(() => {
    vi.restoreAllMocks();
    document.cookie = "XSRF-TOKEN=; expires=Thu, 01 Jan 1970 00:00:00 GMT; path=/";
    useAuthStore.setState({
      user: { id: 1, name: "Test", email: "test@example.com" },
      allowRegistration: true,
      ready: true,
      error: null,
    });
  });

  it("buildApiUrl normalizes leading slashes", () => {
    expect(buildApiUrl("/api/habits")).toBe("/api/habits");
    expect(buildApiUrl("api/habits")).toBe("/api/habits");
  });

  it("decodes XSRF-TOKEN cookie for mutations", () => {
    document.cookie = `XSRF-TOKEN=${encodeURIComponent("abc+123==")}; path=/`;
    expect(getXsrfToken()).toBe("abc+123==");
  });

  it("fetches /api/auth/me before mutation if XSRF-TOKEN cookie is missing", async () => {
    const calls: Array<{ url: string; method: string; headers: HeadersInit | undefined }> = [];
    const fetchMock = vi.spyOn(globalThis, "fetch").mockImplementation(async (url, init) => {
      const u = String(url);
      const m = init?.method ?? "GET";
      calls.push({ url: u, method: m, headers: init?.headers });
      if (u.endsWith("/api/auth/me")) {
        document.cookie = `XSRF-TOKEN=${encodeURIComponent("primed-token")}; path=/`;
        return new Response(JSON.stringify({ user: null, allowRegistration: true }), {
          status: 200,
          headers: { "Content-Type": "application/json" },
        });
      }
      return new Response(JSON.stringify({ ok: true }), {
        status: 200,
        headers: { "Content-Type": "application/json" },
      });
    });

    await reorderHabits([3, 1, 2]);
    expect(fetchMock).toHaveBeenCalledTimes(2);
    expect(calls[0].url).toContain("/api/auth/me");
    expect(calls[0].method).toBe("GET");
    expect(calls[1].url).toContain("/api/habits/reorder");
    expect(calls[1].method).toBe("POST");
    expect((calls[1].headers as Record<string, string>)["X-XSRF-TOKEN"]).toBe(
      "primed-token",
    );
  });

  it("clears authenticated user on HTTP 401", async () => {
    vi.spyOn(globalThis, "fetch").mockResolvedValue(
      new Response(JSON.stringify({ message: "Unauthenticated" }), {
        status: 401,
        headers: { "Content-Type": "application/json" },
      }),
    );

    await expect(apiRequest("/api/habits")).rejects.toThrow("Unauthenticated");
    expect(useAuthStore.getState().user).toBeNull();
  });

  it("notifies invalidation subscribers on toggleCompletion", async () => {
    document.cookie = "XSRF-TOKEN=tok; path=/";
    vi.spyOn(globalThis, "fetch").mockResolvedValue(
      new Response(
        JSON.stringify({
          completed: true,
          count: 1,
          xpDelta: 10,
          completion: null,
          currentStreak: 1,
          longestStreak: 1,
          newlyReachedMilestone: null,
        }),
        { status: 200, headers: { "Content-Type": "application/json" } },
      ),
    );

    const listener = vi.fn();
    const unsub = subscribeInvalidation(listener);
    await toggleCompletion(7, "2026-12-03");
    expect(listener).toHaveBeenCalledTimes(1);
    invalidateAll();
    expect(listener).toHaveBeenCalledTimes(2);
    unsub();
    invalidateAll();
    expect(listener).toHaveBeenCalledTimes(2);
  });

  it("lists, creates, and revokes API tokens via /api/tokens", async () => {
    document.cookie = "XSRF-TOKEN=tok; path=/";
    const fetchMock = vi
      .spyOn(globalThis, "fetch")
      .mockResolvedValueOnce(
        new Response(
          JSON.stringify({
            tokens: [
              {
                id: 9,
                name: "CLI",
                lastUsedAt: null,
                expiresAt: null,
                createdAt: "2026-12-03T10:00:00Z",
              },
            ],
          }),
          { status: 200, headers: { "Content-Type": "application/json" } },
        ),
      )
      .mockResolvedValueOnce(
        new Response(
          JSON.stringify({
            token: {
              id: 10,
              name: "Raycast",
              lastUsedAt: null,
              expiresAt: null,
              createdAt: "2026-12-03T10:05:00Z",
            },
            plainTextToken: "trk_secret_123",
          }),
          { status: 201, headers: { "Content-Type": "application/json" } },
        ),
      )
      .mockResolvedValueOnce(
        new Response(JSON.stringify({ ok: true }), {
          status: 200,
          headers: { "Content-Type": "application/json" },
        }),
      );

    const list = await listApiTokens();
    expect(list).toHaveLength(1);
    expect(list[0].name).toBe("CLI");

    const created = await createApiToken({ name: "Raycast" });
    expect(created.plainTextToken).toBe("trk_secret_123");

    await revokeApiToken(10);
    expect(fetchMock).toHaveBeenNthCalledWith(
      3,
      "/api/tokens/10",
      expect.objectContaining({ method: "DELETE" }),
    );
  });
});
