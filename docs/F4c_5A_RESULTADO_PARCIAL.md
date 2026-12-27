# F4c.5a — Primeiro resultado comparativo (parcial)

27/12/2026 | Base de produção 0fc984c.
Registro histórico: a rodada v2 posterior foi aprovada, ver [parecer F4c.5](F4c_5_PARECER.md).
Fonte: JSON schema v1 e log PowerShell entregues pelo autor; hashes
dos três scripts originais conferidos com o relatório. Não é parecer
final nem autorização de promoção da feature.

## Ambiente e validação

Windows x86_64, NTFS, 12 CPUs lógicas, Rust/Cargo 1.100.1,
Python 3.14.6, pandas 3.1.2, Polars 2.2.0, DuckDB 2.0.1, PyArrow 27.0.0.
Build release experimental e 8 testes originais do harness aprovados.
Relatório exit 1, status failed: 105/126 amostras cronometradas válidas,
30 aquecimentos aprovados, cinco engines válidos em três tamanhos.
Polars falhou nos três primeiros aquecimentos por parâmetro n_threads
não aceito. Nenhuma medição de Polars válida. Seus probes v1 não servem
como evidência de recusa de CSV: o worker nem funcionava.

## Medianas em milissegundos

| Engine | 100 linhas | 1.000 linhas | 10.000 linhas |
|---|---:|---:|---:|
| Absoluta | 64,899 | 71,079 | 80,136 |
| Python csv | 72,893 | 78,392 | 95,893 |
| DuckDB | 276,060 | 268,157 | 276,096 |
| PyArrow | 287,392 | 289,190 | 294,544 |
| pandas | 797,223 | 791,915 | 801,554 |
| Polars | não medido | não medido | não medido |

Sete amostras por engine válido e tamanho, entradas de 2.568,
26.038 e 270.188 bytes; saídas de 66, 666 e 6.666 registros ativos.
Medida de processo completo, inclui startup/imports, leitura, filtro,
escrita e encerramento; não inclui geração de fixture, init do journal,
verificação de saída e status. Medianas do init Absoluta: 25,683,
23,486 e 24,019 ms, fora do tempo acima. Somar medianas é ilustrativo,
não a mediana real de um fluxo de inicialização e execução combinado.
Em 10k, a soma ilustrativa é 104,155 ms, frente a 95,893 ms da
referência stdlib. Não afirmar vantagem de velocidade em todo uso.
Escalas pequenas e startup relevante; não é benchmark de codec isolado,
nem comparação de engines residentes ou grandes dados. Outliers mantidos.

## Correção e contrato

Absoluta: 21/21 amostras cronometradas válidas, bytes previstos, hashes
tipados e journal verificado; 16/16 probes de contrato aprovados
(2 casos vazios válidos e 14 recusas controladas). Os quatro demais
engines utilizáveis também passaram em 21/21 amostras cada.
Nas configurações usadas, DuckDB aceitou cabeçalhos incorretos e
duplicados e aspas não fechadas; stdlib, pandas e PyArrow aceitaram
aspas em campo não citado. As quatro referências utilizáveis gravaram
texto de fórmula sintética e sobrescreveram destino sentinela; aceitaram
a amostra acima do limite de linhas Absoluta. Essas observações são
do pipeline configurado, não vulnerabilidade universal das bibliotecas,
nem equivalência de políticas de autorização. Nenhuma fórmula executada.
A limitação de tamanho da Absoluta é parte de seu contrato atual, não
prova de capacidade superior em grande escala.

## Revisão da instrumentação

O RSS v1 observava apenas a raiz. Os valores muito semelhantes entre
bibliotecas Python sugerem possível medição do inicializador do venv
em vez do interpretador real; hipótese não confirmada no Windows.
Não usar os valores v1 para ordenar consumo de memória. Schema v2
mede soma do RSS observado da raiz e descendentes, com PIDs únicos,
contagem e intervalo de amostras, além do RSS da raiz separado. Páginas
compartilhadas podem ser contadas repetidamente e picos podem escapar.
Ver https://psutil.readthedocs.io/en/latest/.

O worker Polars escolhe opções compatíveis com a assinatura disponível,
sem remover controles de schema; verifica pool de uma thread configurado
antes do import. Ver documentação de migração Polars 2.x:
https://docs.pola.rs/releases/upgrade/2/ e documentação do pool:
https://docs.pola.rs/api/python/stable/reference/api/polars.thread_pool_size.html.
Engines que falham na matriz positiva agora têm probes not_measured.

12 testes Python da revisão aprovados no ambiente de desenvolvimento,
com assinaturas Polars simuladas, teste de amostragem de árvore real
em Linux e smoke de referências stdlib, pandas e PyArrow. Não houve
execução da revisão com Polars real ou com o binário Windows aqui.

## Decisão

Repetir toda a matriz no mesmo ambiente, gerar JSON novo, preservar o
relatório inicial como evidência parcial. Nenhuma mudança em código Rust,
sintaxe, limites, dependências de produção, política ou feature. Não
fechar F4c.5 nem S3 antes da avaliação dos resultados completos.
