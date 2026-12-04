#!/bin/sh
set -e

mkdir -p /app/storage/app /app/storage/logs

APP_KEY_FILE="/app/storage/app/.app_key"
if [ -z "${APP_KEY:-}" ]; then
  if [ -s "$APP_KEY_FILE" ]; then
    APP_KEY="$(tr -d '\r\n' < "$APP_KEY_FILE")"
  else
    APP_KEY="$(/app/traker key:generate --show | tr -d '\r\n')"
    (umask 077 && printf '%s\n' "$APP_KEY" > "$APP_KEY_FILE")
    chmod 600 "$APP_KEY_FILE"
  fi
  export APP_KEY
fi

if [ "$#" -eq 0 ] || [ "${1:-}" = "serve" ]; then
  /app/traker migrate --force
fi

exec /app/traker "$@"
