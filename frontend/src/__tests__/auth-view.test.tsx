// @vitest-environment jsdom
import { describe, it, expect, beforeEach, vi } from "vitest";
import { render, screen, fireEvent, waitFor } from "@testing-library/react";
import { AuthView } from "@/components/AuthView";
import { useAuthStore } from "@/store/useAuthStore";

describe("AuthView", () => {
  beforeEach(() => {
    vi.restoreAllMocks();
    document.cookie = "XSRF-TOKEN=test-token; path=/";
    useAuthStore.setState({
      user: null,
      allowRegistration: true,
      ready: true,
      error: null,
    });
  });

  it("hides registration tab when allowRegistration is false", () => {
    render(<AuthView allowRegistration={false} />);
    expect(screen.queryByRole("tab", { name: /Criar conta/i })).toBeNull();
    expect(screen.getByRole("button", { name: "Entrar" })).toBeInTheDocument();
  });

  it("submits login credentials and stores authenticated user", async () => {
    const fetchMock = vi.spyOn(globalThis, "fetch").mockResolvedValue(
      new Response(
        JSON.stringify({
          user: { id: 42, name: "Ana", email: "ana@exemplo.com" },
        }),
        { status: 200, headers: { "Content-Type": "application/json" } },
      ),
    );

    render(<AuthView allowRegistration={true} />);
    fireEvent.change(screen.getByLabelText("E-mail ou usuário"), {
      target: { value: "ana@exemplo.com" },
    });
    fireEvent.change(screen.getByLabelText("Senha"), {
      target: { value: "segredo123" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Entrar" }));

    await waitFor(() => {
      expect(useAuthStore.getState().user?.email).toBe("ana@exemplo.com");
    });
    expect(fetchMock).toHaveBeenCalledWith(
      "/api/auth/login",
      expect.objectContaining({
        method: "POST",
        credentials: "include",
      }),
    );
  });

  it("validates password confirmation during registration", async () => {
    render(<AuthView allowRegistration={true} />);
    fireEvent.click(screen.getByRole("tab", { name: /Criar conta/i }));

    fireEvent.change(screen.getByLabelText("Nome"), {
      target: { value: "Ana" },
    });
    fireEvent.change(screen.getByLabelText("E-mail"), {
      target: { value: "ana@exemplo.com" },
    });
    fireEvent.change(screen.getByLabelText("Senha"), {
      target: { value: "12345678" },
    });
    fireEvent.change(screen.getByLabelText("Confirmar senha"), {
      target: { value: "diferente" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Criar conta" }));

    expect(
      await screen.findByText("As senhas não conferem."),
    ).toBeInTheDocument();
  });
});
