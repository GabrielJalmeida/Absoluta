# F4c.5a — Harness de benchmark do fluxo CSV

27/12/2026 | base validada 0fc984c, CI #4 Success (6m21s, captura do autor).
Nenhuma alteração de Rust, Cargo.toml, Cargo.lock, sintaxe, quotas ou
permissões; somente ferramentas de benchmark e documentação. A etapa
F4c.5 foi aprovada no benchmark Windows completo, ver [parecer](F4c_5_PARECER.md). O [relatório parcial](F4c_5A_RESULTADO_PARCIAL.md) foi preservado como histórico; a matriz v2 substitui a v1 sem combinar métricas.

## Trabalho comparado

```abs
read clientes from: "entrada/clientes.csv" columns:
    text id
    text nome
    bool ativo
    int centavos

ativos = filter clientes where ativo == true
save ativos to: "saida/ativos.csv"
```

Gerador histórico determinístico, sem aleatoriedade no conteúdo: nomes
com Unicode, aspas, vírgula, nova linha dentro de campo, vazio e NA como
texto; IDs com zeros à esquerda. Ordem intercalada das execuções usa
seed 20261227. Saída esperada derivada do gerador antes de rodar cada
engine, comparada registro a registro e por hash SHA-256 dos valores
tipados. Para a Absoluta, também bytes exatos e journal selado, fonte
de dados intacta, sem console. Serão 100/1.000/10.000 registros e
respectivamente 66/666/6.666 ativos. Entrada 2.568/26.038/270.188 bytes,
dentro dos limites atuais. Dois aquecimentos + sete amostras por
tamanho e engine. Seis engines completos = 126 amostras medidas,
36 aquecimentos; memória em execução separada (opcional).

Execução de processo a processo: inclui inicialização, imports, leitura,
validação, filtro, gravação e encerramento; não inclui gerar fixture,
init do journal, validação do resultado nem status. Tempo do init
registrado separadamente. Uma nova pasta temporária por operação.
Sem rede ou dados de usuários, sem sobrescrita de arquivo real.
O perfil release experimental deve ser construído pelo operador antes
da execução; capturar versão e SHA-256 do executável.

Referências: Python csv com conversão explícita, pandas, Polars, DuckDB
(consulta com materialização integral antes do filtro) e PyArrow.
Todas configuram esquema explícito, rejeitam nulos na tabela e
preservam textos vazios. O tratamento de tipos/quotes/header do parser
continua o de cada referência, não uma imitação do parser Absoluta.
Algumas bibliotecas podem aceitar entradas que a Absoluta rejeita;
o resultado representa este pipeline e estas configurações, não um
ranking universal de robustez. Apenas Absoluta tem grants/journal e
no-clobber próprios. Não comparar um pipeline SQL lazy ou um kernel
em memória com um processo CLI completo. A investigação de gargalos
em memória será separada se as medições justificarem.

Os adaptadores usam APIs documentadas de:
- pandas: https://pandas.pydata.org/docs/reference/api/pandas.read_csv.html
- Polars: https://docs.pola.rs/api/python/stable/reference/api/polars.read_csv.html
- DuckDB: https://duckdb.org/docs/data/csv/overview e https://duckdb.org/docs/current/sql/statements/copy
- PyArrow: https://arrow.apache.org/docs/python/generated/pyarrow.csv.ConvertOptions.html

Polars 2.x removeu n_threads de read_csv e alterou opções de colunas e
texto vazio. O worker passa somente opções reconhecidas na assinatura
instalada, limita POLARS_MAX_THREADS desde o lançamento e verifica o
pool efetivo de uma thread. APIs não reconhecidas falham explicitamente.
DuckDB usa CSV com dialeto e schema explícitos, sem autodetect.
Ver https://docs.pola.rs/releases/upgrade/2/ e
https://docs.pola.rs/api/python/stable/reference/api/polars.thread_pool_size.html.
Compatibilidade confirmada na execução Windows com Polars 2.2.0.

## Execução Windows

Na raiz do checkout e com Python 3.10+ instalado:

```powershell
python -B -m unittest discover -s tooling/benchmarks -p test_csv_benchmark.py -v;
cargo build -p absoluta-cli --features experimental-files --release --locked --offline;
$benchEnv = Join-Path $env:TEMP ("absoluta-f4c5-" + [guid]::NewGuid().ToString("N"));
python -m venv $benchEnv;
$benchPython = Join-Path $benchEnv "Scripts\python.exe";
& $benchPython -m pip install pandas polars duckdb pyarrow psutil;
```

O pip precisa de rede e instala apenas no venv temporário. Nenhuma
dependência Python é adicionada ao runtime da Absoluta. Versões
efetivamente instaladas registradas no JSON. Não é necessário ativar o
venv nem mudar a política de execução do PowerShell.

```powershell
$result = Join-Path "$HOME\Downloads" ("absoluta-f4c5-" + [guid]::NewGuid().ToString("N") + ".json");
& $benchPython -B tooling/benchmarks/csv_benchmark.py --absoluta ".\target\release\absoluta.exe" --require-all --memory --output $result;
$LASTEXITCODE;
$result;
```

Enviar JSON e resumo terminal. O caminho deve ser novo; não sobrescreve
relatório existente. --require-all exige as quatro bibliotecas comparativas;
--memory usa psutil instalado, em execução apartada. No schema v2,
soma o RSS observado do processo raiz e seus descendentes, sem repetir
PIDs; registra também RSS da raiz, número de processos, amostras completas
e incompletas e intervalo máximo observado. Pausa de 2 ms entre coletas,
não garantia de frequência. Picos curtos podem escapar; páginas
compartilhadas podem ser contadas mais de uma vez. Não é medida de
memória física exclusiva nem pico exato. Sem psutil ou observações
válidas, métrica nula. Não comparar com o RSS v1 (apenas processo raiz). Versão/OS/CPU/RAM/FS/commit/hash e amostras
brutas são registrados quando disponíveis. Não há alteração de quota.
--references-only permite validar apenas referências, sem chamar Absoluta;
sem --require-all as bibliotecas ausentes são registradas explicitamente.

A CLI mostra mediana e tamanho, mais observações dos casos adversos.
Amostras cujo output, código de saída ou journal falhem são excluídas
explicitamente e o resultado será failed. Não reexecutar automaticamente
uma operação falha nem marcar benchmark completo com amostras parciais.
Saída JSON continua disponível se houver erro capturável. Um engine com
falha nos casos positivos fica not_measured nos probes, não rejected.

## Casos de observação

Dois casos vazios válidos (apenas cabeçalho e todos inativos); cabeçalho
incorreto/duplicado, campo ausente, Bool inválido, Int inválido em linha
não selecionada, UTF-8 inválido, aspas fora de campo e não fechadas,
texto com fórmula sintética não executada (=1+1), limites de linhas,
bytes de entrada e campo, destino existente e falta de grant de escrita.
Na Absoluta, verificar código específico, destino ausente/preservado,
fonte intacta e estado do journal (sem reserva no grant negado; stopped
nas falhas de execução; sem tentativa de escrita antes de validar).
Nas referências, observar em vez de exigir a política Absoluta. O
sentinela testado é arquivo descartável criado pelo harness; não abrir
CSV de fórmula em planilha. A recusa de limite é caso de capacidade,
não medida de duração.

## Evidência de preparação

Executados 8/8 testes de regressão do harness (Python 3.12.16).
Matriz de referências em Linux/tmpfs, stdlib 3.12.16, pandas 2.2.3,
PyArrow 25.0.1: 63 amostras medidas aprovadas (3 tamanhos × 3 engines × 7),
18 aquecimentos, 9 execuções separadas de memória. Sem falhas; casos
vazios preservados, probes concluídos. Nas três referências configuradas,
aspas em campo não citado e fórmula sintética foram aceitas, e destino
existente foi sobrescrito. O stdlib recusou a entrada com campo acima
do seu limite padrão, não por garantia de limite global de um MiB.
Pandas/PyArrow aceitaram a amostra acima de um MiB. Evidência destas
configurações específicas, não vulnerabilidade geral das bibliotecas.

Não havia Rust/Cargo, executável Absoluta, Polars ou DuckDB neste
ambiente. Esse registro descreve somente a preparação local anterior. A matriz
Windows posterior confirmou os seis workers no mesmo ambiente.

## Correção do primeiro relatório Windows

O relatório v1 saiu com status failed por incompatibilidade Polars,
mas as 21 amostras Absoluta e os 16 casos de conformidade passaram.
Ver [resultado parcial](F4c_5A_RESULTADO_PARCIAL.md). A revisão do
harness passou em 12 testes Python no ambiente de desenvolvimento,
incluindo assinaturas simuladas do Polars, deduplicação de processos
e distinção entre erro de worker e recusa de CSV. Um teste local de
coleta em árvore observou dois processos, incluindo alocação do filho.
Uma execução curta de referências (stdlib, pandas, PyArrow) passou.
Não havia Polars, DuckDB ou Rust disponíveis nesse ambiente de correção;
a revisão foi conferida posteriormente na execução Windows completa
(126/126 amostras e 12/12 testes Python). Reutilizar o venv previamente instalado e o mesmo executável
experimental; gerar novo JSON com o comando acima, sem substituir o v1.

## Gate de saída

Relatório completo v2 analisado, hashes dos scripts e corpora conferidos,
126 amostras válidas, 36 warmups, 18 execuções de memória, 16/16 probes
Absoluta e 12/12 testes do harness no Windows. Ver
[F4c.5 Parecer](F4c_5_PARECER.md) e [resultados](F4c_5_RESULTADOS_WINDOWS.json).
F4c.5 aprovada no recorte comparativo; decisão técnica: nenhuma mudança de
runtime ou quota. Aceite manual S3 e CI do checkpoint antes da F4d.
