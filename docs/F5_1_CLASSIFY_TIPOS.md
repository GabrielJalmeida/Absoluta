# F5.1 — Primeira intenção nativa de IA: sintaxe e tipos

Estado: testes direcionados Rust Windows aprovados; matriz cumulativa e CI da F5 pendentes.
Entrada: F4d.6i gate cumulativo local aprovado (994/1050, 124 PoC)
e direção da F5.0 aprovada por Gabriel em 28/12/2026.
O checkpoint F4d foi versionado separadamente em e3a6021.

## Superfície

[Exemplo de análise](../examples/data/ai_classify_preview.abs):

    read chamados from: "entrada/chamados.csv" columns:
        text id
        text texto
    classificados = ai.classify chamados column: "texto" into: ["Financeiro", "Suporte", "Outros"] as: "categoria"
    show classificados

fallback: "Outros" é opcional e, quando presente, precisa estar
em into:. O comando usa a mesma gramática de argumentos nomeados
de read/save. Não exige JSON, SDK ou provider no programa .abs.
JSON pode existir dentro do futuro adapter, invisível ao usuário.
Nenhuma inferência de IA faz parte do lexer, parser ou checker.

Recorte deliberado: primeiro argumento é uma tabela vinculada por
nome, column/into/as/fallback são literais; into: contém 1–32
categorias distintas, cada uma de 1–64 bytes UTF-8, sem controles
ou whitespace nas extremidades. Esses limites iniciais são decisões
de engenharia revisáveis, não limites universais de modelos.
Os argumentos têm ordem fixa, consistente com os comandos existentes.
Resultado tem o schema original, acrescido de três colunas Text
(nome definido em as:, seguido de nome_status e nome_reason).
Todas devem ser válidas e livres; respeitam os limites de schema
e o registro interning com deduplicação estrutural.
Não se redefine o schema de uma variável existente. É possível
analisar filter/show/len/save da tabela resultante.
A atribuição direta é o primeiro contexto permitido, inclusive em
blocos que não serão executados; não em funções neste recorte.

## Implementação

- Token Dot só entre identificadores contíguos (pontos decimais
  continuam com as regras anteriores). ai.operation só é
  reconhecido como comando no RHS/posição de comando. Não há acesso
  a membros, registro de módulos ou suporte genérico a funções
  qualificadas. O identificador ai continua contextual.
- AST/lowering reaproveitam NamedCommand. Resolução usa catálogo
  ai::CLASSIFY (classify@1, metadado potencial ai.invoke)
  e valida opções sem executar expressões nelas; resolve o slot da
  tabela e preserva spans relevantes.
- Checker valida Text da coluna, colisões, limites e schema
  resultante; interna schema derivado na mesma tabela de schemas
  dos reads. Inferência de funções existentes conserva o domínio
  TABLE; operações de tabela dentro de funções continuam bloqueadas.
  Variantes específicas de IA são boxed para não inflar o payload
  das expressões escalares.
- CheckedAnalysis::requires_ai() informa a presença do intent
  potencial (inclusive branch não selecionado); CheckedClassify
  contém slot, coluna, schema de saída e opções. O metadado
  ai.invoke ainda não é integrado a Effect/CapabilitySet/grants:
  esta etapa é estritamente de análise.
- Nenhum provider, timeout, cota, prompt, HTTP, replay, extração,
  sumarização, chamada real ou nova dependência é habilitado.
  check_program, check_program_for_simulation e
  check_program_for_file_execution recusam qualquer programa
  analisado com intent de IA antes de construir CheckedProgram.
  O visitor de efeitos e o interpretador também recusam a variante
  defensivamente. Portanto, não há execução parcial, nem fake
  implícito, nem acesso a arquivo/rede como efeito do script.
  A CLI check existente prepara um programa executável para análise
  de efeitos e pode recusar esta etapa; a API Core analyze_program
  é a superfície de análise estática positiva. Não alterar a CLI
  para fingir que os grants já foram integrados.

## Validação local

11 testes novos no alvo ai_classify_types: contrato e schema,
reuso de schema, operações posteriores, opções inválidas,
coluna/categorias, colisões e limites, regressão de decimais e
qualificação, contexto/funções, inferência e bloqueio dos
construtores executáveis. Executar em ambos os modos e preservar
os testes de profundidade devido ao histórico de pilha Windows.
Sem Rust neste ambiente de preparação; os testes ainda não foram
compilados ou executados aqui.

    cargo fmt --all;
    cargo test -p absoluta-core --test ai_classify_types --locked --offline --quiet;
    cargo test -p absoluta-core --features experimental-files --test ai_classify_types --locked --offline --quiet;
    cargo test -p absoluta-cli --test depth_cli --locked --offline --quiet;
    cargo clippy --workspace --all-targets --locked --offline -- -D warnings;
    cargo clippy --workspace --features absoluta-cli/experimental-files --all-targets --locked --offline -- -D warnings;

A etapa seguinte (F5.2) construirá engine/decoder estrito, fake
determinístico e política de autorizações/orçamento. Somente então
reavaliar a passagem de plano de análise a programa executável.

### Evidência recebida em 28/12/2026

Windows: fmt aprovado, ai_classify_types 11/11 padrão e 11/11 experimental,
depth_cli 3/3, Clippy padrão e experimental sem avisos. Zero falhas.
Próximo: [F5.2 engine e fake](F5_2_ENGINE_FAKE.md).
