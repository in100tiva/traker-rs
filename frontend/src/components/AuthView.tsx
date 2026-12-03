import { useEffect, useState } from "react";
import { login, register } from "@/api/client";
import { LogoWordmark } from "./Logo";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Switch } from "@/components/ui/switch";
import { HIcon } from "./icons/HIcon";
import { getUserTimezone } from "@/lib/timezone";
import { cn } from "@/lib/utils";

interface Props {
  allowRegistration: boolean;
}

type Mode = "login" | "register";

export function AuthView({ allowRegistration }: Props) {
  const [mode, setMode] = useState<Mode>("login");
  const [name, setName] = useState("");
  const [username, setUsername] = useState("");
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [passwordConfirmation, setPasswordConfirmation] = useState("");
  const [remember, setRemember] = useState(true);
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!allowRegistration && mode === "register") {
      setMode("login");
    }
  }, [allowRegistration, mode]);

  function switchMode(next: Mode) {
    setMode(next);
    setError(null);
  }

  async function handleSubmit(e: React.FormEvent) {
    e.preventDefault();
    setError(null);

    if (mode === "register") {
      if (!name.trim()) {
        setError("Informe seu nome.");
        return;
      }
      if (password.length < 8) {
        setError("A senha precisa ter pelo menos 8 caracteres.");
        return;
      }
      if (password !== passwordConfirmation) {
        setError("As senhas não conferem.");
        return;
      }
    }

    setSubmitting(true);
    try {
      if (mode === "login") {
        await login({
          email: email.trim(),
          password,
          remember,
        });
      } else {
        await register({
          name: name.trim(),
          email: email.trim(),
          username: username.trim() || undefined,
          password,
          passwordConfirmation,
          timezone: getUserTimezone(),
        });
      }
    } catch (err) {
      setError((err as Error).message || "Não foi possível autenticar.");
    } finally {
      setSubmitting(false);
    }
  }

  return (
    <div className="flex min-h-screen w-full items-center justify-center bg-bg px-4 py-10 text-ink">
      <div className="w-full max-w-[420px]">
        <div className="mb-6 flex flex-col items-center text-center">
          <LogoWordmark size="md" />
          <p className="mt-2 font-mono text-[11px] uppercase tracking-wider text-ink-mute">
            Consistência diária · streaks · heatmap
          </p>
        </div>

        <div className="rounded-xl border border-border bg-surface p-6 shadow-elevated">
          {allowRegistration ? (
            <div
              className="mb-5 grid grid-cols-2 gap-1 rounded-pill border border-border bg-surface-2 p-1"
              role="tablist"
              aria-label="Autenticação"
            >
              <button
                type="button"
                role="tab"
                aria-selected={mode === "login"}
                onClick={() => switchMode("login")}
                className={cn(
                  "rounded-pill px-3 py-2 text-[13px] font-semibold transition-colors",
                  mode === "login"
                    ? "bg-surface-3 text-ink"
                    : "text-ink-dim hover:text-ink",
                )}
              >
                Entrar
              </button>
              <button
                type="button"
                role="tab"
                aria-selected={mode === "register"}
                onClick={() => switchMode("register")}
                className={cn(
                  "rounded-pill px-3 py-2 text-[13px] font-semibold transition-colors",
                  mode === "register"
                    ? "bg-surface-3 text-ink"
                    : "text-ink-dim hover:text-ink",
                )}
              >
                Criar conta
              </button>
            </div>
          ) : (
            <div className="mb-5">
              <h1 className="font-display text-[20px] font-bold tracking-tighter text-ink">
                Entrar no Streaks
              </h1>
              <p className="mt-1 font-mono text-[11px] text-ink-mute">
                Cadastros públicos desativados neste servidor.
              </p>
            </div>
          )}

          {error && (
            <div
              role="alert"
              className="mb-4 flex items-start gap-2 rounded-md border border-danger/40 bg-danger/10 px-3 py-2.5 text-[12.5px] text-danger"
            >
              <HIcon name="alert" size={15} className="mt-0.5 shrink-0" />
              <span>{error}</span>
            </div>
          )}

          <form onSubmit={handleSubmit} className="space-y-4">
            {mode === "register" && (
              <>
                <div className="space-y-1.5">
                  <Label htmlFor="auth-name">Nome</Label>
                  <Input
                    id="auth-name"
                    type="text"
                    autoComplete="name"
                    value={name}
                    onChange={(e) => setName(e.target.value)}
                    placeholder="Seu nome"
                    required
                  />
                </div>
                <div className="space-y-1.5">
                  <Label htmlFor="auth-username">Usuário (opcional)</Label>
                  <Input
                    id="auth-username"
                    type="text"
                    autoComplete="username"
                    value={username}
                    onChange={(e) => setUsername(e.target.value)}
                    placeholder="ex: seu-nome"
                  />
                </div>
              </>
            )}

            <div className="space-y-1.5">
              <Label htmlFor="auth-email">
                {mode === "login" ? "E-mail ou usuário" : "E-mail"}
              </Label>
              <Input
                id="auth-email"
                type={mode === "login" ? "text" : "email"}
                autoComplete={mode === "login" ? "username" : "email"}
                value={email}
                onChange={(e) => setEmail(e.target.value)}
                placeholder={
                  mode === "login" ? "voce@exemplo.com" : "voce@exemplo.com"
                }
                required
              />
            </div>

            <div className="space-y-1.5">
              <Label htmlFor="auth-password">Senha</Label>
              <Input
                id="auth-password"
                type="password"
                autoComplete={
                  mode === "login" ? "current-password" : "new-password"
                }
                value={password}
                onChange={(e) => setPassword(e.target.value)}
                placeholder="••••••••"
                required
                minLength={mode === "register" ? 8 : undefined}
              />
            </div>

            {mode === "register" && (
              <div className="space-y-1.5">
                <Label htmlFor="auth-password-confirm">Confirmar senha</Label>
                <Input
                  id="auth-password-confirm"
                  type="password"
                  autoComplete="new-password"
                  value={passwordConfirmation}
                  onChange={(e) => setPasswordConfirmation(e.target.value)}
                  placeholder="••••••••"
                  required
                  minLength={8}
                />
              </div>
            )}

            {mode === "login" && (
              <div className="flex items-center justify-between pt-0.5">
                <Label
                  htmlFor="auth-remember"
                  className="cursor-pointer text-[12.5px] font-normal text-ink-dim"
                >
                  Manter sessão ativa
                </Label>
                <Switch
                  id="auth-remember"
                  checked={remember}
                  onCheckedChange={setRemember}
                />
              </div>
            )}

            <Button
              type="submit"
              variant="primary"
              size="lg"
              className="w-full"
              disabled={submitting}
            >
              {submitting
                ? mode === "login"
                  ? "Entrando…"
                  : "Criando conta…"
                : mode === "login"
                  ? "Entrar"
                  : "Criar conta"}
            </Button>
          </form>
        </div>
      </div>
    </div>
  );
}
