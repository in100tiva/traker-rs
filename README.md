<div align="center">

# Traker

**Self-hosted Habit Tracker built with Laravel Rust — single-binary Rust backend, SQLite zero-config or PostgreSQL, embeddable GitHub README SVGs & PAT REST API.**

[Latest release](https://github.com/in100tiva/traker-rs/releases/latest) · [Português](README.pt-BR.md) · [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md) · [MIT License](LICENSE)

<img src="docs/preview.png" alt="Traker self-hosted habit tracker: Today view, Analytics heatmap and SVG badges" width="100%">

</div>

Traker brings deterministic Rust habit-tracking logic, a React + Tailwind CSS interface, zero-config SQLite (or PostgreSQL), background scheduling/queues, and live embeddable SVG badges into one lightweight self-hosted application powered by [`laravel-rust`](https://crates.io/crates/laravel-rust).

## Screenshots

| Today | Analytics | SVG Badges & PAT |
| :---: | :---: | :---: |
| <img src="docs/screenshots/today.png" alt="Today view with daily habit cards and active streaks" width="280"> | <img src="docs/screenshots/analytics.png" alt="Analytics view with 12-month heatmap and completion charts" width="280"> | <img src="docs/screenshots/integrations.png" alt="Profile dialog with public SVG URLs, PAT tokens and scheduler settings" width="280"> |

## Key features

- **Deterministic Rust domain (`src/domain/`):** pure streak, weekly goal streak, schedule bitmask (`Sun=0..Sat=6`), daily/weekly target, negative ("day without") habit, pause (`pausedAt`), and aggregation calculations.
- **Streak Freeze & Auto-Freeze:** monthly freeze quota per tier plus an optional hourly background job (`ApplyAutoFreezes`) that protects streaks of 3+ days.
- **XP, Levels & Milestones:** completion XP with streak bonus, milestone rewards (`3`, `7`, `14`, `30`, `60`, `100`, `180`, `365`, `730` days), XP ledger, and activity events.
- **Embeddable GitHub README SVGs:** opt-in public 12-month heatmaps and per-habit streak badges with `ETag` / `304 Not Modified` caching and strict XML escaping.
- **PAT REST API (`/api/v1/`):** SHA-256 hashed Personal Access Tokens (`trk_...`) for CLI scripts, shortcuts, and external automations.
- **Scheduler & Queues:** built-in `queue:work` and `schedule:work` (`schedule:run`) for auto-freezes and idempotent daily reminders (HTTP/ntfy webhook or e-mail).
- **JSON Backup (v1 & v2):** full export and transactional `replace` / `merge` import supporting both legacy v1 local-first exports and v2 backups.
- **Multi-user or Locked Instance:** toggle `ALLOW_REGISTRATION=true|false` at any time.
- **PWA & Android (Capacitor 8):** web manifest, Service Worker, self-hosted fonts, and native Android project in [docs/android.md](docs/android.md).

## Embeddable GitHub README Badges

<img src="docs/screenshots/svg-badges.png" width="720" alt="Live dark-theme SVG heatmap and habit streak card">

Enable **Public profile** in your profile settings (and toggle **Public habit** for individual habit cards), then embed dynamic SVGs in any Markdown file:

```markdown
![Traker Habits Heatmap](https://traker.example.com/u/<username>/heatmap.svg?theme=dark)

![Habit Streak](https://traker.example.com/u/<username>/habits/<slug>.svg?theme=dark)
```

- **Routes:** `GET /u/{username}/heatmap.svg?theme=dark|light` and `GET /u/{username}/habits/{slug}.svg?theme=dark|light`.
- **Privacy by default:** both endpoints return `404` unless `isPublicProfile` is enabled (and `isPublic` is enabled and unarchived for individual habit badges).
- **Caching & safety:** responds with `content-type: image/svg+xml; charset=utf-8`, `cache-control: public, max-age=300, stale-while-revalidate=600`, `x-content-type-options: nosniff`, `etag`, and `304 Not Modified` on matching `If-None-Match`.

## One-command self-hosting

### 1. Docker Compose (zero-config SQLite)

```sh
docker compose up -d
```

Open **`http://localhost:8000`**.

`docker/entrypoint.sh` handles first-boot setup automatically:

- Ensures `/app/storage/app` and `/app/storage/logs` exist inside the persistent `traker_data` volume;
- Generates and persists `APP_KEY` in `/app/storage/app/.app_key` (`chmod 600`) when `APP_KEY` is unset;
- Runs `/app/traker migrate --force` before starting the HTTP server;
- Exposes `/health` for container health checks.

To enable background workers (`traker-worker`), scheduled tasks (`traker-scheduler`), or **PostgreSQL**, uncomment the corresponding blocks in [`docker-compose.yml`](docker-compose.yml) and run `docker compose up -d`.

### 2. Deploy to a VPS with [`cais`](https://github.com/in100tiva/cais)

The repository includes a multi-stage `Dockerfile` running as a non-root user (`traker`) with a built-in `/health` check on port `8000`. On a VPS running `cais`, you get automated Docker builds, zero-downtime swaps, and automatic Let's Encrypt HTTPS:

```sh
# Over an SSH tunnel to the cais admin API (127.0.0.1:8700)
curl -s -H "Authorization: Bearer $CAIS_TOKEN" -H 'Content-Type: application/json' \
  -X POST http://127.0.0.1:8700/api/apps \
  -d '{
    "name": "traker",
    "git_url": "https://github.com/in100tiva/traker-rs.git",
    "port": 8000,
    "domain": "traker.example.com",
    "auto_deploy": true,
    "env": {
      "APP_ENV": "production",
      "APP_DEBUG": "false",
      "APP_URL": "https://traker.example.com",
      "DB_CONNECTION": "sqlite",
      "SESSION_DRIVER": "database",
      "CACHE_STORE": "database",
      "QUEUE_CONNECTION": "database"
    }
  }'

curl -s -H "Authorization: Bearer $CAIS_TOKEN" -X POST http://127.0.0.1:8700/api/apps/1/deploy
```

> **Persistence note:** when deploying with SQLite, mount a persistent volume at `/app/storage/app` so `traker.sqlite` and `.app_key` survive redeploys, or point `DB_CONNECTION=postgres` + `DATABASE_URL=postgres://...` to PostgreSQL and set `APP_KEY` explicitly.

### 3. Prebuilt release binary (Linux x86_64)

Download `traker-rs-linux-x86_64.tar.gz` and `SHA256SUMS.txt` from [Latest release](https://github.com/in100tiva/traker-rs/releases/latest):

```sh
sha256sum -c SHA256SUMS.txt
tar -xzf traker-rs-linux-x86_64.tar.gz
cd traker-rs
cp .env.example .env
./traker key:generate
./traker migrate --force
./traker
```

## PAT REST API (`/api/v1/`)

Create a Personal Access Token (`trk_...`) in **Profile → Integrações** (backed by `GET/POST /api/tokens` and `DELETE /api/tokens/{id}` with SHA-256 storage), then call the stateless API:

```sh
export TRAKER_URL="http://localhost:8000"
export TRAKER_TOKEN="trk_your_token_here"

# 1. List active habits with computed streaks
curl -sS -H "Authorization: Bearer $TRAKER_TOKEN" \
  "$TRAKER_URL/api/v1/habits"

# 2. Record today's check-in (optional JSON body: date, count, note)
curl -sS -X POST \
  -H "Authorization: Bearer $TRAKER_TOKEN" \
  -H "Content-Type: application/json" \
  -d '{"note":"Completed via CLI"}' \
  "$TRAKER_URL/api/v1/habits/1/check-in"

# 3. Inspect a habit's streak summary
curl -sS -H "Authorization: Bearer $TRAKER_TOKEN" \
  "$TRAKER_URL/api/v1/habits/1/streak"
```

## Scheduler, Queues & JSON Backup (v1/v2)

- **Scheduler & Queues (`src/console/mod.rs`, `src/jobs/`):**
  - `ApplyAutoFreezes` runs hourly (`schedule.job(ApplyAutoFreezes).hourly()`), consuming a monthly freeze only when `autoFreezeEnabled` is on, `streak_before_gap >= 3`, and quota remains, with idempotent `(habit_id, used_at)` handling.
  - `SendReminders` runs every 15 minutes (`schedule.job(SendReminders).every_fifteen_minutes()`), deduplicated once per day via `reminder_deliveries` and supporting webhook HTTP POST (`ntfy`/custom URL, 5s timeout) and e-mail (`laravel::mail`).
  - Run `traker queue:work` alongside `traker schedule:work` (or a system cron calling `traker schedule:run` every minute).
- **Backup JSON (`GET /api/backup/export`, `POST /api/backup/import`):**
  - Exports version 2 JSON (`habits`, `completions`, `settings`, `xpLog`, `events`, `freezes`).
  - Imports both legacy v1 (local-first) and v2 payloads in `replace` or `merge` mode inside a single database transaction, remapping legacy string/numeric IDs.

## Architecture

```text
  Browser SPA / PWA / Android       CLI / Automations         GitHub README / Browsers
  (React + Tailwind + Recharts)     (Bearer trk_...)          (Public opt-in badges)
                |                          |                             |
                | /api/* (Session+CSRF)    | /api/v1/* (PAT)             | /u/{user}/*.svg
                v                          v                             v
         +-----------------------------------------------------------------------+
         |                    traker binary (laravel-rust 0.1.6)                 |
         |  routes/web.rs  |  routes/api.rs (ApiTokens)  |  routes/public.rs     |
         |  http/handlers/* + models/* + policies (HabitPolicy)                  |
         |  domain/* (pure Rust: schedule, streak, freeze, XP, aggregations)     |
         |  console/mod.rs (Scheduler) + jobs/* (ApplyAutoFreezes, SendReminders)|
         +-----------------------------------------------------------------------+
                                            |
                                            v
                      SQLite (storage/app/traker.sqlite, WAL)
                                   or PostgreSQL
```

## Local development & tests

Prerequisites: Rust toolchain from [`rust-toolchain.toml`](rust-toolchain.toml) (`1.100.1` with `rustfmt` and `clippy`) and Node.js `>= 20` (CI runs Node 22).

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

For hot-reload frontend development (`http://localhost:5173` proxying `/api`, `/u`, and `/health` to `127.0.0.1:8000`):

```sh
# Terminal 1
cargo run

# Terminal 2
npm run dev
```

Run the full test & lint suite:

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked

npm run typecheck
npm run test
npm run build
```

## Environment variables

See [`.env.example`](.env.example) for the complete annotated file.

| Variable | Default | Description |
| --- | --- | --- |
| `APP_NAME` | `Traker` | Application name and session cookie prefix |
| `APP_ENV` | `local` (`production` in Docker) | Runtime environment (`local`, `testing`, `production`) |
| `APP_DEBUG` | `true` (`false` in Docker) | Detailed error pages; keep `false` in production |
| `APP_KEY` | — | Encryption key (`base64:...`); auto-persisted in Docker if empty |
| `APP_URL` | `http://localhost:8000` | Public base URL (`https://...` enables `Secure` cookies) |
| `TRUSTED_HOSTS` | — | Extra comma-separated `Host` headers in production (`*` trusts any; loopback + `APP_URL` host are always trusted) |
| `SERVER_HOST` / `SERVER_PORT` | `0.0.0.0` / `8000` | HTTP bind address and port |
| `DB_CONNECTION` | `sqlite` | Database driver (`sqlite` or `postgres`) |
| `DATABASE_URL` | — | Connection string (optional for SQLite; e.g. `postgres://user:pass@host:5432/traker`) |
| `ALLOW_REGISTRATION` | `true` | Enables public sign-ups (`false` returns `403` on `POST /api/auth/register`) |
| `QUEUE_CONNECTION` | `database` | Queue backend (`database`, `sync`, `discard`) |
| `MAIL_MAILER` | `log` | Reminder mailer (`log`, `resend`, `ses`) |

## Honest limits

- **Release binary target:** automated GitHub Releases currently build `linux-x86_64`; other architectures use Docker or local builds from source.
- **Reminders require background processes:** `SendReminders` and `ApplyAutoFreezes` only run when `queue:work` and `schedule:work` (or a cron running `schedule:run`) are active, and `MAIL_MAILER=log` writes reminder e-mails to logs until you configure `resend` or `ses`.
- **Android wrapper (`android/`):** Capacitor 8 builds against static assets in `dist/`; configure `VITE_API_BASE_URL` and signing keys separately before store distribution (see [docs/android.md](docs/android.md)).
- **SQLite container storage:** SQLite data and the auto-generated `.app_key` live under `/app/storage/app`; ensure that directory is backed by a persistent volume in production or switch to PostgreSQL.

## License

[MIT](LICENSE) — © 2026 in100tiva & Traker Contributors
