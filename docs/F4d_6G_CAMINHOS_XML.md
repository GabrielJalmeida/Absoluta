# F4d.6g — caminhos de dados XML especializados

## Entrada e objetivo

F4d.6f aprovada em Windows: 42 amostras, oráculos e journal
conferidos. A 10 mil linhas, mediana do evaluate excluindo ports
é 54,705 ms; admissão 15,866 ms, leitura 21,761 ms e publicação
31,288 ms. Sync total 24,748 ms aninhado nesses custos.
O perfil do decoder F4d.6d indicava 27,905 ms em worksheets,
15,659 ms em guard e 48,149 ms no decode total.

Manter a meta indicativa de F4d.6e (5% de vantagem sobre Calamine
a 1.000 e 10.000 linhas, mesmo protocolo e versões). Não alegar
ganho antes de compilação, testes e benchmark.

## Mudanças limitadas ao codec puro (quatro arquivos)

- `decode.rs`: classificar o caminho de cada elemento da worksheet
  por transição exata do elemento pai no evento Enter. Estado
  limitado a MAX_DEPTH; eventos de texto e saída reutilizam a
  classificação da posição atual. Toda posição é sobrescrita
  ao abrir elemento, inclusive Empty, sem cache entre abas.
  Layout conserva as regras anteriores, incluindo rejeição de
  tokens estruturais indevidos em seções ignoradas. Validações
  de tipos, ordenação, dimensão, offsets e budgets permanecem.
  Não há simplificação por nome final do elemento isoladamente.
  Pré-teste de presença de '_' evita varredura do padrão de escape
  SpreadsheetML quando este não pode ocorrer.
- `xml.rs` e `decode/walker.rs`: referências XML predefinidas
  amp/lt/gt/quot/apos têm expansão estática emprestada sem
  alocar String intermediária. Referências numéricas, desconhecidas
  ou inválidas continuam usando unescape da mesma dependência.
  Guard continua validando comprimento/caracteres; walker ainda
  valida atributos, namespace, nomes, eventos e texto.
- `decode/numbers.rs`: token com sinal '-' opcional e até quinze
  dígitos ASCII recebe acumulador inteiro exato (até 999999999999999,
  abaixo de 2^53). Sem arredondamento e sem overflow. Demais formas
  usam a gramática decimal anterior integralmente. Preserva -0,
  zeros à esquerda, subnormais, restrições de expoente e precisão.
- `decode/walker.rs`: índices decimais de até 10 dígitos validados
  e acumulados em uma passagem, com conversão final verificada
  para usize, inclusive em alvos 32 bits. Não aceita zeros à
  esquerda extra, sinais ou Unicode numérico.

Nenhum ajuste de IO, sync, journal, permissões, XML guard estrutural,
limites, formato da API, dependências ou Cargo.lock. As duas
passagens XML continuam presentes. Não é ainda o redesign de
parser de passagem única.

## Gate de validação

Quatro testes Rust novos: equivalência de transições contra
caminhos completos (prefixos, mutações, seções layout), referências
contra quick-xml incluindo inválidas, short_integer contra
implementação legada para 40 mil+ tokens e limites, índices contra
parser anterior para 30 mil+ tokens. Preservar toda suíte da PoC
(116 ativos antes deste patch; expectativa 120 após, um perfil
manual ignorado); também executar Clippy e a matriz cumulativa.

`compare_pure_codec.py`: comparação pareada de F4d.6d e candidata
em snapshots temporários, builds locked/offline release, binários
separados, hashes e corpus F4d.5 conferidos, cinco pares alternados,
7 amostras internas por perfil e tamanho (mediana de medianas,
não todas as amostras brutas). Rust data_profile confirma célula,
proveniência e bytes CSV após cada medição. Não compara latência
de processo, filesystem ou bibliotecas externas. Baseline restaura
somente os quatro arquivos conhecidos pré-F4d.6g; não altera checkout.
Três testes Python de preparação do harness aprovados, incluindo
restauração isolada, validação de saída e estatística pareada.
Rust indisponível no ambiente de preparação; compilação e testes
Rust e medições ainda pendentes no Windows.

## Execução

    cargo fmt --manifest-path tooling/xlsx-poc/Cargo.toml;
    cargo fmt --all;
    cargo clippy --manifest-path tooling/xlsx-poc/Cargo.toml --all-targets --locked --offline -- -D warnings;
    cargo test --manifest-path tooling/xlsx-poc/Cargo.toml --locked --offline --quiet;
    cargo test --manifest-path tooling/xlsx-poc/Cargo.toml --release --locked --offline --quiet;
    cargo test --manifest-path tooling/xlsx-poc/Cargo.toml --release --locked --offline --lib profiling::profile_xlsx_phases -- --exact --ignored --nocapture;
    python -B -m unittest discover -s tooling/benchmarks -p test_compare_pure_codec.py -v;
    $result = Join-Path "$HOME\Downloads" ("absoluta-f4d6g-" + [guid]::NewGuid().ToString("N") + ".json");
    python -B tooling/benchmarks/compare_pure_codec.py --output $result;

Se ganho comprovado, manter patch; se diferença insignificante ou
regressão, avaliar isolamento/reversão antes de acrescentar mudanças.
Investigar arquitetura de passagem única XML ou reduzir trabalho de
metadados somente com prova de equivalência do contrato de segurança.
Depois, repetir protocolo F4d.6e sem instrumentação e CI cumulativa;
RF11 permanece pendente, feature de arquivos experimental, F5 não iniciada.


## Resultado Windows — 28/12/2026

Logs recebidos do autor: fmt, Clippy PoC -D warnings, 120 testes
aprovados em cada perfil debug/release, zero falhas, um profiling
manual ignorado e depois executado separadamente com sucesso.
Três testes Python aprovados; comparação pareada completa (cinco
pares, sete amostras internas, oráculos positivos, hashes de
fixture e código registrados). Relatório:
[F4d_6G_RESULTADOS_WINDOWS.json](F4d_6G_RESULTADOS_WINDOWS.json).

| Linhas | F4d.6d Core total (ms) | F4d.6g Core total (ms) | Redução |
|---:|---:|---:|---:|
| 100 | 0,8851 | 0,8703 | 1,67% |
| 1.000 | 5,2764 | 5,0914 | 3,51% |
| 10.000 | 49,5415 | 46,4971 | 6,15% |

O perfil separado do decoder tipado a 10 mil linhas mede 45,3624 ms
contra 76,1366 ms no primeiro perfil F4d.6a (40,42% menor, sem pareamento
entre esses dois perfis). O ganho pareado de 6,15% é de workload puro
Core, não de latência de processo nem prova de vitória sobre Calamine.
Manter F4d.6g. F4d.6h investiga duplicação de handles sem eliminar
observações de segurança. Matriz cumulativa e CI ainda pendentes.
