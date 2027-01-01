//! F6d.4 candidate contract generated from the trusted Rust manifest.
//!
//! This is deliberately not a stable public API, REST contract, language
//! syntax or authorization to expose the fixture outside loopback. The
//! manifest below is the same one checked at gateway boot; OpenAPI and the
//! TypeScript client are generated from it so versioned artifacts cannot
//! silently diverge from the routes the fixture actually serves.

use absoluta_core::backend_compound::DataKind;
use absoluta_core::backend_contract::ScalarKind;
use serde_json::{Map, Value, json};

use crate::domain::{
    AtomSpec, DomainManifestRoute, DomainOperation, FieldSpec, KindSpec, ModelSpec, ReturnSpec,
};

pub const CANDIDATE_CONTRACT_VERSION: &str = "0.1.0-candidate.1";
pub const CANDIDATE_CONTRACT_ID: &str = "f6d4-produtos-rpc-candidate-1";

const PRODUCT: ModelSpec<'static> = ModelSpec {
    name: "estoque.Produto",
    fields: &[
        ("id", FieldSpec::Data(DataKind::Scalar(ScalarKind::Int))),
        ("nome", FieldSpec::Data(DataKind::Scalar(ScalarKind::Text))),
        (
            "quantidade",
            FieldSpec::Data(DataKind::Scalar(ScalarKind::Int)),
        ),
    ],
};
const CLIENT: ModelSpec<'static> = ModelSpec {
    name: "estoque.Cliente",
    fields: &[("nome", FieldSpec::Data(DataKind::Scalar(ScalarKind::Text)))],
};
const OPTIONAL_TEXT: FieldSpec<'static> = FieldSpec::Data(DataKind::Scalar(ScalarKind::Text));
const OPTIONAL_PRODUCT: FieldSpec<'static> = FieldSpec::Model(PRODUCT);
const OPTIONAL_PRODUCT_LIST: FieldSpec<'static> = FieldSpec::ModelList(PRODUCT);
const ORDER: ModelSpec<'static> = ModelSpec {
    name: "estoque.Pedido",
    fields: &[
        ("cliente", FieldSpec::Model(CLIENT)),
        ("itens", FieldSpec::ModelList(PRODUCT)),
        ("observacao", FieldSpec::Optional(&OPTIONAL_TEXT)),
        ("principal", FieldSpec::Optional(&OPTIONAL_PRODUCT)),
        ("brindes", FieldSpec::Optional(&OPTIONAL_PRODUCT_LIST)),
    ],
};
const ORDER_VALUE: KindSpec<'static> = KindSpec::Atom(AtomSpec::Model(ORDER));
const PRODUCT_ERROR: ModelSpec<'static> = ModelSpec {
    name: "estoque.ErroProduto",
    fields: &[
        (
            "codigo",
            FieldSpec::Data(DataKind::Scalar(ScalarKind::Text)),
        ),
        (
            "mensagem",
            FieldSpec::Data(DataKind::Scalar(ScalarKind::Text)),
        ),
    ],
};
const RESULT_NOMINAL_ERROR: KindSpec<'static> = KindSpec::Result {
    success: AtomSpec::ModelList(PRODUCT),
    failure: AtomSpec::Model(PRODUCT_ERROR),
};
const PRODUCT_VALUE: KindSpec<'static> = KindSpec::Atom(AtomSpec::Model(PRODUCT));
const CATALOG: KindSpec<'static> = KindSpec::Atom(AtomSpec::ModelList(PRODUCT));
const OPTIONAL: KindSpec<'static> = KindSpec::Optional(AtomSpec::Model(PRODUCT));
const RESULT_LIST: KindSpec<'static> = KindSpec::Result {
    success: AtomSpec::ModelList(PRODUCT),
    failure: AtomSpec::Data(DataKind::Scalar(ScalarKind::Text)),
};
const RESULT_PRODUCT: KindSpec<'static> = KindSpec::Result {
    success: AtomSpec::Model(PRODUCT),
    failure: AtomSpec::Data(DataKind::Scalar(ScalarKind::Text)),
};
const INT: KindSpec<'static> = KindSpec::Atom(AtomSpec::Data(DataKind::Scalar(ScalarKind::Int)));

/// Complete domain fixture manifest. Stateless routes are internal codec
/// probes and are intentionally excluded from the candidate contract; only
/// stateful Produto CRUD operations are published as candidate operations.
pub(crate) const DOMAIN_ROUTES: [DomainManifestRoute<'static>; 11] = [
    DomainManifestRoute {
        path: "/produto",
        caller: "estoque",
        target: "estoque",
        root: "produto",
        parameters: &[PRODUCT_VALUE],
        result: ReturnSpec::Value(PRODUCT_VALUE),
        operation: DomainOperation::Stateless,
    },
    DomainManifestRoute {
        path: "/catalogo",
        caller: "estoque",
        target: "estoque",
        root: "catalogo",
        parameters: &[CATALOG],
        result: ReturnSpec::Value(CATALOG),
        operation: DomainOperation::Stateless,
    },
    DomainManifestRoute {
        path: "/consulta",
        caller: "estoque",
        target: "estoque",
        root: "consulta",
        parameters: &[OPTIONAL],
        result: ReturnSpec::Value(OPTIONAL),
        operation: DomainOperation::Stateless,
    },
    DomainManifestRoute {
        path: "/resultado",
        caller: "estoque",
        target: "estoque",
        root: "resultado",
        parameters: &[RESULT_LIST],
        result: ReturnSpec::Value(RESULT_LIST),
        operation: DomainOperation::Stateless,
    },
    DomainManifestRoute {
        path: "/estoque",
        caller: "estoque",
        target: "estoque",
        root: "verificar",
        parameters: &[PRODUCT_VALUE],
        result: ReturnSpec::Value(RESULT_PRODUCT),
        operation: DomainOperation::Stateless,
    },
    DomainManifestRoute {
        path: "/pedido",
        caller: "estoque",
        target: "estoque",
        root: "pedido",
        parameters: &[ORDER_VALUE],
        result: ReturnSpec::Value(ORDER_VALUE),
        operation: DomainOperation::Stateless,
    },
    DomainManifestRoute {
        path: "/resultado-erro",
        caller: "estoque",
        target: "estoque",
        root: "resultado_erro",
        parameters: &[RESULT_NOMINAL_ERROR],
        result: ReturnSpec::Value(RESULT_NOMINAL_ERROR),
        operation: DomainOperation::Stateless,
    },
    DomainManifestRoute {
        path: "/produtos/criar",
        caller: "estoque",
        target: "estoque",
        root: "criar",
        parameters: &[CATALOG, PRODUCT_VALUE],
        result: ReturnSpec::Value(RESULT_LIST),
        operation: DomainOperation::Transition,
    },
    DomainManifestRoute {
        path: "/produtos/listar",
        caller: "estoque",
        target: "estoque",
        root: "listar",
        parameters: &[CATALOG],
        result: ReturnSpec::Value(CATALOG),
        operation: DomainOperation::SnapshotList,
    },
    DomainManifestRoute {
        path: "/produtos/atualizar",
        caller: "estoque",
        target: "estoque",
        root: "atualizar",
        parameters: &[CATALOG, PRODUCT_VALUE],
        result: ReturnSpec::Value(RESULT_LIST),
        operation: DomainOperation::Transition,
    },
    DomainManifestRoute {
        path: "/produtos/excluir",
        caller: "estoque",
        target: "estoque",
        root: "excluir",
        parameters: &[CATALOG, INT],
        result: ReturnSpec::Value(RESULT_LIST),
        operation: DomainOperation::Transition,
    },
];

const TRANSPORT_ERRORS: &[(&str, u16)] = &[
    ("local-only", 400),
    ("input", 400),
    ("route", 404),
    ("method", 405),
    ("media", 415),
    ("request-limit", 413),
    ("execution", 422),
    ("internal", 500),
    ("busy", 503),
    ("not-ready", 503),
    ("deadline", 504),
];

pub fn candidate_routes() -> Vec<&'static DomainManifestRoute<'static>> {
    DOMAIN_ROUTES
        .iter()
        .filter(|route| route.operation != DomainOperation::Stateless)
        .collect()
}

fn component_name(model: ModelSpec<'_>) -> &str {
    model.name.rsplit('.').next().unwrap_or(model.name)
}

fn scalar_schema(kind: ScalarKind) -> Value {
    match kind {
        ScalarKind::Int => json!({"type": "integer", "format": "int64"}),
        ScalarKind::Float => json!({"type": "number", "format": "double"}),
        ScalarKind::Text => json!({"type": "string"}),
        ScalarKind::Bool => json!({"type": "boolean"}),
    }
}

fn data_schema(kind: DataKind) -> Value {
    match kind {
        DataKind::Scalar(kind) => scalar_schema(kind),
        DataKind::List(kind) => json!({"type": "array", "items": scalar_schema(kind)}),
    }
}

fn atom_schema(atom: AtomSpec<'_>) -> Value {
    match atom {
        AtomSpec::Data(kind) => data_schema(kind),
        AtomSpec::Model(model) => {
            json!({"$ref": format!("#/components/schemas/{}", component_name(model))})
        }
        AtomSpec::ModelList(model) => json!({
            "type": "array",
            "items": {"$ref": format!("#/components/schemas/{}", component_name(model))}
        }),
    }
}

fn kind_schema(kind: KindSpec<'_>) -> Value {
    match kind {
        KindSpec::Atom(atom) => atom_schema(atom),
        KindSpec::Optional(atom) => json!({"anyOf": [atom_schema(atom), {"type": "null"}]}),
        KindSpec::Result { success, failure } => json!({
            "oneOf": [
                {
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["ok"],
                    "properties": {"ok": atom_schema(success)}
                },
                {
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["fail"],
                    "properties": {"fail": atom_schema(failure)}
                }
            ]
        }),
    }
}

fn field_schema(field: FieldSpec<'_>) -> Value {
    match field {
        FieldSpec::Data(kind) => data_schema(kind),
        FieldSpec::Model(model) => {
            json!({"$ref": format!("#/components/schemas/{}", component_name(model))})
        }
        FieldSpec::ModelList(model) => json!({
            "type": "array",
            "items": {"$ref": format!("#/components/schemas/{}", component_name(model))}
        }),
        FieldSpec::Optional(payload) => {
            json!({"anyOf": [field_schema(*payload), {"type": "null"}]})
        }
    }
}

fn collect_field_models<'a>(field: FieldSpec<'a>, models: &mut Vec<ModelSpec<'a>>) {
    match field {
        FieldSpec::Data(_) => {}
        FieldSpec::Model(model) | FieldSpec::ModelList(model) => collect_model(model, models),
        FieldSpec::Optional(payload) => collect_field_models(*payload, models),
    }
}

fn collect_model<'a>(model: ModelSpec<'a>, models: &mut Vec<ModelSpec<'a>>) {
    if models.iter().any(|known| known.name == model.name) {
        return;
    }
    models.push(model);
    for (_, field) in model.fields {
        collect_field_models(*field, models);
    }
}

fn collect_atom_models<'a>(atom: AtomSpec<'a>, models: &mut Vec<ModelSpec<'a>>) {
    match atom {
        AtomSpec::Data(_) => {}
        AtomSpec::Model(model) | AtomSpec::ModelList(model) => collect_model(model, models),
    }
}

fn collect_kind_models<'a>(kind: KindSpec<'a>, models: &mut Vec<ModelSpec<'a>>) {
    match kind {
        KindSpec::Atom(atom) | KindSpec::Optional(atom) => collect_atom_models(atom, models),
        KindSpec::Result { success, failure } => {
            collect_atom_models(success, models);
            collect_atom_models(failure, models);
        }
    }
}

fn candidate_models() -> Vec<ModelSpec<'static>> {
    let mut models = Vec::new();
    for route in candidate_routes() {
        for parameter in wire_parameters(route) {
            collect_kind_models(*parameter, &mut models);
        }
        if let ReturnSpec::Value(kind) = route.result {
            collect_kind_models(kind, &mut models);
        }
    }
    models
}

fn model_schema(model: ModelSpec<'_>) -> Value {
    let required: Vec<Value> = model
        .fields
        .iter()
        .map(|(name, _)| Value::String((*name).to_owned()))
        .collect();
    let mut properties = Map::new();
    for (name, kind) in model.fields {
        properties.insert((*name).to_owned(), field_schema(*kind));
    }
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": required,
        "properties": properties
    })
}

fn wire_parameters<'a>(route: &'a DomainManifestRoute<'a>) -> &'a [KindSpec<'a>] {
    match route.operation {
        DomainOperation::Stateless => route.parameters,
        // The first checked parameter is the host-owned snapshot. It is
        // never supplied by the client and must not appear on the wire.
        DomainOperation::Transition => &route.parameters[1..],
        DomainOperation::SnapshotList => &[],
    }
}

fn tuple_schema(parameters: &[KindSpec<'_>]) -> Value {
    json!({
        "type": "array",
        "prefixItems": parameters.iter().map(|kind| kind_schema(*kind)).collect::<Vec<_>>(),
        "items": false,
        "minItems": parameters.len(),
        "maxItems": parameters.len()
    })
}

fn return_schema(route: &DomainManifestRoute<'_>) -> Value {
    match route.result {
        ReturnSpec::Unit => json!({"type": "null"}),
        ReturnSpec::Value(kind) => kind_schema(kind),
    }
}

fn operation_id(root: &str) -> &'static str {
    match root {
        "criar" => "criarProdutoCandidate",
        "listar" => "listarProdutosCandidate",
        "atualizar" => "atualizarProdutoCandidate",
        "excluir" => "excluirProdutoCandidate",
        _ => "candidateOperation",
    }
}

fn summary(root: &str) -> &'static str {
    match root {
        "criar" => "Criar produto no snapshot em memória",
        "listar" => "Listar o snapshot consistente de produtos",
        "atualizar" => "Atualizar produto pelo id no snapshot em memória",
        "excluir" => "Excluir produto pelo id do snapshot em memória",
        _ => "Operação candidata",
    }
}

fn request_example(root: &str) -> Value {
    match root {
        "criar" => json!([{"id": 1, "nome": "caderno", "quantidade": 4}]),
        "atualizar" => json!([{"id": 1, "nome": "caderno", "quantidade": 7}]),
        "excluir" => json!([1]),
        _ => json!([]),
    }
}

fn success_example(root: &str) -> Value {
    match root {
        "criar" => json!({"ok": [{"id": 1, "nome": "caderno", "quantidade": 4}]}),
        "listar" => json!([{"id": 1, "nome": "caderno", "quantidade": 4}]),
        "atualizar" => json!({"ok": [{"id": 1, "nome": "caderno", "quantidade": 7}]}),
        "excluir" => json!({"ok": []}),
        _ => Value::Null,
    }
}

fn error_responses() -> Map<String, Value> {
    let mut statuses: Vec<u16> = Vec::new();
    for (_, status) in TRANSPORT_ERRORS {
        if !statuses.contains(status) {
            statuses.push(*status);
        }
    }
    statuses.sort_unstable();
    let mut responses = Map::new();
    for status in statuses {
        let codes: Vec<Value> = TRANSPORT_ERRORS
            .iter()
            .filter(|(_, candidate)| *candidate == status)
            .map(|(code, _)| Value::String((*code).to_owned()))
            .collect();
        responses.insert(
            status.to_string(),
            json!({
                "description": "Erro de transporte/execução redigido; não é fail de domínio.",
                "content": {
                    "application/json": {
                        "schema": {
                            "type": "object",
                            "additionalProperties": false,
                            "required": ["error"],
                            "properties": {
                                "error": {"type": "string", "enum": codes}
                            }
                        }
                    }
                }
            }),
        );
    }
    responses
}

pub fn candidate_openapi_json() -> String {
    let mut paths = Map::new();
    paths.insert(
        "/health".to_owned(),
        json!({
            "get": {
                "operationId": "healthCandidate",
                "summary": "Saúde da fixture local",
                "responses": {
                    "200": {
                        "description": "Fixture pronta.",
                        "content": {
                            "application/json": {
                                "schema": {"$ref": "#/components/schemas/Health"},
                                "example": {"status": "ok"}
                            }
                        }
                    }
                }
            }
        }),
    );

    for route in candidate_routes() {
        let mut success_content = Map::new();
        success_content.insert("schema".to_owned(), return_schema(route));
        if route.operation == DomainOperation::Transition {
            success_content.insert(
                "examples".to_owned(),
                json!({
                    "ok": {
                        "summary": "Snapshot publicado",
                        "value": success_example(route.root)
                    },
                    "fail": {
                        "summary": "Falha de domínio; snapshot anterior intacto",
                        "value": {"fail": "produto duplicado"}
                    }
                }),
            );
        } else {
            success_content.insert("example".to_owned(), success_example(route.root));
        }

        let mut responses = Map::new();
        responses.insert(
            "200".to_owned(),
            json!({
                "description": "Resultado da operação. Nas escritas, fail de domínio também é HTTP 200 e não publica snapshot.",
                "content": {"application/json": Value::Object(success_content)}
            }),
        );
        responses.extend(error_responses());

        paths.insert(
            route.path.to_owned(),
            json!({
                "post": {
                    "operationId": operation_id(route.root),
                    "summary": summary(route.root),
                    "description": "RPC local posicional candidato. Binding somente no corpo JSON; path/query/header não são contrato nesta fatia. O snapshot do host nunca é fornecido pelo cliente.",
                    "requestBody": {
                        "required": true,
                        "content": {
                            "application/json": {
                                "schema": tuple_schema(wire_parameters(route)),
                                "example": request_example(route.root)
                            }
                        }
                    },
                    "responses": responses
                }
            }),
        );
    }

    let mut schemas = Map::new();
    for model in candidate_models() {
        schemas.insert(component_name(model).to_owned(), model_schema(model));
    }
    schemas.insert("ProdutoList".to_owned(), kind_schema(CATALOG));
    schemas.insert("ProdutoListResult".to_owned(), kind_schema(RESULT_LIST));
    schemas.insert(
        "Health".to_owned(),
        json!({
            "type": "object",
            "additionalProperties": false,
            "required": ["status"],
            "properties": {
                "status": {"type": "string", "const": "ok"}
            }
        }),
    );
    let transport_codes: Vec<Value> = TRANSPORT_ERRORS
        .iter()
        .map(|(code, _)| Value::String((*code).to_owned()))
        .collect();
    schemas.insert(
        "TransportError".to_owned(),
        json!({
            "type": "object",
            "additionalProperties": false,
            "required": ["error"],
            "properties": {
                "error": {"type": "string", "enum": transport_codes}
            }
        }),
    );
    let document = json!({
        "openapi": "3.1.0",
        "info": {
            "title": "Absoluta Produto RPC — contrato candidato F6d.4",
            "version": CANDIDATE_CONTRACT_VERSION,
            "description": "Contrato candidato e instável sobre a fixture RPC local. Não é REST, não é API pública estável e não autoriza exposição fora de loopback, autenticação ou persistência. Rotas stateless de probe do codec ficam fora deste contrato."
        },
        "x-absoluta-contract-id": CANDIDATE_CONTRACT_ID,
        "x-absoluta-contract-status": "candidate-unstable",
        "x-absoluta-binding": "json-body-positional-tuple",
        "x-absoluta-source": "crates/absoluta-server/src/contract.rs DOMAIN_ROUTES checked at boot",
        "servers": [{
            "url": "http://127.0.0.1:{port}",
            "description": "Fixture efêmera somente em IPv4 loopback; sem auth e sem listener externo.",
            "variables": {
                "port": {
                    "default": "0",
                    "description": "Porta efêmera impressa pela fixture local."
                }
            }
        }],
        "paths": paths,
        "components": {
            "schemas": Value::Object(schemas)
        }
    });
    let mut rendered = serde_json::to_string_pretty(&document)
        .expect("candidate OpenAPI contains only JSON values");
    rendered.push('\n');
    rendered
}

fn json_string(value: &str) -> String {
    serde_json::to_string(value).expect("string is JSON serializable")
}

fn ts_scalar(kind: ScalarKind) -> &'static str {
    match kind {
        ScalarKind::Int | ScalarKind::Float => "number",
        ScalarKind::Text => "string",
        ScalarKind::Bool => "boolean",
    }
}

fn ts_data(kind: DataKind) -> String {
    match kind {
        DataKind::Scalar(kind) => ts_scalar(kind).to_owned(),
        DataKind::List(kind) => format!("{}[]", ts_scalar(kind)),
    }
}

fn ts_field(field: FieldSpec<'_>) -> String {
    match field {
        FieldSpec::Data(kind) => ts_data(kind),
        FieldSpec::Model(model) => component_name(model).to_owned(),
        FieldSpec::ModelList(model) => format!("{}[]", component_name(model)),
        FieldSpec::Optional(payload) => format!("{} | null", ts_field(*payload)),
    }
}

fn ts_interfaces(models: &[ModelSpec<'_>]) -> String {
    models
        .iter()
        .map(|model| {
            let fields = model
                .fields
                .iter()
                .map(|(name, kind)| format!("  {name}: {};", ts_field(*kind)))
                .collect::<Vec<_>>()
                .join("\n");
            format!(
                "export interface {} {{\n{fields}\n}}",
                component_name(*model)
            )
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

pub fn candidate_typescript_client() -> String {
    let interfaces = ts_interfaces(&candidate_models());
    let codes = TRANSPORT_ERRORS
        .iter()
        .map(|(code, _)| format!("  | {}", json_string(code)))
        .collect::<Vec<_>>()
        .join("\n");
    let route_path = |root: &str| {
        candidate_routes()
            .into_iter()
            .find(|route| route.root == root)
            .map(|route| route.path)
            .unwrap_or("")
    };

    format!(
        r#"// Generated from crates/absoluta-server/src/contract.rs.
// Candidate and unstable F6d.4 contract: {version} ({id}).
// Local loopback RPC only. This is not a stable public API or npm package.

{interfaces}

export type Result<T> = {{ ok: T }} | {{ fail: string }};
export type ProdutoListResult = Result<Produto[]>;

export type TransportErrorCode =
{codes}
  | "network"
  | "protocol";

export class TransportError extends Error {{
  readonly status: number;
  readonly code: TransportErrorCode;

  constructor(status: number, code: TransportErrorCode, message: string) {{
    super(message);
    this.name = "TransportError";
    this.status = status;
    this.code = code;
  }}
}}

export interface ProdutoClientOptions {{
  baseUrl: string;
  fetch?: typeof fetch;
}}

function isRecord(value: unknown): value is Record<string, unknown> {{
  return typeof value === "object" && value !== null && !Array.isArray(value);
}}

function isProduto(value: unknown): value is Produto {{
  return (
    isRecord(value) &&
    Object.keys(value).length === 3 &&
    Number.isSafeInteger(value.id) &&
    typeof value.nome === "string" &&
    Number.isSafeInteger(value.quantidade)
  );
}}

function isProdutoList(value: unknown): value is Produto[] {{
  return Array.isArray(value) && value.every(isProduto);
}}

function isProdutoListResult(value: unknown): value is ProdutoListResult {{
  if (!isRecord(value) || Object.keys(value).length !== 1) return false;
  if ("ok" in value) return isProdutoList(value.ok);
  return "fail" in value && typeof value.fail === "string";
}}

export class ProdutoClient {{
  readonly #baseUrl: string;
  readonly #fetch: typeof fetch;

  constructor(options: ProdutoClientOptions) {{
    const url = new URL(options.baseUrl);
    const loopback =
      url.hostname === "127.0.0.1" || url.hostname === "localhost" || url.hostname === "[::1]";
    if (url.protocol !== "http:" || !loopback || url.username || url.password) {{
      throw new TransportError(
        0,
        "protocol",
        "candidate client only accepts an http loopback baseUrl without credentials",
      );
    }}
    this.#baseUrl = url.toString().replace(/\/$/, "");
    this.#fetch = options.fetch ?? fetch;
  }}

  async #post(path: string, body: unknown): Promise<unknown> {{
    let response: Response;
    try {{
      response = await this.#fetch(`${{this.#baseUrl}}${{path}}`, {{
        method: "POST",
        headers: {{ "content-type": "application/json" }},
        body: JSON.stringify(body),
      }});
    }} catch (error) {{
      throw new TransportError(
        0,
        "network",
        error instanceof Error ? error.message : "network failure",
      );
    }}

    const text = await response.text();
    let value: unknown;
    try {{
      value = JSON.parse(text) as unknown;
    }} catch {{
      throw new TransportError(response.status, "protocol", "response was not JSON");
    }}

    if (!response.ok) {{
      const code =
        isRecord(value) && typeof value.error === "string"
          ? (value.error as TransportErrorCode)
          : "protocol";
      throw new TransportError(response.status, code, `transport error ${{response.status}}: ${{code}}`);
    }}
    return value;
  }}

  async #result(path: string, body: unknown): Promise<ProdutoListResult> {{
    const value = await this.#post(path, body);
    if (!isProdutoListResult(value)) {{
      throw new TransportError(200, "protocol", "response did not match ProdutoListResult");
    }}
    return value;
  }}

  criar(produto: Produto): Promise<ProdutoListResult> {{
    return this.#result("{criar}", [produto]);
  }}

  async listar(): Promise<Produto[]> {{
    const value = await this.#post("{listar}", []);
    if (!isProdutoList(value)) {{
      throw new TransportError(200, "protocol", "response did not match Produto[]");
    }}
    return value;
  }}

  atualizar(produto: Produto): Promise<ProdutoListResult> {{
    return this.#result("{atualizar}", [produto]);
  }}

  excluir(id: number): Promise<ProdutoListResult> {{
    return this.#result("{excluir}", [id]);
  }}
}}
"#,
        version = CANDIDATE_CONTRACT_VERSION,
        id = CANDIDATE_CONTRACT_ID,
        interfaces = interfaces,
        codes = codes,
        criar = route_path("criar"),
        listar = route_path("listar"),
        atualizar = route_path("atualizar"),
        excluir = route_path("excluir"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn composite_field_specs_generate_openapi_and_typescript() {
        let schema = model_schema(ORDER);
        assert_eq!(
            schema["properties"]["cliente"]["$ref"],
            "#/components/schemas/Cliente"
        );
        assert_eq!(
            schema["properties"]["itens"]["items"]["$ref"],
            "#/components/schemas/Produto"
        );
        assert_eq!(
            schema["properties"]["observacao"]["anyOf"][1]["type"],
            "null"
        );
        assert_eq!(
            schema["properties"]["principal"]["anyOf"][0]["$ref"],
            "#/components/schemas/Produto"
        );
        let mut models = Vec::new();
        collect_model(ORDER, &mut models);
        let interfaces = ts_interfaces(&models);
        assert!(interfaces.contains("export interface Pedido"));
        assert!(interfaces.contains("cliente: Cliente;"));
        assert!(interfaces.contains("itens: Produto[];"));
        assert!(interfaces.contains("observacao: string | null;"));
        assert!(interfaces.contains("principal: Produto | null;"));
        assert!(interfaces.contains("brindes: Produto[] | null;"));

        let result = kind_schema(RESULT_NOMINAL_ERROR);
        assert_eq!(
            result["oneOf"][1]["properties"]["fail"]["$ref"],
            "#/components/schemas/ErroProduto"
        );
        let mut models = Vec::new();
        collect_kind_models(RESULT_NOMINAL_ERROR, &mut models);
        assert!(ts_interfaces(&models).contains("export interface ErroProduto"));
    }
}
