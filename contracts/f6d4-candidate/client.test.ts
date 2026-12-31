import assert from "node:assert/strict";

import { ProdutoClient, TransportError, type Produto } from "./client.ts";

const baseUrl = process.env.ABSOLUTA_CANDIDATE_BASE_URL;
if (!baseUrl) {
  throw new Error("ABSOLUTA_CANDIDATE_BASE_URL is required");
}

const client = new ProdutoClient({ baseUrl });
const caderno: Produto = { id: 1, nome: "caderno", quantidade: 4 };

assert.deepEqual(await client.listar(), []);
assert.deepEqual(await client.criar(caderno), { ok: [caderno] });
assert.deepEqual(await client.criar(caderno), { fail: "produto duplicado" });

const atualizado: Produto = { ...caderno, quantidade: 7 };
assert.deepEqual(await client.atualizar(atualizado), { ok: [atualizado] });
assert.deepEqual(await client.listar(), [atualizado]);
assert.deepEqual(await client.excluir(99), { fail: "produto nao encontrado" });
assert.deepEqual(await client.excluir(1), { ok: [] });
assert.deepEqual(await client.listar(), []);

const invalid = { id: 2, nome: "caneta" } as unknown as Produto;
await assert.rejects(
  () => client.criar(invalid),
  (error: unknown) =>
    error instanceof TransportError && error.status === 400 && error.code === "input",
);
assert.deepEqual(await client.listar(), []);

assert.throws(
  () => new ProdutoClient({ baseUrl: "https://example.com" }),
  (error: unknown) => error instanceof TransportError && error.code === "protocol",
);

console.log("PASS: F6d.4 candidate TypeScript client against real loopback fixture");
