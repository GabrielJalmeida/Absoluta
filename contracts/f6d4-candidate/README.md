# Contrato candidato F6d.4

Artefatos gerados a partir de `crates/absoluta-server/src/contract.rs`:

- `openapi.json` — OpenAPI 3.1.0 candidato e instável do RPC local de Produto.
- `client.ts` — cliente TypeScript candidato, somente loopback.
- `client.test.ts` — teste contra a fixture real em loopback.

Não edite `openapi.json` ou `client.ts` à mão. Regenere com:

```powershell
cargo run -p absoluta-server --example candidate_contract --locked -- openapi
cargo run -p absoluta-server --example candidate_contract --locked -- client
```

Detalhes, limites e veredito G5a:
`docs/backend/F6D_4_CANDIDATE_CONTRACT.md`.
