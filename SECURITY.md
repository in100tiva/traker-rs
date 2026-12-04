# Política de Segurança

A segurança de quem auto-hospeda o **Traker** é prioridade. Agradecemos relatos responsáveis para corrigirmos falhas antes de qualquer divulgação pública.

## Como reportar uma vulnerabilidade

**Não abra uma issue pública** nem discuta falhas exploráveis em Pull Requests abertos.

1. Use o canal privado do GitHub: [Reportar vulnerabilidade em `in100tiva/traker-rs`](https://github.com/in100tiva/traker-rs/security/advisories/new) (aba **Security → Report a vulnerability**).
2. Caso o recurso não esteja disponível no fork/espelho, entre em contato diretamente com os mantenedores da organização `in100tiva` antes de publicar detalhes.

Inclua no relato, sempre que possível:

- Commit, tag ou versão afetada;
- Passo a passo mínimo para reproduzir (incluindo se ocorreu com SQLite ou PostgreSQL);
- Impacto observado e configuração envolvida (`ALLOW_REGISTRATION`, `TRUSTED_HOSTS`, proxy reverso, Docker etc.).

## O que esperar

- Confirmação de recebimento em até **7 dias**;
- Avaliação de severidade, plano de correção e crédito no advisory/release notes (caso desejado após a correção publicada);
- Correções são publicadas na branch `main` e em nova release assim que validadas.

## Escopo de interesse

- Bypass de autenticação de sessão, CSRF (`X-XSRF-TOKEN`) ou tokens PAT (`/api/v1/*`);
- Acesso indevido entre contas (IDOR em hábitos, completions, freezes, backups ou tokens);
- Exposição de perfis ou hábitos privados nos endpoints públicos `/u/{username}/...`;
- Injeção XSS/XML nos badges SVG públicos ou vazamento de `APP_KEY`/hashes/segredos em respostas ou logs;
- Falhas de validação ou SSRF em URLs de webhook/lembretes configuradas no scheduler;
- Bypass de `TrustHosts` ou manipulação de `X-Forwarded-*` em produção.

## Boas práticas para self-hosting

- Nunca rode em produção com `APP_DEBUG=true`;
- Mantenha uma `APP_KEY` única e aleatória (gerada automaticamente pelo `docker/entrypoint.sh` ou via `key:generate`);
- Após criar sua conta em instâncias pessoais, defina `ALLOW_REGISTRATION=false`;
- Defina `APP_URL=https://...` corretamente (e `TRUSTED_HOSTS` apenas se precisar responder em domínios extras além de `APP_URL` e loopback);
- Publique o servidor atrás de HTTPS (via proxy reverso como `cais`, Caddy ou Nginx) para que cookies de sessão sejam marcados como `Secure`.
