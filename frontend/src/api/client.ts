import type { DateKey } from "@/lib/date";
import { useAuthStore } from "@/store/useAuthStore";
import type {
  ApiToken,
  AuthMeResponse,
  Completion,
  CreateApiTokenResponse,
  DashboardResponse,
  ExportPayload,
  Freeze,
  GamificationResponse,
  Habit,
  HabitEvent,
  HabitFormInput,
  HabitInsightsResponse,
  ImportResult,
  ToggleResult,
  User,
} from "@/types/domain";

const RAW_BASE = (import.meta.env.VITE_API_BASE_URL as string | undefined) ?? "";
export const API_BASE_URL = RAW_BASE.replace(/\/+$/, "");

export function buildApiUrl(path: string): string {
  const normalized = path.startsWith("/") ? path : `/${path}`;
  return `${API_BASE_URL}${normalized}`;
}

export class ApiError extends Error {
  status: number;
  errors?: Record<string, string[]>;

  constructor(
    status: number,
    message: string,
    errors?: Record<string, string[]>,
  ) {
    super(message);
    this.name = "ApiError";
    this.status = status;
    this.errors = errors;
  }
}

// ---------------------------------------------------------------------------
// Invalidation pub-sub for synchronizing views after mutations
// ---------------------------------------------------------------------------

type InvalidationListener = () => void;
const invalidationListeners = new Set<InvalidationListener>();

export function subscribeInvalidation(fn: InvalidationListener): () => void {
  invalidationListeners.add(fn);
  return () => {
    invalidationListeners.delete(fn);
  };
}

export function invalidateAll(): void {
  for (const fn of Array.from(invalidationListeners)) {
    try {
      fn();
    } catch (err) {
      console.error("[api] invalidation listener error", err);
    }
  }
}

// ---------------------------------------------------------------------------
// CSRF + HTTP transport
// ---------------------------------------------------------------------------

const MUTATION_METHODS = new Set(["POST", "PUT", "PATCH", "DELETE"]);

export function getXsrfToken(): string | null {
  if (typeof document === "undefined") return null;
  const cookieStr = document.cookie ?? "";
  if (!cookieStr) return null;
  for (const part of cookieStr.split(";")) {
    const idx = part.indexOf("=");
    if (idx === -1) continue;
    const key = part.slice(0, idx).trim();
    if (key === "XSRF-TOKEN") {
      const raw = part.slice(idx + 1).trim();
      try {
        return decodeURIComponent(raw);
      } catch {
        return raw;
      }
    }
  }
  return null;
}

let csrfPrimingPromise: Promise<void> | null = null;

async function ensureCsrfCookie(): Promise<void> {
  if (!csrfPrimingPromise) {
    csrfPrimingPromise = fetch(buildApiUrl("/api/auth/me"), {
      method: "GET",
      credentials: "include",
      headers: { Accept: "application/json" },
    })
      .then(() => undefined)
      .catch(() => undefined)
      .finally(() => {
        csrfPrimingPromise = null;
      });
  }
  return csrfPrimingPromise;
}

function extractErrorMessage(
  status: number,
  body: unknown,
): { message: string; errors?: Record<string, string[]> } {
  if (body && typeof body === "object") {
    const obj = body as {
      message?: unknown;
      error?: unknown;
      errors?: Record<string, string[]>;
    };
    if (obj.errors && typeof obj.errors === "object") {
      const firstList = Object.values(obj.errors)[0];
      if (Array.isArray(firstList) && typeof firstList[0] === "string") {
        return { message: firstList[0], errors: obj.errors };
      }
    }
    if (typeof obj.message === "string" && obj.message.trim()) {
      return { message: obj.message, errors: obj.errors };
    }
    if (typeof obj.error === "string" && obj.error.trim()) {
      return { message: obj.error, errors: obj.errors };
    }
  }
  return { message: `Erro na requisição (HTTP ${status})` };
}

export interface RequestOptions {
  method?: "GET" | "POST" | "PUT" | "PATCH" | "DELETE";
  body?: unknown;
  headers?: Record<string, string>;
  retriedCsrf?: boolean;
}

export async function apiRequest<T>(
  path: string,
  options: RequestOptions = {},
): Promise<T> {
  const method = options.method ?? "GET";
  const isMutation = MUTATION_METHODS.has(method);

  if (isMutation && !getXsrfToken()) {
    await ensureCsrfCookie();
  }

  const headers: Record<string, string> = {
    Accept: "application/json",
    ...(options.headers ?? {}),
  };

  let payload: BodyInit | undefined;
  if (options.body !== undefined) {
    headers["Content-Type"] = "application/json";
    payload = JSON.stringify(options.body);
  }

  if (isMutation) {
    const token = getXsrfToken();
    if (token) {
      headers["X-XSRF-TOKEN"] = token;
    }
  }

  const res = await fetch(buildApiUrl(path), {
    method,
    credentials: "include",
    headers,
    body: payload,
  });

  if (res.status === 419 && isMutation && !options.retriedCsrf) {
    await ensureCsrfCookie();
    return apiRequest<T>(path, { ...options, retriedCsrf: true });
  }

  if (res.status === 401) {
    useAuthStore.getState().clearUser();
  }

  if (res.status === 204) {
    return undefined as T;
  }

  const text = await res.text();
  let parsed: unknown = null;
  if (text) {
    try {
      parsed = JSON.parse(text);
    } catch {
      parsed = text;
    }
  }

  if (!res.ok) {
    const { message, errors } = extractErrorMessage(res.status, parsed);
    throw new ApiError(res.status, message, errors);
  }

  return parsed as T;
}

// ---------------------------------------------------------------------------
// Auth
// ---------------------------------------------------------------------------

export async function getAuthMe(): Promise<AuthMeResponse> {
  return apiRequest<AuthMeResponse>("/api/auth/me");
}

export async function login(payload: {
  email: string;
  password: string;
  remember?: boolean;
}): Promise<User> {
  const res = await apiRequest<{ user: User }>("/api/auth/login", {
    method: "POST",
    body: {
      email: payload.email,
      password: payload.password,
      remember: Boolean(payload.remember),
    },
  });
  useAuthStore.getState().setUser(res.user);
  invalidateAll();
  return res.user;
}

export async function register(payload: {
  name: string;
  email: string;
  username?: string;
  password: string;
  passwordConfirmation: string;
  timezone?: string;
}): Promise<User> {
  const res = await apiRequest<{ user: User }>("/api/auth/register", {
    method: "POST",
    body: payload,
  });
  useAuthStore.getState().setUser(res.user);
  invalidateAll();
  return res.user;
}

export async function logout(): Promise<void> {
  try {
    await apiRequest<{ ok: boolean }>("/api/auth/logout", { method: "POST" });
  } finally {
    useAuthStore.getState().clearUser();
    invalidateAll();
  }
}

export async function updateProfile(
  payload: Partial<{
    name: string;
    username: string | null;
    timezone: string;
    isPublicProfile: boolean;
  }>,
): Promise<User> {
  const res = await apiRequest<{ user: User }>("/api/auth/profile", {
    method: "PATCH",
    body: payload,
  });
  useAuthStore.getState().setUser(res.user);
  return res.user;
}

// ---------------------------------------------------------------------------
// Habits
// ---------------------------------------------------------------------------

export async function listHabits(
  opts: { archived?: "all" | "false" } = {},
): Promise<Habit[]> {
  const archived = opts.archived ?? "false";
  const res = await apiRequest<{ habits: Habit[] }>(
    `/api/habits?archived=${encodeURIComponent(archived)}`,
  );
  return res.habits;
}

export async function createHabit(input: HabitFormInput): Promise<Habit> {
  const res = await apiRequest<{ habit: Habit }>("/api/habits", {
    method: "POST",
    body: input,
  });
  invalidateAll();
  return res.habit;
}

export async function updateHabit(
  habitId: number,
  patch: Partial<HabitFormInput>,
): Promise<Habit> {
  const res = await apiRequest<{ habit: Habit }>(`/api/habits/${habitId}`, {
    method: "PATCH",
    body: patch,
  });
  invalidateAll();
  return res.habit;
}

export async function deleteHabit(habitId: number): Promise<void> {
  await apiRequest<{ ok: boolean }>(`/api/habits/${habitId}`, {
    method: "DELETE",
  });
  invalidateAll();
}

export async function reorderHabits(orderedIds: number[]): Promise<void> {
  await apiRequest<{ ok: boolean }>("/api/habits/reorder", {
    method: "POST",
    body: { orderedIds },
  });
  invalidateAll();
}

export async function archiveHabit(habitId: number): Promise<Habit> {
  const res = await apiRequest<{ habit: Habit }>(
    `/api/habits/${habitId}/archive`,
    { method: "POST" },
  );
  invalidateAll();
  return res.habit;
}

export async function unarchiveHabit(habitId: number): Promise<Habit> {
  const res = await apiRequest<{ habit: Habit }>(
    `/api/habits/${habitId}/unarchive`,
    { method: "POST" },
  );
  invalidateAll();
  return res.habit;
}

export async function pauseHabit(habitId: number): Promise<Habit> {
  const res = await apiRequest<{ habit: Habit }>(
    `/api/habits/${habitId}/pause`,
    { method: "POST" },
  );
  invalidateAll();
  return res.habit;
}

export async function resumeHabit(habitId: number): Promise<Habit> {
  const res = await apiRequest<{ habit: Habit }>(
    `/api/habits/${habitId}/resume`,
    { method: "POST" },
  );
  invalidateAll();
  return res.habit;
}

// ---------------------------------------------------------------------------
// Completions & Freezes
// ---------------------------------------------------------------------------

export async function listCompletions(params: {
  from: DateKey;
  to: DateKey;
  habitId?: number;
}): Promise<Completion[]> {
  const qs = new URLSearchParams({ from: params.from, to: params.to });
  if (params.habitId !== undefined) {
    qs.set("habitId", String(params.habitId));
  }
  const res = await apiRequest<{ completions: Completion[] }>(
    `/api/completions?${qs.toString()}`,
  );
  return res.completions;
}

export async function toggleCompletion(
  habitId: number,
  date: DateKey,
): Promise<ToggleResult> {
  const res = await apiRequest<ToggleResult>(
    `/api/habits/${habitId}/toggle`,
    {
      method: "POST",
      body: { date },
    },
  );
  invalidateAll();
  return res;
}

export async function incrementCompletion(
  habitId: number,
  date: DateKey,
  delta = 1,
): Promise<ToggleResult> {
  const res = await apiRequest<ToggleResult>(
    `/api/habits/${habitId}/increment`,
    {
      method: "POST",
      body: { date, delta },
    },
  );
  invalidateAll();
  return res;
}

export async function setCompletionNote(
  habitId: number,
  date: DateKey,
  note: string | null,
): Promise<Completion> {
  const res = await apiRequest<{ completion: Completion }>(
    `/api/habits/${habitId}/note`,
    {
      method: "PUT",
      body: { date, note },
    },
  );
  invalidateAll();
  return res.completion;
}

export async function listFreezes(): Promise<{
  freezes: Freeze[];
  freezesUsedThisMonth?: number;
  freezeQuota?: number;
}> {
  return apiRequest("/api/freezes");
}

export async function createFreeze(payload: {
  habitId: number;
  date: DateKey;
  reason?: string;
}): Promise<{ freeze: Freeze; remainingQuota: number }> {
  const res = await apiRequest<{ freeze: Freeze; remainingQuota: number }>(
    "/api/freezes",
    {
      method: "POST",
      body: payload,
    },
  );
  invalidateAll();
  return res;
}

// ---------------------------------------------------------------------------
// Dashboard, Insights, Settings, Gamification, Events, Demo
// ---------------------------------------------------------------------------

export async function getDashboard(date: DateKey): Promise<DashboardResponse> {
  return apiRequest<DashboardResponse>(
    `/api/dashboard?date=${encodeURIComponent(date)}`,
  );
}

export async function getHabitInsights(
  habitId: number,
  date: DateKey,
): Promise<HabitInsightsResponse> {
  return apiRequest<HabitInsightsResponse>(
    `/api/habits/${habitId}/insights?date=${encodeURIComponent(date)}`,
  );
}

export async function getSettings(): Promise<Record<string, string>> {
  const res = await apiRequest<{ settings: Record<string, string> }>(
    "/api/settings",
  );
  return res.settings ?? {};
}

export async function updateSetting(
  key: string,
  value: unknown,
  opts: { silent?: boolean } = {},
): Promise<void> {
  await apiRequest("/api/settings", {
    method: "PUT",
    body: { key, value },
  });
  if (!opts.silent) invalidateAll();
}

export async function updateSettingsBatch(
  settings: Record<string, unknown>,
  opts: { silent?: boolean } = {},
): Promise<void> {
  await apiRequest("/api/settings", {
    method: "PUT",
    body: { settings },
  });
  if (!opts.silent) invalidateAll();
}

export async function listEvents(limit = 1000): Promise<HabitEvent[]> {
  const res = await apiRequest<{ events: HabitEvent[] }>(
    `/api/events?limit=${encodeURIComponent(String(limit))}`,
  );
  return res.events ?? [];
}

export async function recordEvent(input: {
  type: string;
  payload?: Record<string, unknown> | null;
}): Promise<HabitEvent> {
  const res = await apiRequest<{ event: HabitEvent }>("/api/events", {
    method: "POST",
    body: input,
  });
  return res.event;
}

export async function getGamification(): Promise<GamificationResponse> {
  return apiRequest<GamificationResponse>("/api/gamification");
}

export async function bootstrapDemo(): Promise<void> {
  await apiRequest("/api/bootstrap/demo", { method: "POST" });
  invalidateAll();
}

// ---------------------------------------------------------------------------
// Backup
// ---------------------------------------------------------------------------

export async function exportBackup(): Promise<ExportPayload> {
  return apiRequest<ExportPayload>("/api/backup/export");
}

export async function importBackup(
  data: ExportPayload | Record<string, unknown>,
  mode: "replace" | "merge" = "replace",
): Promise<ImportResult> {
  const res = await apiRequest<ImportResult>("/api/backup/import", {
    method: "POST",
    body: { data, mode },
  });
  invalidateAll();
  return res;
}

// ---------------------------------------------------------------------------
// Personal Access Tokens (/api/tokens)
// ---------------------------------------------------------------------------

export async function listApiTokens(): Promise<ApiToken[]> {
  const res = await apiRequest<{ tokens: ApiToken[] }>("/api/tokens");
  return res.tokens ?? [];
}

export async function createApiToken(payload: {
  name: string;
  expiresAt?: string | null;
}): Promise<CreateApiTokenResponse> {
  return apiRequest<CreateApiTokenResponse>("/api/tokens", {
    method: "POST",
    body: payload,
  });
}

export async function revokeApiToken(tokenId: number): Promise<void> {
  await apiRequest<{ ok: boolean }>(`/api/tokens/${tokenId}`, {
    method: "DELETE",
  });
}
