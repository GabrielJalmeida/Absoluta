# F6c.4 / E3 — Comparação verificada e decisão experimental

30/12/2026. PR #42 head `3129f3a61845d8584006f2c22c9831dc0c1b65da`,
test merge `184b76094bbf01b68fe6d1e55e3964849eb0dcc6`.
PR #42 integrado na main `0645049225619135e5a6ff2ca192719424ca32d0`
após 15/15 CI, 3/3 distribuição, 2/2 comparação.
[Protocolo pré-registrado](F6C_4C_EXECUTOR_COMPARISON.md).
[CI](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52759726339),
[distribuição](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52759726373),
[E3 Linux/Windows](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52759726411).
A evidência estruturada preserva métricas, hashes e registros das
trincas [E3_RESULTS.json](evidence/E3_RESULTS.json).

## Evidência revisada

60/60 processos independentes (30 por SO), 12.000/12.000 sucessos
medidos, 240 cancelamentos gateados, 10.765 leituras válidas de
memória e uma faltante (Linux puro A, ainda com leituras válidas).
Nenhuma leitura inválida na matriz final. 14/14 testes E3 release
em cada job dedicado (benchmark ignorado na suite normal).
Conferidos ZIPs, CRC, digests do GitHub, commit testado, SHA dos
sources em LF/CRLF, hashes do binário e logs, ordem/identidade/
unicidade de todos os tickets, orçamento/resultado/receipts
verificados no Rust, contagem, medições e recomputação independente
do resumo e do IC bootstrap. Raw logs e medições por processo nos
artefatos com retenção de 14 dias. Hashes ZIP:
- Linux artifact 18243614275:
  `67538d53b32c44f85ec1f1ec5da3db72e190e799217a93f6d36f4f9af74ee77c`
- Windows artifact 18245047216:
  `3ae02222be6426d89ffae26b11c151a501c2287b0d5b1e3bb9a0b2870a2f3545`

Run anterior 52759146517: Linux 30/30 e Windows 14/14 testes
funcionais, mas coletor recusou RSS/HWM do primeiro processo
Windows puro A. O log confirma 200 sucessos + 4 cancels; não houve
as 30 medições Windows exigidas nessa tentativa. Amostras transitórias
inválidas/faltantes passaram a ser registradas separadamente,
validade de pelo menos uma leitura por processo mantida e matriz
inteira repetida. Sem mudar threshold, carga ou executor.

## Matriz final — carga mista

| Host / modelo | req/s mediana | p95 (ms) | p99 (ms) | worker ocupado (%) | I/O ocupado (%) | pico RSS mediano (MiB) | cancel p95 descritivo (ms) |
|---|---:|---:|---:|---:|---:|---:|---:|
| Linux A | 134.35 | 110.03 | 111.57 | 93.39 | 93.34 | 3.88 | 3.20 |
| Linux B | 133.40 | 110.69 | 114.87 | 93.27 | 93.07 | 3.91 | 2.14 |
| Linux C | 139.26 | 119.21 | 120.45 | 0.049 | 97.06 | 3.91 | 3.19 |
| Windows A | 128.46 | 113.49 | 115.78 | 91.35 | 91.27 | 4.85 | 4.66 |
| Windows B | 126.95 | 115.22 | 120.14 | 90.61 | 90.36 | 4.89 | 4.67 |
| Windows C | 135.43 | 122.32 | 124.62 | 0.086 | 96.18 | 4.87 | 4.73 |

Puro p95 Linux A/B/C = 4.310/4.295/4.309 ms; Windows =
6.299/6.276/6.278 ms. Puro throughput mediano Linux A/B/C =
1871.93/1888.03/1868.96 req/s; Windows =
1451.00/1489.89/1548.43 req/s. Não comparar hosts entre si.

| Host / candidato | ganho misto médio pareado (%) | IC bootstrap 95% | regressão p95 puro (%) | screen |
|---|---:|---:|---:|---|
| Linux B | -0.42 | [-0.76,-0.07] | -0.36 | não |
| Linux C | +3.86 | [3.03,4.56] | -0.04 | não |
| Windows B | -1.17 | [-1.49,-0.88] | -0.37 | não |
| Windows C | +5.39 | [5.05,5.74] | -0.33 | não |

Cinco pares por host, IC de reamostragem apenas descritivo; p99
nearest rank de 1.000 sucessos por modelo/workload/host. A
ocupação mede o tempo em que slots estão atribuídos, não CPU.
RSS é pico amostrado de working set/RSS, não quota de heap. Lag
de cancelamento 20 observações por modelo/workload/host, sem SLO.

## Conclusão e decisão

**A é o baseline provisório para o MVP do perfil A**: os três
modelos passam os invariantes do recorte; B acrescenta ponte sem
ganho e C libera compute durante espera mas não atende o limiar
pré-aprovado de throughput >=25% nos dois SOs. C aumenta p99
misto e ocupa quase todo o recurso fake I/O limitado. Com inputs
inteiros e cálculo mínimo, C deixa compute livre (não é redução
idêntica de consumo de CPU), porém o gargalo é I/O artificial.
Não promover B ou C agora; manter apenas como fixtures de teste.
Não implementar três runtimes de produção. A escolha é restrita
à carga sintética, não uma afirmação de superioridade geral.

Reavaliar se carga representativa do ERP incluir compute pesado,
I/O, mais concorrência, SLO e custo suficientes; repetir com
trace aberto e mesma autoridade/limites após gates adequados.
Não adotar Tokio/Axum/HTTP/DB ou forma de sintaxe neste E3.
G3/E7a/G4/G6 continuam abertos conforme revisão restrita de G3a:
isolamento de árvore/startup, quota física agregada, autoridade,
auth, persistência, transporte e efeitos reais não foram provados.
