<div align="center">

# Traker

**Self-hosted Habit Tracker built with Laravel Rust — backend Rust em binário único, SQLite zero-config ou PostgreSQL, badges SVG para GitHub README e API REST com PAT.**

[Última release](https://github.com/in100tiva/traker-rs/releases/latest) · [English](README.md) · [Contribuindo](CONTRIBUTING.md) · [Segurança](SECURITY.md) · [Licença MIT](LICENSE)

<img src="docs/preview.png" alt="Traker: visão Hoje, Analytics com heatmap e badges SVG públicos" width="100%">

</div>

O Traker reúne lógica determinística de hábitos em Rust, interface React + Tailwind CSS, suporte zero-config para SQLite (ou PostgreSQL), agendamento/filas em segundo plano e badges SVG dinâmicos em uma única aplicação auto-hospedável baseada em [`laravel-rust`](https://crates.io/crates/laravel-rust).

## Telas

| Hoje | Analytics | Badges SVG & PAT |
| :---: | :---: | :---: |
| <img src="docs/screenshots/today.png" alt="Visão Hoje com cartões de hábitos e contadores de sequência" width="280"> | <img src="docs/screenshots/analytics.png" alt="Visão Analytics com heatmap de 12 meses e gráficos de tendência" width="280"> | <img src="docs/screenshots/integrations.png" alt="Modal de perfil com URLs SVG públicas, tokens PAT e automações" width="280"> |

## Principais recursos

- **Domínio puro em Rust (`src/domain/`):** cálculo determinístico de sequência atual, maior sequência, sequência semanal, bitmask de dias da semana (`Dom=0..Sáb=6`), metas diárias/semanais, hábitos negativos ("Dia sem"), pausa (`pausedAt`) e agregações.
- **Streak Freeze & Auto-Freeze:** cota mensal de proteção por plano mais job horário opcional (`ApplyAutoFreezes`) que protege sequências de 3+ dias.
- **XP, Níveis & Marcos:** ganho de XP por check-in com bônus progressivo de streak, níveis e marcos (`3`, `7`, `14`, `30`, `60`, `100`, `180`, `365`, `730` dias).
- **Badges SVG para GitHub README:** heatmap de 12 meses e cards individuais de hábito com cache `ETag` / `304 Not Modified` e escape XML estrito.
- **API REST com PAT (`/api/v1/`):** Personal Access Tokens prefixados (`trk_...`, salvos como hash SHA-256) para scripts CLI, atalhos e integrações externas.
- **Scheduler & Queues:** `queue:work` e `schedule:work` (`schedule:run`) para auto-freezes e lembretes diários idempotentes (webhook HTTP/`ntfy` ou e-mail).
- **Backup JSON (v1 e v2):** exportação completa e importação transacional nos modos `replace` e `merge`, compatível com backups v1 (local-first) e v2.
- **Multiusuário ou Instância Pessoal:** controle de novos cadastros via `ALLOW_REGISTRATION=true|false`.
- **PWA & Android (Capacitor 8):** manifesto web, Service Worker, fontes auto-hospedadas e projeto nativo em [docs/android.md](docs/android.md).

## Badges SVG incorporáveis no GitHub README

<img src="docs/screenshots/svg-badges.png" width="720" alt="Heatmap SVG e card de streak de hábito em tema escuro">

Ative **Perfil público** nas configurações de perfil (e marque **Hábito público** nos hábitos individuais desejados) para incorporar os gráficos dinâmicos em qualquer Markdown:

```markdown
![Heatmap de Hábitos](https://traker.exemplo.com/u/<username>/heatmap.svg?theme=dark)

![Streak do Hábito](https://traker.exemplo.com/u/<username>/habits/<slug>.svg?theme=dark)
```

- **Rotas:** `GET /u/{username}/heatmap.svg?theme=dark|light` e `GET /u/{username}/habits/{slug}.svg?theme=dark|light`.
- **Privacidade por padrão:** ambas as rotas retornam `404` enquanto `isPublicProfile` estiver desativado (e `isPublic` estiver falso ou o hábito estiver arquivado no card individual).
- **Cache e segurança:** responde com `content-type: image/svg+xml; charset=utf-8`, `cache-control: public, max-age=300, stale-while-revalidate=600`, `x-content-type-options: nosniff`, `etag` e `304 Not Modified` quando `If-None-Match` coincidir.

## Deploy em 1 comando

### 1. Docker Compose (zero-config com SQLite)

```sh
docker compose up -d
```

Acesse **`http://localhost:8000`**.

O `docker/entrypoint.sh` cuida da inicialização automaticamente:

- Cria `/app/storage/app` e `/app/storage/logs` dentro do volume persistente `traker_data`;
- Gera e persiste `APP_KEY` em `/app/storage/app/.app_key` (`chmod 600`) quando `APP_KEY` não for definida;
- Executa `/app/traker migrate --force` antes de subir o servidor HTTP;
- Expõe `/health` para healthcheck do container.

Para habilitar worker de fila (`traker-worker`), scheduler (`traker-scheduler`) ou **PostgreSQL**, descomente os blocos correspondentes em [`docker-compose.yml`](docker-compose.yml) e rode `docker compose up -d`.

### 2. Deploy na VPS com [`cais`](https://github.com/in100tiva/cais)

O repositório inclui um `Dockerfile` multi-stage executando como usuário não-root (`traker`) com `HEALTHCHECK` em `/health` na porta `8000`. Em uma VPS com `cais`, o deploy cria a imagem, valida a saúde e publica com HTTPS automático via Let's Encrypt e troca sem queda:

```sh
# Via túnel SSH para a API de administração do cais (127.0.0.1:8700)
curl -s -H "Authorization: Bearer $CAIS_TOKEN" -H 'Content-Type: application/json' \
  -X POST http://127.0.0.1:8700/api/apps \
  -d '{
    "name": "traker",
    "git_url": "https://github.com/in100tiva/traker-rs.git",
    "port": 8000,
    "domain": "traker.exemplo.com",
    "auto_deploy": true,
    "env": {
      "APP_ENV": "production",
      "APP_DEBUG": "false",
      "APP_URL": "https://traker.exemplo.com",
      "DB_CONNECTION": "sqlite",
      "SESSION_DRIVER": "database",
      "CACHE_STORE": "database",
      "QUEUE_CONNECTION": "database"
    }
  }'

curl -s -H "Authorization: Bearer $CAIS_TOKEN" -X POST http://127.0.0.1:8700/api/apps/1/deploy
```

> **Persistência em produção:** ao usar SQLite no `cais`, monte um volume persistente em `/app/storage/app` para preservar `traker.sqlite` e `.app_key` entre deploys, ou configure `DB_CONNECTION=postgres` + `DATABASE_URL=postgres://...` com `APP_KEY` explícita.

### 3. Binário pré-compilado (Linux x86_64)

Baixe `traker-rs-linux-x86_64.tar.gz` e `SHA256SUMS.txt` em [Última release](https://github.com/in100tiva/traker-rs/releases/latest):

```sh
sha256sum -c SHA256SUMS.txt
tar -xzf traker-rs-linux-x86_64.tar.gz
cd traker-rs
cp .env.example .env
./traker key:generate
./traker migrate --force
./traker
```

## API REST com PAT (`/api/v1/`)

Gere um Personal Access Token (`trk_...`) em **Perfil → Integrações** (servido por `GET/POST /api/tokens` e `DELETE /api/tokens/{id}` com armazenamento em hash SHA-256) e consuma a API stateless:

```sh
export TRAKER_URL="http://localhost:8000"
export TRAKER_TOKEN="trk_seu_token_aqui"

# 1. Listar hábitos ativos com streaks calculados
curl -sS -H "Authorization: Bearer $TRAKER_TOKEN" \
  "$TRAKER_URL/api/v1/habits"

# 2. Registrar check-in de hoje (corpo JSON opcional: date, count, note)
curl -sS -X POST \
  -H "Authorization: Bearer $TRAKER_TOKEN" \
  -H "Content-Type: application/json" \
  -d '{"note":"Concluído via CLI"}' \
  "$TRAKER_URL/api/v1/habits/1/check-in"

# 3. Consultar apenas o streak de um hábito
curl -sS -H "Authorization: Bearer $TRAKER_TOKEN" \
  "$TRAKER_URL/api/v1/habits/1/streak"
```

## Scheduler, Queues & Backup JSON (v1/v2)

- **Scheduler & Queues (`src/console/mod.rs`, `src/jobs/`):**
  - `ApplyAutoFreezes` roda de hora em hora (`schedule.job(ApplyAutoFreezes).hourly()`), aplicando proteção mensal apenas quando `autoFreezeEnabled` está ativo, `streak_before_gap >= 3` e há cota disponível, com tratamento idempotente em `(habit_id, used_at)`.
  - `SendReminders` roda a cada 15 minutos (`schedule.job(SendReminders).every_fifteen_minutes()`), deduplicado uma vez por dia via `reminder_deliveries` com suporte a webhook HTTP (`ntfy`/URL customizada, timeout 5s) e e-mail (`laravel::mail`).
  - Execute `traker queue:work` junto com `traker schedule:work` (ou cron executando `traker schedule:run` a cada minuto).
- **Backup JSON (`GET /api/backup/export`, `POST /api/backup/import`):**
  - Exporta JSON v2 (`habits`, `completions`, `settings`, `xpLog`, `events`, `freezes`).
  - Importa tanto backups legados v1 (local-first) quanto v2 nos modos `replace` ou `merge` dentro de uma transação única, remapeando IDs legados.

## Arquitetura

```text
  SPA Web / PWA / Android            CLI / Automações          GitHub README / Navegadores
  (React + Tailwind + Recharts)      (Bearer trk_...)          (Badges públicos opt-in)
                |                           |                             |
                | /api/* (Sessão+CSRF)      | /api/v1/* (PAT)             | /u/{user}/*.svg
                v                           v                             v
         +-----------------------------------------------------------------------+
         |                   binário traker (laravel-rust 0.1.6)                 |
         |  routes/web.rs  |  routes/api.rs (ApiTokens)  |  routes/public.rs     |
         |  http/handlers/* + models/* + policies (HabitPolicy)                  |
         |  domain/* (Rust puro: schedule, streak, freeze, XP, agregações)       |
         |  console/mod.rs (Scheduler) + jobs/* (ApplyAutoFreezes, SendReminders)|
         +-----------------------------------------------------------------------+
                                            |
                                            v
                      SQLite (storage/app/traker.sqlite, WAL)
                                   ou PostgreSQL
```

## Desenvolvimento local e testes

Pré-requisitos: toolchain Rust definida em [`rust-toolchain.toml`](rust-toolchain.toml) (`1.100.1` com `rustfmt` e `clippy`) e Node.js `>= 20` (CI usa Node 22).

```sh
git clone https://github.com/in100tiva/traker-rs.git
cd traker-rs

cp .env.example .env
npm ci
npm run build

cargo run -- key:generate
cargo run -- migrate
cargo run
```

Para desenvolver o frontend com HMR do Vite (`http://localhost:5173` com proxy para `/api`, `/u` e `/health` em `127.0.0.1:8000`):

```sh
# Terminal 1
cargo run

# Terminal 2
npm run dev
```

Execute a suíte completa de testes e lint:

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked

npm run typecheck
npm run test
npm run build
```

## Variáveis de ambiente

Veja todas as opções anotadas em [`.env.example`](.env.example).

| Variável | Padrão | Descrição |
| --- | --- | --- |
| `APP_NAME` | `Traker` | Nome da aplicação e prefixo do cookie de sessão |
| `APP_ENV` | `local` (`production` no Docker) | Ambiente de execução (`local`, `testing`, `production`) |
| `APP_DEBUG` | `true` (`false` no Docker) | Páginas detalhadas de erro; mantenha `false` em produção |
| `APP_KEY` | — | Chave de criptografia (`base64:...`); gerada automaticamente no Docker se vazia |
| `APP_URL` | `http://localhost:8000` | URL base pública (`https://...` ativa cookies `Secure`) |
| `TRUSTED_HOSTS` | — | Hosts extras separados por vírgula em produção (`*` confia em qualquer host; loopback + host de `APP_URL` já são confiáveis) |
| `SERVER_HOST` / `SERVER_PORT` | `0.0.0.0` / `8000` | Endereço e porta do servidor HTTP |
| `DB_CONNECTION` | `sqlite` | Driver de banco (`sqlite` ou `postgres`) |
| `DATABASE_URL` | — | String de conexão (opcional no SQLite; ex. `postgres://user:pass@host:5432/traker`) |
| `ALLOW_REGISTRATION` | `true` | Permite cadastros (`false` retorna `403` em `POST /api/auth/register`) |
| `QUEUE_CONNECTION` | `database` | Backend de filas (`database`, `sync`, `discard`) |
| `MAIL_MAILER` | `log` | Envio de e-mails de lembrete (`log`, `resend`, `ses`) |

## Limites conhecidos

- **Arquitetura dos releases binários:** os releases automatizados empacotam `linux-x86_64`; outras arquiteturas utilizam Docker ou compilação local a partir do código-fonte.
- **Lembretes dependem de worker e scheduler:** `SendReminders` e `ApplyAutoFreezes` só executam com `queue:work` e `schedule:work` (ou cron rodando `schedule:run`) ativos, e `MAIL_MAILER=log` apenas registra e-mails em log até configurar `resend` ou `ses`.
- **App Android (`android/`):** o wrapper Capacitor 8 empacota os assets estáticos de `dist/`; configure `VITE_API_BASE_URL` e assinatura própria antes de publicar nas lojas (veja [docs/android.md](docs/android.md)).
- **Armazenamento SQLite em container:** o banco SQLite e o `.app_key` gerado ficam em `/app/storage/app`; garanta volume persistente nesse caminho em produção ou use PostgreSQL.

## Licença

[MIT](LICENSE) — © 2026 in100tiva & Traker Contributors
