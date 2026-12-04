# Contribuindo com o Traker

Obrigado por ajudar a evoluir o **Traker**! Toda contribuição que torne o app mais confiável, rápido ou simples de auto-hospedar é bem-vinda.

## Antes de abrir uma issue

- **Bug:** use o [formulário de bug](https://github.com/in100tiva/traker-rs/issues/new?template=bug_report.yml), informe sistema operacional, modo de execução (binário local, Docker Compose, SQLite ou PostgreSQL) e remova tokens ou `APP_KEY` dos logs.
- **Feature ou mudança estrutural:** abra uma [sugestão de recurso](https://github.com/in100tiva/traker-rs/issues/new?template=feature_request.yml) antes para alinhar o desenho e evitar retrabalho.
- **Vulnerabilidade:** siga o [SECURITY.md](SECURITY.md) e **não** publique detalhes em issues abertas.

## Ambiente local

### Pré-requisitos

| Ferramenta | Versão | Uso |
| --- | --- | --- |
| Rust (`rustup`) | definida em `rust-toolchain.toml` (`1.100.1`, com `rustfmt` e `clippy`) | backend, domínio e testes de integração |
| Node.js + npm | Node 20+ (CI usa Node 22) | frontend React + Vite + Vitest |
| Docker + Compose (opcional) | Docker 24+ / Compose v2 | validar imagem e stack containerizada |

### Setup inicial

```sh
git clone https://github.com/in100tiva/traker-rs.git
cd traker-rs

cp .env.example .env
npm ci
npm run build

cargo run -- key:generate
cargo run -- migrate
```

Para rodar em desenvolvimento com recarregamento do frontend:

```sh
# Terminal 1: API e servidor Laravel Rust em http://127.0.0.1:8000
cargo run

# Terminal 2: Vite em http://localhost:5173 (com proxy para /api, /u e /health)
npm run dev
```

## Verificações obrigatórias antes do PR

Rode localmente os mesmos checks executados pela CI (`.github/workflows/ci.yml`):

```sh
# Rust
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked

# Frontend
npm run typecheck
npm run test
npm run build

# Container / Compose
sh -n docker/entrypoint.sh
docker compose config --quiet
```

## Padrões do código

- **Domínio puro (`src/domain/`):** regras de streak, schedule bitmask, freeze, gamificação e agregações devem permanecer puras, determinísticas e sem I/O ou SQL. Alterou regra de cálculo? Inclua testes unitários cobrindo casos de borda.
- **Portabilidade SQL (`database/migrations/` e `src/models/`):** todas as queries e migrations devem funcionar tanto em **SQLite** quanto em **PostgreSQL**. Evite SQL específico de dialeto.
- **Segurança & CSRF:** rotas da SPA ficam em `src/routes/web.rs` (`StartSession` + `PreventRequestForgery`), sempre checando ownership com policies (`HabitPolicy`). Endpoints stateless `/api/v1/*` usam guarda Bearer PAT (`ApiTokens`) e rotas públicas `/u/*` devem escapar estritamente qualquer conteúdo inserido em SVG.
- **Frontend (`frontend/src/`):** mantenha tipos sincronizados em `frontend/src/types/domain.ts`, chame a API via `frontend/src/api/client.ts` (sem reintroduzir dependências pesadas de banco embarcado no navegador) e preserve a compatibilidade PWA/Capacitor.
- **Commits:** utilize [Conventional Commits](https://www.conventionalcommits.org/pt-br/) (`feat:`, `fix:`, `docs:`, `test:`, `refactor:`, `ci:`, `chore:`).

## Fluxo de Pull Request

1. Faça fork de [`in100tiva/traker-rs`](https://github.com/in100tiva/traker-rs) e crie uma branch a partir de `main` (ex.: `feat/minha-melhoria` ou `fix/bug-x`).
2. Mantenha o PR focado e com o menor diff necessário.
3. Inclua testes automatizados para novas regras ou correções de bugs.
4. Preencha o template de PR (`.github/PULL_REQUEST_TEMPLATE.md`) descrevendo contexto, mudanças e comandos verificados.
5. Para mudanças visuais no frontend, anexe capturas de tela da interface no corpo do PR.

## Licença

Ao contribuir, você concorda que suas contribuições sejam licenciadas sob a [Licença MIT](LICENSE).
