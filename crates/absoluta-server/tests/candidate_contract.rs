use absoluta_server::contract::{
    CANDIDATE_CONTRACT_ID, CANDIDATE_CONTRACT_VERSION, candidate_openapi_json, candidate_routes,
    candidate_typescript_client,
};
use serde_json::Value;

const OPENAPI_ARTIFACT: &str = include_str!("../../../contracts/f6d4-candidate/openapi.json");
const CLIENT_ARTIFACT: &str = include_str!("../../../contracts/f6d4-candidate/client.ts");

fn normalized(value: &str) -> String {
    value.replace("\r\n", "\n")
}

#[test]
fn versioned_artifacts_match_the_checked_manifest_generation() {
    assert_eq!(normalized(OPENAPI_ARTIFACT), candidate_openapi_json());
    assert_eq!(normalized(CLIENT_ARTIFACT), candidate_typescript_client());
}

#[test]
fn openapi_candidate_is_structurally_bound_to_crud_routes() {
    let document: Value = serde_json::from_str(&candidate_openapi_json()).unwrap();
    assert_eq!(document["openapi"], "3.1.0");
    assert_eq!(document["info"]["version"], CANDIDATE_CONTRACT_VERSION);
    assert_eq!(document["x-absoluta-contract-id"], CANDIDATE_CONTRACT_ID);
    assert_eq!(document["x-absoluta-contract-status"], "candidate-unstable");
    assert_eq!(document["x-absoluta-binding"], "json-body-positional-tuple");

    let paths = document["paths"].as_object().unwrap();
    let mut expected: Vec<&str> = candidate_routes().iter().map(|route| route.path).collect();
    expected.push("/health");
    expected.sort_unstable();
    let mut actual: Vec<&str> = paths.keys().map(String::as_str).collect();
    actual.sort_unstable();
    assert_eq!(actual, expected);
    for probe in [
        "/produto",
        "/catalogo",
        "/consulta",
        "/resultado",
        "/estoque",
        "/pedido",
        "/resultado-erro",
    ] {
        assert!(!paths.contains_key(probe), "probe leaked: {probe}");
    }

    let produto = &document["components"]["schemas"]["Produto"];
    assert_eq!(produto["additionalProperties"], false);
    assert_eq!(
        produto["required"],
        serde_json::json!(["id", "nome", "quantidade"])
    );
    assert_eq!(produto["properties"]["id"]["format"], "int64");
    assert_eq!(produto["properties"]["nome"]["type"], "string");

    let criar = &paths["/produtos/criar"]["post"];
    let request = &criar["requestBody"]["content"]["application/json"];
    assert_eq!(request["schema"]["minItems"], 1);
    assert_eq!(request["schema"]["maxItems"], 1);
    assert_eq!(request["schema"]["items"], false);
    assert_eq!(
        request["schema"]["prefixItems"][0]["$ref"],
        "#/components/schemas/Produto"
    );
    assert_eq!(
        request["example"],
        serde_json::json!([{"id": 1, "nome": "caderno", "quantidade": 4}])
    );
    assert_eq!(
        criar["responses"]["200"]["content"]["application/json"]["examples"]["fail"]["value"],
        serde_json::json!({"fail": "produto duplicado"})
    );
    for status in [
        "400", "404", "405", "413", "415", "422", "500", "503", "504",
    ] {
        assert!(criar["responses"].get(status).is_some(), "missing {status}");
    }

    let listar =
        &paths["/produtos/listar"]["post"]["requestBody"]["content"]["application/json"]["schema"];
    assert_eq!(listar["minItems"], 0);
    assert_eq!(listar["maxItems"], 0);

    let result = &document["components"]["schemas"]["ProdutoListResult"]["oneOf"];
    assert_eq!(result[0]["required"], serde_json::json!(["ok"]));
    assert_eq!(result[1]["required"], serde_json::json!(["fail"]));
    assert_eq!(result[0]["additionalProperties"], false);
    assert_eq!(result[1]["additionalProperties"], false);
}

#[test]
fn typescript_client_exposes_candidate_types_and_routes() {
    let client = candidate_typescript_client();
    for expected in [
        "export interface Produto",
        "id: number;",
        "nome: string;",
        "quantidade: number;",
        "export type Result<T>",
        "export class TransportError",
        "\"/produtos/criar\"",
        "\"/produtos/listar\"",
        "\"/produtos/atualizar\"",
        "\"/produtos/excluir\"",
        "candidate client only accepts an http loopback baseUrl",
    ] {
        assert!(client.contains(expected), "missing {expected}");
    }
    for probe in [
        "/produto\"",
        "/catalogo",
        "/consulta",
        "/resultado",
        "/estoque",
        "/pedido",
        "/resultado-erro",
    ] {
        assert!(!client.contains(probe), "probe leaked: {probe}");
    }
}
