import { create } from "zustand";
import type { User } from "@/types/domain";

interface AuthState {
  user: User | null;
  allowRegistration: boolean;
  ready: boolean;
  error: Error | null;
  setSession: (user: User | null, allowRegistration: boolean) => void;
  setUser: (user: User | null) => void;
  setError: (error: Error | null) => void;
  clearUser: () => void;
  resetForRetry: () => void;
}

export const useAuthStore = create<AuthState>((set) => ({
  user: null,
  allowRegistration: true,
  ready: false,
  error: null,
  setSession: (user, allowRegistration) =>
    set({ user, allowRegistration, ready: true, error: null }),
  setUser: (user) => set({ user, ready: true, error: null }),
  setError: (error) => set({ error, ready: true }),
  clearUser: () => set({ user: null, ready: true }),
  resetForRetry: () => set({ ready: false, error: null }),
}));
