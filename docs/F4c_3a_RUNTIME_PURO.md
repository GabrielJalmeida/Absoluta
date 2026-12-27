# F4c.3a — Runtime puro de tabelas e orçamento cumulativo

27/12/2026 | Base 74c5345 | validado localmente; documento histórico da F4c.3a, não descreve as mudanças posteriores da F4c.3b.
F4c.2b concluída: Git limpo/sincronizado no log do autor e
validação automática Windows/Linux aprovada na captura compartilhada.
Não confundir a CI anterior com validação desta entrega.

## Decisão técnica desta fatia

Reutilizar o armazenamento colunar e o codec estrito adotados em F4c.1/2.
Não criar outro parser CSV nem outro sistema de tipos. A camada
`table_runtime.rs` é uma sessão pura que recebe bytes explicitamente
entregues pelo chamador confiável, nunca caminhos, handles de arquivos
ou permissões. Ainda não é chamada pelo interpretador ou simulador.

- TableValue: handle opaco para backing imutável por Arc. Cada backing
  pertence a uma sessão com identidade privada. Compartilhar custa apenas
  um novo handle, não copia células. O filtro materializa uma tabela
  independente com o mesmo schema, registros selecionados e origens.
  Não permite usar um valor de outra sessão, nem depois de ela ser destruída.
- TableRuntime::decode reutiliza read_csv (validando **todo** o arquivo);
  filter_eq recebe índice já resolvido e literal escalar checked na futura
  integração; len retorna Int; share preserva a tabela imutável.
- TableRuntime::show propõe preview em texto com cabeçalho, tabuladores,
  até 10 linhas de dados, total de registros e quantidade apresentada.
  Células Text são citadas, escapes visíveis para controles/aspas, truncadas
  em até 80 bytes UTF-8 de conteúdo com reticências sem cortar codepoint.
  Não é formato de exportação; não altera a tabela. Formato interno inicial
  de diagnóstico/DX, sujeito à validação visual antes de integrar show.
- TableRuntime::encode reutiliza save_csv, com um teto menor de saída quando
  necessário; preserva regra de rejeição de fórmulas Text, sem mutação.
  Retorna bytes completos ou erro, nunca grava arquivos.
- O Value atual e a checagem de Type::Table(SchemaId) não mudam. O próximo
  passo liga o handle ao evaluator e ao schema checked, sem ampliar
  tipos inferidos de funções. check/run/simulate ainda recusam programas
  válidos de tabela (ABS-SEM-001); as permissões e efeitos existentes
  continuam intocados.

## Orçamentos candidatos por execução

| Recurso | Teto interno inicial |
|---|---:|
| Operações de tabela (inclui len, share, tentativas inválidas) | 1.024 |
| Entrada bruta cumulativa | 8 MiB |
| Materialização lógica cumulativa | 64 MiB |
| Trabalho lógico cumulativo | 128 Mi unidades |
| Saída cumulativa (preview + CSV) | 1 MiB |

Valores de TableLimits só podem restringir os tetos. São decisões
técnicas iniciais desta revisão, não novos parâmetros públicos da CLI,
benchmarks ou promessa de RSS. Os limites por CSV (1 MiB de entrada e
saída, 10 mil registros, 128 colunas, 131.072 células e campo de 64 KiB)
continuam valendo. O caminho puro **não** substitui os limites do
interpretador e do filesystem: na integração todos deverão ser respeitados.

A sessão cobra tentativas, bytes e trabalho antes de operações custosas.
decode reserva materialização antes do decoder usando limite conservador
para registros (número de LF, incluindo os internos de campo quoted), largura
e bytes brutos. O cálculo usa dimensões limitadas pelo codec. Convenção de
contabilidade independente do SO: 256 por backing, 128 por coluna, bytes
de nomes, 32 por origem e 32 por célula, mais payload textual. Medição do
backing resultante usa tamanhos reais de texto. filter reserva o tamanho
lógico de toda a tabela de origem antes de copiar, mesmo quando o resultado
é vazio; share cobra 32 por handle. Sem restituição de reservas já cobradas
quando uma operação falha, um valor é descartado ou resultados são menores.
A reserva recusada não é cobrada. Nunca criar alocação de tabela sem a
respectiva reserva. A estratégia é conservadora; revisar após experimentos.

Trabalho é uma métrica lógica: leitura cobra scan inicial em bytes, depois
4 vezes a entrada mais 2 vezes a estimativa; filter/show/encode cobram
4 vezes o tamanho lógico da origem; len/share cobram uma unidade. Não é
tempo nem número exato de instruções. Preview verifica o teto antes de cada
append; encoder aplica o menor teto entre o codec e o saldo de saída.
Somente bytes de resultado bem-sucedido debitam saída, mas tentativas e
trabalho são cobrados antes. Buffers internos temporários, capacidades
reservadas pelo allocator, stack, schema construído no chamador, bytes
fornecidos/retidos pelo chamador e RSS não são medidos por essa métrica.
Sem garantia contra OOM ou terminal spoofing universal; nenhum acesso a
I/O externo foi incluído.

## Conformidade

18 testes de integração novos em table_runtime.rs:
pipeline de dados fictícios por bytes (decode, alias, filtro, len, show e CSV),
schema/ordem/original, resultado vazio, float/text, coluna inválida,
isolamento entre sessões, tetos, tentativas, entradas inválidas,
materialização/work, compartilhamento, preview/UTF-8/escapes,
saída cumulativa e exata, risco de fórmula e origem original preservada.
Preservar os testes anteriores do codec, tipos e regressão depth_cli.

O ZIP altera apenas lib.rs, table.rs (writer com teto parametrizado),
o novo módulo e testes e documentação. Sem dependência nova, alteração
de lockfile, mudança de sintaxe, host, feature, journal ou acesso real.
Rust/Cargo não estão disponíveis no ambiente de preparação; os testes são
preparados e depois aprovados no Windows conforme logs do autor: 18/18 table_runtime, 17/17 codec, 3/3 depth, 829 ativos padrão e 855 experimentais debug/release offline, zero falhas e um ignorado por configuração; fmt/check/Clippy aprovados. CI após commit ainda pendente.

## Reprodução local

```powershell
cargo fmt --all;
cargo fmt --all -- --check;
cargo check --workspace --locked --offline;
cargo test -p absoluta-core --test table_runtime --locked --offline --quiet;
cargo test -p absoluta-core --test table_conformance --locked --offline --quiet;
cargo test -p absoluta-cli --test depth_cli --locked --offline --quiet;
cargo clippy --workspace --all-targets --locked --offline -- -D warnings;
cargo clippy --workspace --features absoluta-cli/experimental-files --all-targets --locked --offline -- -D warnings;
```

Depois, repetir suítes padrão/experimental em debug e release com resumos
consolidados. Não versionar como etapa inteiramente concluída antes da
validação. F4c.3b dependente: integrar TableValue ao Value/evaluator e
ao fluxo simulado autorizado de read/save, revisar orçamentos compartilhados
e diagnóstico estável, validar que check não tem efeitos. O caminho real
experimental permanece em F4c.4 após os gates, sem distribuição padrão.

Evolução: [F4c.3b — integração à simulação](F4c_3b_SIMULACAO_CSV.md) validada localmente; CI pendente.
