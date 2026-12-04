## What changed

<!-- Summarize the change in 1-3 sentences. Link any related issue: "Closes #123" -->

## Change type

- [ ] Bug fix
- [ ] New feature
- [ ] Security
- [ ] Frontend UI
- [ ] Documentation
- [ ] CI / Docker / Build

## How it was tested

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked

npm run typecheck
npm run test
npm run build

docker compose config --quiet
```

## Checklist

- [ ] `cargo fmt --check`, `cargo clippy`, and `cargo test` pass
- [ ] `npm run typecheck`, `npm run test`, and `npm run build` pass
- [ ] Added or updated automated tests where applicable
- [ ] Updated affected documentation (`README.md`, `README.pt-BR.md`, or `docs/`)
- [ ] For frontend changes: attached UI screenshots in the PR description
- [ ] Confirmed no secrets, tokens, `APP_KEY`, or `.sqlite` files are in the diff

## Review notes

<!-- Design decisions, SQLite/PostgreSQL portability notes, or security considerations. -->
