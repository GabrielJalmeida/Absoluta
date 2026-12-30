# B06 — Rotas, JSON e contrato de API (PoC escalar)

Status: contrato de fixture interno aceito no escopo F6c após gate
final; G5 e wire público **não homologados**.
[Manifesto](../../backend/F6C_5D_VERIFIED_MANIFEST.md),
[framing/erros](../../backend/F6C_5E_HTTP_PROTOCOL.md).

Tabela Rust fixa método/path/root checked, tipos e aridade conferidos no
boot; nenhum nome de função fornecido por cliente. JSON escalar
posicional, status/Allow redigidos, Cache-Control no-store/Connection
close, framing visível e limites. Nenhuma nova sintaxe/dependência.
Não expor TypeId/FunctionId, nem publicar manifesto, schema, versão,
OpenAPI, cliente TS, Problem Details ou DTOs compostos ainda.
F6d/E1/E7 deve comparar manifesto vs attributes/DSL por evidência DX,
definir binding dos campos, regras de erro e contratos canônicos, gerar
OpenAPI candidato 3.1.x e cliente testado; versão final e sintaxe exigem
aceite do autor. Preservar feature e gates anteriores.
