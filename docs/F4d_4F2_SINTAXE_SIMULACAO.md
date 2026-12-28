# F4d.4f.2 — Sintaxe e simulação de inspect

27/12/2026 | Implementação e correção de pilha aprovadas em Windows. CI do checkpoint ainda pendente.

F4d.4f.1 aprovada: 13/13 testes de inspeção em debug/release,
104/104 da PoC XLSX em debug, três Clippy sem avisos.
Matriz completa Windows: 960 ativos padrão e 1.010 experimentais,
nos dois perfis, zero falhas, um ignorado, exit 0.
O marco de mil testes ativos foi alcançado no modo experimental.

## Sintaxe

```absoluta
inspect clientes from: "entrada/clientes.xlsx"
show clientes sheets

inspect clientes from: "entrada/clientes.xlsx" sheet: "Clientes"
show clientes columns
show clientes

inspect clientes from: "entrada/clientes.csv"
show clientes

inspect clientes from: "entrada/clientes.json"
show clientes columns
```

`inspect` e os sufixos `columns` e `sheets` são contextuais;
não passam a ser palavras reservadas. O caminho pode ser uma
expressão Text, mas a execução exige a prova de caminhos já existente
(literais ou variável com conjunto finito estático de candidatos).
A extensão determina o codec: .csv, .json e .xlsx, sensível à caixa.
CSV usa vírgula por padrão e `separator:` literal opcional.
`sheet:` é literal, exige XLSX e não se combina com separator.
Não aceita columns:; a declaração tipada continua sendo read.

## Tipo e apresentação

- Document é um tipo exploratório distinto de Table. Pode ser atribuído
  a outro binding Document ou reinspecionado na mesma variável. O
  snapshot é imutável, com alias de custo constante e orçamento.
- Document não entra em listas, funções, igualdade, interpolação,
  aritmética, filter, len ou save. Não altera o contrato de read.
- show exibe a prévia limitada (10 linhas e 80 bytes por célula).
  Os nomes e valores textuais são entre aspas e escapados; dados CSV
  permanecem brutos (inclusive 0001). Números/bools/null nativos JSON
  e XLSX não são convertidos em tipos executáveis.
- show doc columns apresenta a lista completa dos nomes de colunas,
  sem truncar nomes validados. show doc sheets lista as abas de XLSX.
  show de workbook sem sheet também lista as abas; não seleciona
  automaticamente nenhuma delas.
- Uma visualização incompatível com o snapshot (sheets em CSV/JSON,
  columns em XLSX sem seleção) falha sem emitir saída dessa instrução.
  A forma específica do documento é verificada em execução, permitindo
  a reinspeção de outro formato ou da aba usando o mesmo binding.
- Os tipos observados no núcleo ainda não têm comando de estrutura
  dedicado, que será decidido à parte.

## Gates e segurança

Análise estática normal não autoriza execução. inspect tem fs.read e
show tem console.write. O preflight prova todos os candidatos, inclusive
ramos não selecionados, e aplica grants, policy e teto. O caminho real
não é liberado por nenhuma forma de inspect, nem na build com feature:
o checker de arquivo e a preflight experimental negam documentos em
toda a árvore do programa antes de reservar/provocar efeitos.
A análise pura continua disponível.

Execução simulada usa a mesma porta de arquivos virtuais; .xlsx usa
snapshot binário e os demais formatos usam texto UTF-8. Não há fallback
para disco. As operações de leitura continuam no journal virtual.
A validação integral precede a devolução do snapshot.

O runtime de tabelas compartilha budgets cumulativos de operações,
entrada, materialização lógica, trabalho e saída com Document. PNG,
bibliotecas externas e novos parsers não foram introduzidos. O custo é
uma reserva conservadora, não medida de RAM ou latência real.
Uma visualização completa é construída com limite antes de emitida;
uma falha não libera partes da linha/preview. Outputs anteriores de
instruções bem-sucedidas não são revertidos.

## Validação

20 testes Core direcionados (19 padrão, 20 com feature) e 3 testes CLI:
tipos, efeitos, grants, formas de preview, escape/truncamento, aliases,
reinspeção, seleção de aba, casos inválidos, budgets, regressão read,
bloqueio real, fixture binária sem fallback e não alteração física.
Também rodar testes de núcleo document_inspection e depth_cli para
detectar aumento acidental de uso de pilha.

```powershell
cargo fmt --all;
cargo check --workspace --locked --offline;
cargo test -p absoluta-core --test document_inspection --test document_simulation --locked --offline --quiet;
cargo test -p absoluta-core --features experimental-files --test document_simulation --locked --offline --quiet;
cargo test -p absoluta-cli --test document_simulation_cli --test depth_cli --locked --offline --quiet;
cargo clippy --workspace --all-targets --locked --offline -- -D warnings;
cargo clippy --workspace --features absoluta-cli/experimental-files --all-targets --locked --offline -- -D warnings;
cargo run --quiet -p absoluta-cli --locked --offline -- simulate examples/data/document_inspection.abs --with examples/simulations/inspecao.toml;
```

Matriz completa posteriormente. ZIP/fixture e revisão estática verificadas;
compilação e execução pendentes: sem Rust no ambiente de preparação.
F4d.4f.3 só após aprovação; CI Windows/Linux ainda pendente do checkpoint
F4d.4d–4f. Não promover automaticamente a feature.


## Regressão de pilha e correção candidata

Evidência Windows fornecida pelo autor: cargo check, Clippy padrão/experimental,
13/13 document_inspection, 19/19 document_simulation padrão, 20/20
experimental aprovados. A demonstração simulada foi executada três vezes
com 4 leituras confirmadas, 5 emissões de console e zero efeitos reais.

Os três testes depth_cli falharam duas vezes isoladamente e novamente
na matriz debug (38 aprovações até a interrupção, 3 falhas, exit 101),
todos com STATUS_STACK_OVERFLOW (0xc00000fd) no processo main. O alvo
document_simulation_cli não chegou a ser executado no comando conjunto.
O resultado parcial da matriz não representa o total de testes do workspace.

O log não localiza a fase exata do estouro. A revisão remove duas fontes
de recursão ainda presentes nas cadeias longas: lowering e resolução de
nomes. A espinha esquerda de Binary e o alvo de Index, além de Unary
(e Group no lowering), passam por uma pilha explícita de continuações.
Os filhos direitos ainda são visitados na ordem original. A AST, spans,
associatividade, precedência, ordem de diagnóstico e relações de chamadas
são preservadas. Não há aumento da pilha nativa, alteração dos limites
da linguagem, desativação de testes nem alteração de efeitos/autorizações.
O span adicional de ShowDocument no nó resolvido fica em Box para evitar
inflar a representação de todas as expressões escalares.

Novos testes: preservação da espinha de 128 termos e seus spans,
primeiro erro de nome em cadeia profunda e alvo de índice, e execução
das duas fixtures existentes de profundidade junto com inspect no
processo CLI de pilha normal. Mantêm-se os três testes depth_cli.

Validação prioritária: fmt, os testes depth_cli isoladamente, os dois
alvos de inspeção Core, document_simulation_cli e Clippy em ambos os modos.
Se aprovados, repetir matriz integral debug/release padrão/experimental.
Nenhuma promoção a arquivos reais até o gate passar. A causa exata da
regressão e a eficácia da correção ainda não foram confirmadas: o
ambiente de preparação não contém Rust; revisão estática apenas.


## Resultado Windows — aceite da correção

Conforme logs do autor, depth_cli 3/3, document_inspection 13/13,
document_simulation 19/19 padrão e document_simulation_cli 4/4 após
a correção. Os dois Clippy com -D warnings aprovados. Matriz completa:

| Configuração offline | Aprovados | Falhas | Ignorados | Exit |
|---|---:|---:|---:|---:|
| Debug padrão | 986 | 0 | 1 | 0 |
| Release padrão | 986 | 0 | 1 | 0 |
| Debug experimental | 1036 | 0 | 1 | 0 |
| Release experimental | 1036 | 0 | 1 | 0 |

A previsão inicial de 985 padrão era uma estimativa; 986 é o total
efetivamente informado. Correção aprovada sem alterar limites ou pilha
nativa. Não é prova de ausência universal de estouro de pilha. O modo
simulado continua sem acesso a disco. Próximo gate:
[F4d.4f.3 — execução real experimental](F4d_4F3_EXECUCAO_INSPECT.md).
