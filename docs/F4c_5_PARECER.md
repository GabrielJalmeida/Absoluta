# F4c.5 — Parecer de encerramento do benchmark CSV

27/12/2026 | Base de produção 0fc984cad0843822e9f82ced2d7bc7add218f14f.
**Benchmark comparativo aprovado no recorte experimental atual.**
Sem mudança em runtime, gramática, dependências, quotas ou autoridade.
Aceite pessoal do fluxo S3 e CI #5 aprovados (3ffbf24); não
promover a feature, nem abrir o repositório por este documento.

## Proveniência

[Relatório v2 com evidências](F4c_5_RESULTADOS_WINDOWS.json): cópia
estruturada da execução enviada pelo autor (exit 0, observations_complete,
sem erros). As caudas textuais stdout/stderr dos probes foram omitidas
para não versionar caminhos pessoais do computador. O original permanece
com o autor; SHA-256 registrado no campo evidence_redaction. Nenhuma
amostra, mediana, diagnóstico estruturado, estado de journal ou hash
de conteúdo foi alterado. O [relatório v1 parcial](F4c_5A_RESULTADO_PARCIAL.md)
continua histórico, não combinado com v2.

Windows 11 x86_64, NTFS, 12 CPUs lógicas, 15,87 GiB RAM observada,
Rust/Cargo 1.100.1, Python 3.14.6, pandas 3.1.2, Polars 2.2.0,
DuckDB 2.0.1 e PyArrow 27.0.0. psutil 7.2.2 instalado conforme log
anterior do mesmo venv. Release experimental conforme comando de
build do operador e SHA-256 do executável no relatório; mesmo hash
da rodada v1. O relatório não comprova build reprodutível independente.

Os três hashes dos scripts conferiram com o harness corrigido. Os
três corpora e suas saídas esperadas foram regenerados, conferindo
hashes de entrada, bytes, contagem, ordem e digest semântico. Todas
as medianas, mínimos, máximos e contagens foram recalculados a partir
das amostras registradas. 126/126 amostras cronometradas válidas
(21 por engine), 36/36 aquecimentos, 18/18 execuções separadas de
memória, 16/16 probes de contrato da Absoluta. Os 12 testes Python
passaram na máquina Windows do autor. Nenhum probe ficou inválido
por falha do worker. A rodada compara o mesmo corpus nas seis
implementações, não uma auditoria independente de suas engines.

## Tempo end-to-end (ms)

Sete amostras válidas por tamanho/engine; dois aquecimentos, ordem
intercalada determinística (seed 20261227). Entradas 2.568/26.038/
270.188 bytes; saídas 66/666/6.666 linhas. Processo completo:
startup/imports, leitura, validação, filtro, gravação e encerramento,
excluindo geração de fixture, files init, checagem de conteúdo e
files status. Não é benchmark de kernel de CSV, engine já residente,
SQL lazy, grandes volumes nem desempenho de uma linguagem inteira.

| Engine | 100 linhas | 1.000 linhas | 10.000 linhas |
|---|---:|---:|---:|
| Absoluta | 62,669 | 70,306 | 79,399 |
| Python csv | 64,359 | 77,062 | 92,937 |
| DuckDB | 250,289 | 262,008 | 252,296 |
| PyArrow | 275,245 | 273,665 | 276,384 |
| Polars | 427,610 | 410,344 | 406,552 |
| pandas | 733,071 | 728,508 | 740,401 |

Faixas mínimo–máximo (ms, sem remover outliers):

| Engine | 100 linhas | 1.000 linhas | 10.000 linhas |
|---|---:|---:|---:|
| Absoluta | 53,40–73,19 | 65,46–72,86 | 76,12–81,69 |
| Python csv | 62,73–1165,08 | 71,93–82,29 | 88,71–96,32 |
| DuckDB | 234,91–1355,34 | 240,20–286,22 | 246,55–265,15 |
| PyArrow | 249,14–1397,47 | 260,43–286,31 | 262,66–292,01 |
| Polars | 400,99–1565,80 | 397,96–439,05 | 396,49–445,40 |
| pandas | 686,50–1847,58 | 700,56–774,77 | 711,91–750,32 |


A primeira escala teve outliers de aproximadamente 1,1–1,85 s nas
referências; preservados. Não estimar p95 confiável com n=7. A
Absoluta teve medianas próximas nas duas rodadas e valores
inferiores às referências em todas as três escalas nesta rodada.
A meta inicial do plano (CSV de 10 mil linhas abaixo de 5 s) foi
atendida com folga neste hardware, nestes limites. Incluindo
files init, calcular a mediana de (ms + setup_ms) de cada amostra,
não apenas somar medianas:

| Linhas | Init (mediana) | Init + run (mediana pareada) | Python csv (run) |
|---|---:|---:|---:|
| 100 | 23,831 | 88,965 | 64,359 |
| 1000 | 21,852 | 92,158 | 77,062 |
| 10000 | 23,723 | 103,364 | 92,937 |

A vantagem em relação ao stdlib não se mantém para o caso de
projeto recém-inicializado com esse custo incluído. A mediana pareada
ainda não inclui toda a configuração humana nem a verificação de
status posterior. O journal pode ser inicializado uma vez e reutilizado
dentro dos gates e limites existentes. Não reduzir proteções por placar.

## Memória observada (MiB)

Schema 2: máximo observado da soma dos RSS da árvore em execução
separada. O observador encontrou um processo Absoluta, dois processos
nas referências Python (root aproximadamente 4 MiB). Ao contrário
do v1, o filho foi observado; RSS compartilhado pode ser contado mais
de uma vez e não representa memória física exclusiva. Picos curtos
podem escapar; em 10k, Absoluta teve 9 amostras completas e intervalo
máximo observado de 10,04 ms. Apenas um passe por caso, não uma
distribuição estatística de picos. Não generalizar para outras cargas.

| Engine | 100 linhas | 1.000 linhas | 10.000 linhas |
|---|---:|---:|---:|
| Absoluta | 4,65 | 5,15 | 6,93 |
| Python csv | 18,73 | 19,25 | 21,21 |
| DuckDB | 55,23 | 55,76 | 56,03 |
| PyArrow | 49,75 | 49,66 | 51,20 |
| Polars | 56,86 | 56,64 | 58,18 |
| pandas | 92,12 | 92,13 | 94,54 |

## Correção, escopo de proteção e ergonomia

Os seis engines produziram exatamente os mesmos registros tipados
nas 126 amostras e nas 18 execuções de memória, com zeros à esquerda,
Unicode, textos vazios, NA literal e ordem preservados. A Absoluta
também produziu bytes previstos e journal selado confirmado em todas
as suas 21 amostras cronometradas e três de memória. Nenhuma entrada
foi modificada. Em outputs das referências, quoting diferente foi
aceito somente se a re-leitura tipada confirmasse a mesma semântica.

| Probe | Absoluta | Python csv | DuckDB | PyArrow | Polars | pandas |
|---|---|---|---|---|---|---|
| header_only | vazio correto | vazio correto | vazio correto | vazio correto | vazio correto | vazio correto |
| all_inactive | vazio correto | vazio correto | vazio correto | vazio correto | vazio correto | vazio correto |
| wrong_header | recusou | recusou | aceitou | recusou | recusou | recusou |
| duplicate_header | recusou | recusou | aceitou | recusou | recusou | recusou |
| missing_field | recusou | recusou | recusou | recusou | recusou | recusou |
| invalid_bool | recusou | recusou | recusou | recusou | recusou | recusou |
| invalid_int_in_unselected_row | recusou | recusou | recusou | recusou | recusou | recusou |
| invalid_utf8 | recusou | recusou | recusou | recusou | recusou | recusou |
| bare_quote | recusou | aceitou | aceitou | aceitou | recusou | aceitou |
| unclosed_quote | recusou | recusou | aceitou | recusou | recusou | recusou |
| formula_text | recusou | aceitou | aceitou | aceitou | aceitou | aceitou |
| row_limit | recusou | aceitou | aceitou | aceitou | aceitou | aceitou |
| input_byte_limit | recusou | recusou | aceitou | aceitou | aceitou | aceitou |
| field_byte_limit | recusou | aceitou | aceitou | aceitou | aceitou | aceitou |
| existing_destination | recusou | aceitou | aceitou | aceitou | aceitou | aceitou |
| missing_write_grant | recusou | N/A | N/A | N/A | N/A | N/A |

A rejeição da Absoluta preservou o destino existente e não gerou um
novo destino nas outras falhas. Sem grant de escrita, ABS-CAP-001
antes da reserva de run; schema/CSV/fórmula/conflito conhecido
ABS-RUN-008, quotas ABS-RUN-003. Os probes adversos são observações
do pipeline configurado, não testes de vulnerabilidades universais:
por exemplo, exportar texto literal e aceitar mais linhas podem ser
funcionalidades válidas de outras bibliotecas. O uso em planilhas
requer política explícita de segurança; nenhuma fórmula foi executada.
O journal registra estados operacionais, não prova segurança absoluta.

Exemplo efetivamente medido, 7 linhas não vazias:

~~~abs
read clientes from: "entrada/clientes.csv" columns:
    text id
    text nome
    bool ativo
    int centavos

ativos = filter clientes where ativo == true
save ativos to: "saida/ativos.csv"
~~~

O exemplo combina o contrato de tipos declarados, seleção e saída
numa superfície legível. As referências têm pontos fortes distintos:
Python csv funciona sem dependências extras, mas exige conversões e
tratamento de campos explícitos; pandas e Polars oferecem operações
tabulares fluentes, com schema e configuração de leitura/escrita;
DuckDB oferece SQL declarativo e analítico; Arrow oferece tipos
colunares e interoperabilidade. Os exemplos reais estão em
tooling/benchmarks/csv_worker.py, não são minificados. Na Absoluta,
files init e -r/-w tornam autorização explícita e impõem custo inicial
e aprendizado; não vender apenas o trecho de sete linhas como custo
integral. Check de tabela ainda não é executável pelo comando check
convencional neste recorte (ver F4c.4); simulate com fixture é o caminho
de inspeção disponível. O autor completou o teste manual S3 no recorte experimental; detalhes e evidências em F4c_S3_ACEITE.md. Não há estudo DX com
usuários externos e não foi medido processamento em memória residente.

## Parecer e próximos gates

- F4c.5: aprovado no escopo escolhido. Manter Rust CSV, runtime
  limitado e segurança. Não há evidência aqui para introduzir VM,
  JIT, execução paralela ou trocar engine; medir cargas relevantes
  em outra fase antes de propor alteração.
- S3 técnico: RF07/08/09/19/20 do recorte local experimental têm
  evidência nos gates F4b/E05 e F4c.4; RF10 de CSV tipado e filtros
  confirmado por F4c.1–5. Isso não equivale a segurança contra
  todo filesystem hostil, nem cobre futuros efeitos IA/API.
- A CI anterior (0fc984c) e a CI #5 do checkpoint 3ffbf24 estão
  verdes nas capturas do autor. Commit/push e [aceite manual S3](F4c_S3_ACEITE.md)
  confirmados. Direção da F4d aprovada separadamente pelo autor;
  não constitui implementação de novo formato.
- Próxima fase F4d: pesquisa E06, JSON estruturado limitado, leitura
  XLSX apenas se os limites efetivos forem demonstrados e após
  decisão do autor sobre a experiência de uso. Não pressupor que XLSX
  poderá ser promovido. Revisão de licenças e gate público continuam.
- Reproduzir a comparação crítica em visualização, IA, APIs de
  consumo e desenvolvimento backend, com contratos, equivalência,
  custos, desempenho e DX definidos antes de cada experimento.
