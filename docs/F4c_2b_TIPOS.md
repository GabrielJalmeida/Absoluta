# F4c.2b — Identidade estrutural e análise de tabelas

27/12/2026 | análise estática e revisão iterativa de pilha validadas no Windows; CI F4c.2b aprovada no commit 74c5345. Ver [F4c_2b_PILHA.md](F4c_2b_PILHA.md).

## Evidência de entrada

F4c.2a aprovada no Windows: 789 ativos debug/release padrão offline,
815 ativos release experimental offline, 1 ignorado em cada;
0 falhas. Clippy padrão aprovado após correção do teste de simulate;
Clippy experimental aprovado antes da correção; fmt/check e smoke PoC
1/1 aprovados. Ambas as lockfiles geradas; sem novas dependências nesta entrega.
Validação Linux/CI F4c.2b posteriormente aprovada no commit 74c5345.

## Contrato estático

```absoluta
read clientes from: "entrada/clientes.csv" columns:
    text id
    int idade
    bool ativo

ativos = filter clientes where ativo == true
total = len(ativos)
show ativos
save ativos to: "saida/ativos.csv"
```

- Cada tabela tem `Type::Table(SchemaId)`. Schema é a sequência ordenada de
  nomes e tipos escalares. Mesmo schema em declarações distintas recebe o
  mesmo ID no programa atual, independentemente de caminho/separador.
  Alterações de nome, ordem ou tipo geram ID distinto; reatribuição só aceita
  o mesmo schema. IDs não são persistentes e não são autoridade de acesso.
- Reaproveita slots e escopos reais do resolver, incluindo blocos e
  atualizações de variáveis existentes. Uma tabela não vira lista, texto,
  número ou bool por coerção. Atribuir uma tabela de schema igual ou criar
  outra variável com o mesmo tipo é válido estaticamente; cópia/compartilhamento
  e orçamento são decisões de runtime ainda pendentes.
- `filter` resolve a variável em escopo; coluna é resolvida contra seu schema,
  não contra uma variável de mesmo nome. Primeiro recorte `COLUMN == LITERAL`
  (apenas escalar, inclusive negativo, sem coerção, chamadas ou captura
  de variáveis). O plano guarda índice de coluna, literal checked e slot de
  entrada. O retorno preserva o schema.
- `show`, `len` (contagem de registros de dados) e `save` aceitam tabela
  no catálogo estático. Caminhos continuam Text. Sem igualdade entre
  tabelas, indexação, mutação de célula, iteração de registros ou interpolação
  de tabela por agora. Nenhum novo verbo ou expressão de tipos.
- A inferência de funções S2 permanece no domínio finito original
  (Int, Text, Float, Bool, Unit e listas escalares). A tabela tem bit
  auxiliar apenas no frame principal da inferência, sem identidade de schema
  na inferência; o checker sequencial valida a identidade exata. Declaração e
  filtro em funções ou passagem/retorno de tabelas ainda não suportados.
  Funções escalares continuam podendo fornecer caminhos Text ou receber
  resultado escalar de `len(tabela)`.
- Limite interno candidato de 512 schemas estruturais distintos por fonte
  (128 colunas por schema); repetidos não consomem novos IDs. A busca linear
  bounded é suficiente para esta fatia; não é meta de desempenho final.

## Separação de análise e execução

A função Rust `analyze_program(ResolvedProgram) -> Result<CheckedAnalysis, Diagnostic>`
retorna o preview tipado somente para inspeção e não pode ser passada a
`run_program`, efeitos ou simulador. `check_program` compartilha a análise,
mas só cria CheckedProgram se não houver schema declarado.
O CLI check/run/simulate continua rejeitando um programa de tabela válido
com ABS-SEM-001 e exit 2. Programas inválidos recebem antes os diagnósticos
de sintaxe, nome, tipo ou recurso não suportado aplicáveis. As árvores
de ast/lowered continuam disponíveis; nova CLI de inspeção não foi criada.
O runtime e o analyzer de efeitos têm recusa defensiva explícita para
variantes de tabela, sem execução. Não se modificam os hosts, journals,
permissões nem a feature experimental de arquivos.

## Testes e validação

Os 17 testes de codec, 13 de superfície e 2 CLI anteriores permanecem.
O teste de bloqueio de superfície agora passa pelo checker completo.
Adicionam-se 10 testes integrados de tipos, 1 CLI de diagnóstico de coluna
e 1 doctest compile_fail de isolamento da API. Na entrega inicial: 800 ativos padrão e 826 experimentais em release, mais 1 doctest e 1 ignorado por configuração; Clippy nos dois modos e testes específicos aprovados. A execução debug integral falhou em teste de profundidade, portanto a entrega inicial não recebeu aprovação integral. A primeira revisão adicionou três testes e passou Core depth/table_types, mas falhou CLI depth; a segunda revisão adicionou sete testes e tornou a travessia da espinha de operadores iterativa.

Validação final da revisão iterativa no Windows (logs de 27/12/2026):

| Configuração offline, lockfile fixada | Aprovados | Falhas | Ignorados |
|---|---:|---:|---:|
| Debug padrão | 811 | 0 | 1 |
| Release padrão | 811 | 0 | 1 |
| Debug experimental-files | 837 | 0 | 1 |
| Release experimental-files | 837 | 0 | 1 |

Cada total inclui um doctest; 3.296 aprovações somadas nas quatro configurações, não testes distintos. Fmt --check, check, Clippy com -D warnings nos dois modos e ambos os builds release aprovados. Regressão depth_cli: 3/3 no executável; Core lib isolado: 502/502; table_types: 12/12. O teste ignorado não foi executado separadamente neste checkpoint. Evidência fornecida pelo autor, não execução independente. CI F4c aprovada no commit 74c5345 (Windows/Linux, captura e log do autor); CI #1 verde refere-se ao commit anterior 6763265. Não há prova geral de ausência de overflow nem benchmark do motor de tabelas.

## Validar (PowerShell, raiz)

Antes da suite integral, executar os testes direcionados de [F4c_2b_PILHA.md](F4c_2b_PILHA.md).

```powershell
cargo fmt --all;
cargo fmt --all -- --check;
cargo check --workspace --locked --offline;
cargo test -p absoluta-core --test table_types --locked --offline;
cargo test -p absoluta-cli --test table_preview --locked --offline;
cargo clippy --workspace --all-targets --locked --offline -- -D warnings;
cargo clippy --workspace --features absoluta-cli/experimental-files --all-targets --locked --offline -- -D warnings;
cargo test --workspace --locked --offline --quiet;
cargo test --workspace --release --locked --offline --quiet;
cargo test --workspace --features absoluta-cli/experimental-files --locked --offline --quiet;
cargo test --workspace --features absoluta-cli/experimental-files --release --locked --offline --quiet;
cargo build --workspace --release --locked --offline;
cargo build --workspace --features absoluta-cli/experimental-files --release --locked --offline;
```

Nenhuma alteração de lockfile, nova dependência ou instalação do
executável. Ambiente de preparação sem Rust/Cargo: inspeção estática e
integridade do ZIP não substituem compilação e testes. Os logs Windows
do autor confirmam a revisão; commit 74c5345 e CI Windows/Linux aprovados.

## Próxima tarefa dependente

Após CI F4c verde, F4c.3: definir representação Value de tabela, orçamento cumulativo de
materialização, cópias/compartilhamento de schema/dados, passos de filtro
e renderização; provar limites por testes puramente locais e simulação
antes de conectar host/effects ao decoder e writer. Manter os limites
existentes de E05 e a separação entre tipos/efeitos/autorizações.
Dependências/licenças e homologação de publicação permanecem pendentes.
