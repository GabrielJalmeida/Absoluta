# Resultado da comparação — preparação pública F5

Evidência de 28/12/2026, [workflow preview #1](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52412347792), commit de teste `1a4ec38877eaf2ed6c37e5fdd2e405668f61d744` (merge de teste do PR #13), integrado à main em `b6bfbbbc5cb7c58a9cde8ce16b685208c4876852`. O runtime não foi modificado nesse PR. [CI #56](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52412347739): validação Windows/Linux, perfis de desempenho e auditoria de dependências aprovados; macOS opcional não executado.

## Metodologia
- JSON integral: [PUBLICACAO_BENCHMARK_WINDOWS.json](PUBLICACAO_BENCHMARK_WINDOWS.json). SHA-256 dos bytes originais (LF): `3cfe184f4da4efefad56fb78eb91433832601f0f7e9d7c5a714597345e9b3be4`.
- Windows Server 2025, NTFS, AMD64 Family 25 Model 1 Stepping 1, 2 CPUs lógicas, 8.584.425.472 bytes de RAM; Python 3.12.10, Rust 1.100.1.
- Referências: python-calamine 0.11.0, openpyxl 3.1.5, pandas 3.1.2, psutil 7.2.2. Protocolo F4d.5a-v1: 27 grupos, 27 aquecimentos, 189 amostras válidas (7 por grupo), medição de memória separada por grupo; zero grupos omitidos, 4 sondas negativas aprovadas, `complete=true`.
- Conversão ponta a ponta: inicialização do processo, leitura, filtragem e criação exclusiva de CSV, sem misturar tempo puro de biblioteca com o total. Journal da Absoluta verificado; a referência não oferece a mesma semântica de capacidades/journal. Entradas sintéticas e resultados verificados pelo oráculo existente. RSS é pico **amostrado** da árvore de processos, não um limite exato.

## XLSX → CSV: tempo mediano (ms)

| Linhas | Absoluta | Calamine | OpenPyXL | Pandas/OpenPyXL |
|---:|---:|---:|---:|---:|
| 100 | 75,995 | 56,716 | 313,555 | 639,343 |
| 1.000 | 82,819 | 59,353 | 340,565 | 668,113 |
| 10.000 | 125,646 | 103,519 | 598,257 | 976,429 |

## XLSX → CSV: RSS amostrado (MiB)

| Linhas | Absoluta | Calamine | OpenPyXL | Pandas/OpenPyXL |
|---:|---:|---:|---:|---:|
| 100 | 5,574 | 16,645 | 37,988 | 75,680 |
| 1.000 | 5,457 | 17,586 | 38,652 | 75,691 |
| 10.000 | 9,098 | 21,316 | 40,457 | 79,121 |

Calamine teve menor tempo nos três volumes. Em 10 mil linhas, a Absoluta demorou 21,37% a mais do que Calamine, com RSS amostrado 57,32% menor. OpenPyXL demorou 4,76 vezes e Pandas/OpenPyXL 7,77 vezes o tempo da Absoluta. Não implica liderança universal nem desempenho em volumes maiores do que os testados.

## JSON → CSV (ms)

| Linhas | Absoluta | stdlib JSON |
|---:|---:|---:|
| 100 | 75,084 | 53,004 |
| 1.000 | 78,668 | 55,815 |
| 10.000 | 92,356 | 80,312 |

Em 10 mil linhas: RSS 7,055 MiB Absoluta contra 20,652 MiB stdlib.

## Inspect, somente Absoluta (ms)

| Linhas | CSV | JSON | XLSX |
|---:|---:|---:|---:|
| 100 | 45,315 | 44,736 | 46,972 |
| 1.000 | 46,322 | 47,647 | 49,510 |
| 10.000 | 53,424 | 61,061 | 90,296 |

Todos os quatro probes de documentos malformados confirmaram exit 3, diagnóstico ABS-RUN-008, arquivo original preservado, nenhuma saída e journal verificado.

## Limites e decisão

Este é um runner hospedado, não o PC do autor. Comparações históricas de máquinas diferentes não demonstram regressão nem ganho. A evidência não exige superar Calamine como condição de publicação. Otimizações refinadas permanecem adiadas conforme decisão anterior do autor. Nenhuma mudança de sintaxe, código Rust, lockfiles ou autorização de publicação neste registro. A distribuição pública e a F6 continuam dependentes dos [gates de publicação](PUBLICACAO.md).
