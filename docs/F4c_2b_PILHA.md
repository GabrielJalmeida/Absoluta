# F4c.2b — Regressão de pilha nativa

27/12/2026 | Revisão iterativa validada localmente no Windows; CI F4c.2b aprovada no commit 74c5345.

## Evidência do Windows

A entrega original F4c.2b passa check, Clippy padrão e experimental,
10 testes de tipos, 3 de preview CLI e as suites release offline:
801 ativos padrão e 827 experimentais, incluindo um doctest em cada,
com um ignorado por configuração. Em duas execuções debug a suite
integral abortou em `parser::tests::executes_near_depth_boundaries`
com STATUS_STACK_OVERFLOW (0xc00000fd). F4c.2a não apresentava a falha
nos logs recebidos. Nesse momento, a entrega inicial não podia ser encerrada.

O teste anterior cobre uma cadeia de 128 termos e 16 blocos aninhados
com 15 agrupamentos. O log não identifica qual fase provoca o estouro.
A hipótese inicial é o aumento do tamanho das representações internas
e dos frames recursivos no build sem otimização; medir/diagnosticar se
a revisão ainda falhar.

## Primeira correção candidata (compactação)

- SchemaId passa a ocupar dois bytes (conversão checked; registro limitado
  a 512 schemas distintos). Identidade continua local e estrutural.
- A expressão resolvida de filtro passa a guardar seu conteúdo em uma
  caixa, sem adicionar uma segunda alocação ao filtro.
- Análise especializada de tabelas e chamadas e despacho de builtins
  ficam em funções não inline, evitando reservar seus temporários em
  todos os frames das expressões recursivas comuns.
- Conserva os limites atuais de profundidade e mantém o teste original.
  Acrescenta rastreamento de parse/lower/resolve/check/execute apenas no
  teste; não modifica a saída de programas.
- Dois testes de tipo/análise: tamanho de SchemaId/Type e cadeia de 128
  termos com tabelas no programa, com e sem inferência de funções.
  Um teste de integração executa os dois casos de profundidade na pilha
  normal do próprio executável CLI.
- Nenhuma modificação em sintaxe, autoridade, host, política, journal,
  efeitos reais/simulados ou lockfiles. Tabelas continuam sem execução.

Não aumentar RUST_MIN_STACK nem ignorar testes para aprovar o gate.
Não reduzir a profundidade aceita como correção silenciosa.

## Evidência da primeira revisão e diagnóstico no executável

Após compactação, passaram o teste original de profundidade no Core
(1/1) e o alvo table_types (12/12) em debug no Windows. O teste
depth_cli, entretanto, falhou no processo main (STATUS_STACK_OVERFLOW).
O diagnóstico temporário foi executado duas vezes com os mesmos resultados:

| Caso | Resultado | Última fase registrada |
|---|---|---|
| Cadeia de 128 termos e blocos | Overflow | resolve completed; check |
| Somente cadeia de 128 termos | Overflow | resolve completed; check |
| Somente blocos e grupos | OK, saída 1 | preflight completed; evaluate |

O programa sem funções não chama a inferência de assinaturas (retorno
antecipado). A falha está no caminho de checagem sequencial da cadeia
aritmética na pilha normal do executável. Não houve falha observada em
parser, lowering e resolução de nomes nesses casos. O script restaurou
os três arquivos originais e verificou suas hashes nas duas execuções.
As aprovações release anteriores não validam esta revisão.

## Segunda correção (travessia iterativa, validada no Windows)

- Checker: extrai a espinha esquerda de Binary e Index para uma Vec de
  continuações, verificando do nó interno ao externo. Preserva a AST
  left-associative, tipos e spans. Preserva a regra excepcional de
  igualdade quando uma lista vazia literal à esquerda precisa do tipo
  do operando direito, e valida o alvo da indexação antes do índice.
- Inferência: a mesma travessia iterativa para Binary e Index preserva
  ordem de criação das restrições e seus spans. O diagnóstico sem funções
  não usa inferência; esta mudança cobre o caminho com funções S2.
- Preflight de efeitos: travessia iterativa da mesma espinha, na mesma
  ordem de visita; rotas May dos operandos lógicos direitos, chamadas
  e registro de requisitos mantidos. Não altera concessão de autoridade.
- Interpreter: avalia a espinha binária por continuações, sem mudar
  a árvore nem reassociar operações. Cada nó mantém os mesmos passos,
  profundidade lógica, spans, testes de tipo, curto-circuito, ordem
  dos operandos, cobrança de memória textual e diagnósticos.
  Não altera a indexação especializada de listas nem os hosts.
- Os limites MAX_EXPR_DEPTH, MAX_PARSE_NESTING, MAX_EVAL_DEPTH e todos
  os limites de runtime permanecem inalterados. Não aumenta a pilha
  nativa nem ignora os testes.
- Sete testes novos (5 Core e 2 CLI) além dos três da primeira revisão:
  associatividade e contexto de listas vazias, ordem de diagnóstico,
  índice profundo inválido, orçamento de passos e efeitos condicionais,
  execução profunda com inferência e erro normal para índice inválido
  no executável. Mantém os testes anteriores sem reduzir cobertura.

A alteração de efeitos e avaliação é preventiva para a mesma estrutura
profunda; o CLI não chegou a essas etapas na execução aritmética do
diagnóstico. A revisão iterativa foi posteriormente executada e aprovada no Windows.

Validação final da revisão iterativa no Windows (logs de 27/12/2026):

| Configuração offline, lockfile fixada | Aprovados | Falhas | Ignorados |
|---|---:|---:|---:|
| Debug padrão | 811 | 0 | 1 |
| Release padrão | 811 | 0 | 1 |
| Debug experimental-files | 837 | 0 | 1 |
| Release experimental-files | 837 | 0 | 1 |

Cada total inclui um doctest; 3.296 aprovações somadas nas quatro configurações, não testes distintos. Fmt --check, check, Clippy com -D warnings nos dois modos e ambos os builds release aprovados. Regressão depth_cli: 3/3 no executável; Core lib isolado: 502/502; table_types: 12/12. O teste ignorado não foi executado separadamente neste checkpoint. Evidência fornecida pelo autor, não execução independente. CI F4c aprovada no commit 74c5345 (Windows/Linux, captura e log do autor); CI #1 verde refere-se ao commit anterior 6763265. Não há prova geral de ausência de overflow nem benchmark do motor de tabelas.

## Validar primeiro (PowerShell, raiz)

```powershell
cargo fmt --all;
cargo test -p absoluta-cli --test depth_cli --locked --offline -- --nocapture;
cargo test -p absoluta-core --lib --locked --offline;
cargo test -p absoluta-core --test table_types --locked --offline;
```

Se falhar, conservar o log e interromper o gate (o script temporário de diagnóstico só deve ser reutilizado se necessário).
Se passar, repetir fmt --check, Clippy e debug/release nos dois modos
offline. Essas validações já foram aprovadas no Windows conforme acima.
Diff, commit/push e CI Windows/Linux concluídos para 74c5345 conforme evidência do autor.

A revisão foi preparada sem compilador Rust disponível neste ambiente;
a localização do primeiro estouro foi confirmada pelo diagnóstico anterior.
A revisão iterativa foi validada no ambiente Windows do autor, não neste
ambiente de preparação. O gate local e a CI F4c.2b (74c5345) estão aprovados; F4c.3 ainda não está aprovada.
