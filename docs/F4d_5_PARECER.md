# F4d.5 — Parecer da homologação experimental e baseline de desempenho

Evidências de 27/12/2026 (relatório do autor no Windows/NTFS).
Não é aceite de publicação nem promoção do filesystem experimental.

## Resultado verificável

Relatório integral: [F4d_5_RESULTADOS_WINDOWS.json](F4d_5_RESULTADOS_WINDOWS.json).
SHA-256 do arquivo recebido:
`5c93c6e0354c020df45d945b0a0c12a72492417294d3976d4ce39553c877066c`.

- 27/27 grupos completos, 189/189 amostras de tempo válidas,
  27 aquecimentos, 27 passes de memória amostrada, quatro probes
  íntegros de rejeição sem publicação; nenhum grupo omitido.
- Conferidos programaticamente: condição complete, chaves de grupos,
  contagens, medianas, exit codes registrados, hashes de input e
  output por grupo/workload, digest de linhas validadas, confirmação
  de journal da Absoluta e status dos quatro probes.
- 9/9 testes Python do harness no log do autor. Compilação release
  experimental aprovada. Matriz anterior: 994/1050 ativos padrão
  e experimental, debug/release, zero falhas, um ignorado por modo;
  audit exit 0, fmt, check, Clippy e smoke aprovados.
- Ambiente: Windows AMD64, NTFS, 12 CPUs lógicas, cerca de 15,87 GiB
  de RAM, Python 3.14.6, rustc 1.100.1; pandas 3.1.2,
  openpyxl 3.1.5, python-calamine 0.11.0, psutil 7.2.2.
  Binário SHA-256 no relatório, checkout c140d6d com alterações
  ainda não commitadas. Não associar o binário exclusivamente ao commit
  anterior.

### Medianas ponta a ponta (ms)

| Operação | Engine | 100 | 1.000 | 10.000 |
|---|---|---:|---:|---:|
| JSON → CSV | Absoluta | 56,566 | 70,210 | 95,932 |
| JSON → CSV | Python stdlib | 59,721 | 66,843 | 94,115 |
| XLSX → CSV | Absoluta | 56,356 | 79,820 | 152,830 |
| XLSX → CSV | Calamine (Python) | 73,564 | 69,801 | 106,837 |
| XLSX → CSV | Openpyxl | 442,206 | 430,399 | 642,541 |
| XLSX → CSV | Pandas/Openpyxl | 884,322 | 887,499 | 1119,631 |
| Inspect CSV | Absoluta | 40,718 | 48,618 | 53,608 |
| Inspect JSON | Absoluta | 39,484 | 46,548 | 56,675 |
| Inspect XLSX | Absoluta | 40,509 | 53,919 | 124,613 |

Pico RSS amostrado da árvore de processos, 10.000 linhas
(MiB, não pico exato): XLSX → CSV Absoluta 9,58, Calamine 23,79,
Openpyxl 44,09 e Pandas/Openpyxl 88,11. JSON → CSV Absoluta 7,53 e
Python stdlib 22,12. Amostragem de árvore pode incluir páginas
compartilhadas mais de uma vez e não capturar picos entre amostras.

A Absoluta foi aproximadamente 7,33x mais rápida que o wrapper
Pandas/Openpyxl e 4,20x que o wrapper Openpyxl a 10.000 linhas.
Calamine foi mais rápido que a Absoluta a 1.000 e 10.000 linhas.
A diferença de mediana JSON a 10.000 está dentro da dispersão
observada; não concluir superioridade de qualquer lado. Não é
medição universal das bibliotecas. Init e status do journal foram
medidos fora dos tempos principais; escrita/selagem dentro. Comparar
apenas este workload, sem equiparar as garantias de segurança.

## Inventário de licenças

[F4d_5_INVENTARIO_LICENCAS.json](F4d_5_INVENTARIO_LICENCAS.json):
75 entradas de cargo metadata all-features, normalizadas de UTF-8
com BOM para JSON UTF-8. SHA-256 do arquivo original recebido:
`33bca8b7992c18f42a117175662ac7fc9d770f6f48e59f6f8692042f9516d411`.
Há 72 entradas externas com expressões de licença declaradas e
três crates próprios sem declaração (absoluta-cli, absoluta-core,
absoluta-xlsx-poc). Inventariar não significa aceitar obrigações
de redistribuição; revisar textos, notices, escolhas alternativas,
build/dependências transitivas e licença do projeto no gate público.
Nenhuma alteração de licença ou dependências neste patch.

## Decisão do autor

Desempenho competitivo não basta como meta de engenharia: perseguir
liderança mensurável no recorte prioritário, sempre com evidência e
sem abrir mão de segurança, correção, memória ou legibilidade.
O resultado F4d.5a é baseline, não encerramento de RF11. F4d.6
introduz profiling e otimização antes de concluir F4d/S4.
CI cumulativa ainda pendente. Nenhuma garantia de superioridade em
todos os workloads ou de ausência de vulnerabilidades.
