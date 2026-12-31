// Generated from crates/absoluta-server/src/contract.rs.
// Candidate and unstable F6d.4 contract: 0.1.0-candidate.1 (f6d4-produtos-rpc-candidate-1).
// Local loopback RPC only. This is not a stable public API or npm package.

export interface Produto {
  id: number;
  nome: string;
  quantidade: number;
}

export type Result<T> = { ok: T } | { fail: string };
export type ProdutoListResult = Result<Produto[]>;

export type TransportErrorCode =
  | "local-only"
  | "input"
  | "route"
  | "method"
  | "media"
  | "request-limit"
  | "execution"
  | "internal"
  | "busy"
  | "not-ready"
  | "deadline"
  | "network"
  | "protocol";

export class TransportError extends Error {
  readonly status: number;
  readonly code: TransportErrorCode;

  constructor(status: number, code: TransportErrorCode, message: string) {
    super(message);
    this.name = "TransportError";
    this.status = status;
    this.code = code;
  }
}

export interface ProdutoClientOptions {
  baseUrl: string;
  fetch?: typeof fetch;
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function isProduto(value: unknown): value is Produto {
  return (
    isRecord(value) &&
    Object.keys(value).length === 3 &&
    Number.isSafeInteger(value.id) &&
    typeof value.nome === "string" &&
    Number.isSafeInteger(value.quantidade)
  );
}

function isProdutoList(value: unknown): value is Produto[] {
  return Array.isArray(value) && value.every(isProduto);
}

function isProdutoListResult(value: unknown): value is ProdutoListResult {
  if (!isRecord(value) || Object.keys(value).length !== 1) return false;
  if ("ok" in value) return isProdutoList(value.ok);
  return "fail" in value && typeof value.fail === "string";
}

export class ProdutoClient {
  readonly #baseUrl: string;
  readonly #fetch: typeof fetch;

  constructor(options: ProdutoClientOptions) {
    const url = new URL(options.baseUrl);
    const loopback =
      url.hostname === "127.0.0.1" || url.hostname === "localhost" || url.hostname === "[::1]";
    if (url.protocol !== "http:" || !loopback || url.username || url.password) {
      throw new TransportError(
        0,
        "protocol",
        "candidate client only accepts an http loopback baseUrl without credentials",
      );
    }
    this.#baseUrl = url.toString().replace(/\/$/, "");
    this.#fetch = options.fetch ?? fetch;
  }

  async #post(path: string, body: unknown): Promise<unknown> {
    let response: Response;
    try {
      response = await this.#fetch(`${this.#baseUrl}${path}`, {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify(body),
      });
    } catch (error) {
      throw new TransportError(
        0,
        "network",
        error instanceof Error ? error.message : "network failure",
      );
    }

    const text = await response.text();
    let value: unknown;
    try {
      value = JSON.parse(text) as unknown;
    } catch {
      throw new TransportError(response.status, "protocol", "response was not JSON");
    }

    if (!response.ok) {
      const code =
        isRecord(value) && typeof value.error === "string"
          ? (value.error as TransportErrorCode)
          : "protocol";
      throw new TransportError(response.status, code, `transport error ${response.status}: ${code}`);
    }
    return value;
  }

  async #result(path: string, body: unknown): Promise<ProdutoListResult> {
    const value = await this.#post(path, body);
    if (!isProdutoListResult(value)) {
      throw new TransportError(200, "protocol", "response did not match ProdutoListResult");
    }
    return value;
  }

  criar(produto: Produto): Promise<ProdutoListResult> {
    return this.#result("/produtos/criar", [produto]);
  }

  async listar(): Promise<Produto[]> {
    const value = await this.#post("/produtos/listar", []);
    if (!isProdutoList(value)) {
      throw new TransportError(200, "protocol", "response did not match Produto[]");
    }
    return value;
  }

  atualizar(produto: Produto): Promise<ProdutoListResult> {
    return this.#result("/produtos/atualizar", [produto]);
  }

  excluir(id: number): Promise<ProdutoListResult> {
    return this.#result("/produtos/excluir", [id]);
  }
}
