# F6c.1 / E1a — Contrato escalar verificado

**Data:** 29/12/2026. **Base:** `e4712bbe1a1b6494244da7a6659b6fb7f643b778`.
Esta entrega é somente a primeira fatia do marco de tipos: descriptor
experimental e transformação de valores possuídos do Core. Não é ABI
estável, wire JSON, linguagem de tipos compostos nem execução de função.

## Revisão de entrada e decisões

- F6c.0 integrada no PR #23. CI do PR 52589211459 e distribuição
  52589211411 verdes. Windows: 1090 padrão/1154 experimental; Linux:
  1091/1155, debug e release, zero falhas. Symlink Windows aprovado
  separadamente. CI pós-merge [52590307677](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52590307677)
  e distribuição [52590307637](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52590307637)
  também concluídas com sucesso. Release pública pré-alpha intacta.
- Autor confirmou avanço, uso exclusivo de dados fictícios/controlados e
  cenário totalmente simulado pela equipe. Merges técnicos automáticos
  somente após CI verde, sem decisões de sintaxe não aprovadas. Relatório de
  mudanças a cada checkpoint concluído. Não há usuários ou dados reais.
- Aceite técnico de PoC local E1a em B01, sem homologar sintaxe ou uma ABI
  estável. B02 orienta a etapa seguinte; decisões de exportação, controle e
  novos efeitos permanecem pendentes. Sem autorização para serviço público.

## Alterações

`crates/absoluta-core/src/backend_contract.rs` adiciona camada Rust experimental
ao Core (publicada como módulo Rust para futuros adapters/testes, não como
nova API da linguagem .abs). `src/lib.rs` declara o módulo; nenhuma mudança
no parser, lexer, inferência, Type, Value, checker, interpretador, CLI,
capabilities, host ou dependências.

| Elemento | Contrato |
|---|---|
| ScalarKind | Int, Float, Text, Bool |
| ReturnKind | Scalar(ScalarKind) ou Unit; Unit não é argumento |
| ScalarValue | i64, FiniteFloat, String UTF-8 e bool possuídos |
| ScalarReturn | Scalar(ScalarValue) ou Unit |
| ScalarContract | Snapshot de parâmetros ordenados e retorno derivados de CheckedProgram |
| ContractError | Erro estruturado de proveniência, tipo, aridade ou limite; sem conteúdo de entrada |

O descriptor exige que a referência da CheckedFunction seja membro do
CheckedProgram informado: confere o índice e a identidade da referência.
Uma função de outro programa ou de CheckedAnalysis (preview), mesmo com ID e
assinatura iguais, é rejeitada. Isso protege a extração de metadados, não
constitui handle invocável; o futuro E2 deve vincular uma allowlist e handles
ao bundle real. Não há seleção de função por string recebida de cliente.

`prepare_arguments` confere aridade exatamente, tipo de cada argumento e
comprimento UTF-8 (bytes por valor e total) antes da conversão em Value.
Strings são movidas, não copiadas pelo conversor. `validate_return` confere
tipo exato, incluindo Unit, e limita o texto retornado ao mínimo dos
limites individual e total. FiniteFloat preserva as invariantes atuais
(finitude e zero canônico). Não há coerções, truncamento, acesso a host ou
execução de topo. A camada rejeita listas, tabelas e documentos; eles
continuam disponíveis nos usos legados que já eram suportados.

Os limites reaproveitam RuntimeLimits para *valores materializados*.
O futuro decoder deverá impor limites antes de alocar; o evaluator deverá
cobrar o orçamento real de entrada, cópia, execução e saída. Esta checagem
não concede capacidade, não reserva orçamento, não limita RSS e não
substitui autenticação, autorização, deadlines ou contenção.

Tipos inferidos podem ser descritos, mas descrição não implica anotação
explícita, visibilidade pública, pureza ou certificação de exportação.
Nenhum FunctionId, Type ou endereço é serializado. A proveniência do
CheckedProgram não resolve os efeitos por entrypoint; E2 deve rejeitá-los
antes de executar.

## Testes e validação

14 testes novos (2 unitários + 12 de integração):
- mapeamento de todos os Type atuais, Unit e tipos não escalares;
- rejeição de lista como valor/retorno; roundtrip dos quatro escalares;
- contratos explícitos e inferidos, sem inferir elegibilidade de export;
- rejeição de função estrangeira/preview mesmo com FunctionId coincidente;
- rejeição de parâmetros/retornos de lista que seguem válidos na CLI;
- aridade, tipo exato (sem coerção), entrada UTF-8 e teto agregado/zero;
- retorno escalar/Unit, texto limitado, erro sem payload, tipos Send+Sync.

Comandos de verificação:
```sh
cargo fmt --all -- --check
cargo test -p absoluta-core --test backend_contract --locked
cargo test -p absoluta-core --test backend_contract --features experimental-files --locked
cargo test --workspace --locked
cargo test --workspace --features absoluta-cli/experimental-files --locked
cargo test --workspace --release --locked
cargo test --workspace --features absoluta-cli/experimental-files --release --locked
```

A CI integral existente permanece obrigatória (fmt/check/Clippy/build,
debug/release, padrão/experimental, smoke, audit, distribuição e baseline
de performance em Windows/Linux). O executor desta sessão não dispõe de
Rust/Cargo; o PR é a prova compilada. Resultado final deve ser registrado
no PR/commit e no checkpoint seguinte, sem alegar rodadas locais inexistentes.
Cargo.lock, manifests e workflows permanecem inalterados.

## Próxima ação

Após CI verde, iniciar **F6c.2 / E2a (PoC escalar)**: reaproveitar o caminho
de execução de função do interpreter, separar argumentos já validados de
expressões do caller, criar estado e orçamento por chamada e retornar
Value possuído sem executar o topo. A análise de efeitos legada se inicia
no topo; não aceitar essa análise como prova de ausência de efeito para
uma invocação. Antes de disponibilizar execute, provar negação conservadora
de todo efeito, incluindo chamadas indiretas, e proteção de origem do
handle. E2b melhora análise por raiz do entrypoint. Não adiantar HTTP/DB
nem grammar; estudos de tipos compostos em E1b dependerão de proposta e
consentimento explícito.
