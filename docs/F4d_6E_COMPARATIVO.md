# F4d.6e — Comparação pareada e gate de integração

## Entrada: profiling Windows (leituras de 10.000 linhas, mediana em ms)

| Etapa | Decode tipado | Guard XML | Worksheets | Inspect | Core total |
|---|---:|---:|---:|---:|---:|
| F4d.6a | 76,1366 | 32,6549 | 38,4310 | 73,3162 | 77,5489 |
| F4d.6b | 53,2560 | 19,9746 | 28,4907 | 50,1716 | 57,0907 |
| F4d.6c | 53,0466 | 20,6068 | 27,4424 | 51,1617 | 55,5886 |
| F4d.6d | 48,1485 | 15,6591 | 27,9051 | 45,6543 | 49,0268 |

A redução acumulada do decoder é 36,76%. A fase guard foi
reduzida em 52,05%, inspect em 37,73% e Core em 36,78%.
A candidata F4d.6d passou 116 ativos em debug/release, Clippy
isolado e profiling manual; gate cumulativo permanece.

## Protocolo

1. Validação no checkout atual: tooling/benchmarks/validate_f4d6.py
   executa fmt, check, Clippy, matriz completa debug/release padrão e
   experimental, suíte PoC XLSX debug/release, testes Python de dados,
   build release experimental e smoke. Cada passo tem log completo
   em diretório novo escolhido pelo autor, contagem e código de saída;
   interrompe no primeiro erro. Não modifica arquivos-fonte.
2. tooling/benchmarks/data_compare.py recompila dois executáveis em
   snapshots temporários a partir dos mesmos inputs do checkout.
   Candidato usa o decoder atual. Baseline usa as cinco versões
   pré-F4d.6b de xml.rs, decode.rs, decode/numbers.rs,
   decode/resources.rs e decode/walker.rs (reconstrução do código
   da F4d.6a, armazenada em f4d6_baseline.zip com manifest SHA-256).
   O restante é idêntico: crates, manifests, toolchain, lockfile,
   assets e fixtures. Build release experimental, locked/offline,
   targets separados. Não é o binário histórico F4d.5, nem uma
   reprodução byte a byte; é uma baseline de código recompilada hoje.
   Não sobrescrever checkout nem target existente para reverter código.
   As compilações, cópias e verificações do oráculo ficam fora do tempo.
3. Usar a mesma máquina e versões de referência F4d.5:
   openpyxl 3.1.5, pandas 3.1.2, python-calamine 0.11.0, psutil 7.2.2.
   Reusar o venv anterior; registrar ambiente. O script recusa versões
   de referência diferentes. Verifica SHA-256 dos nove inputs do
   corpus contra o relatório histórico. Não instala nada.
4. Reusar exatamente o harness, worker e oráculos F4d.5a. Dois
   binários Absoluta, stdlib JSON, Calamine, OpenPyXL, Pandas/OpenPyXL
   conforme a operação. Inspect só Absoluta (não comparação com
   bibliotecas). Um bloco por formato/operação/tamanho (100, 1000,
   10000 linhas). Alternar posições e randomizar a ordem inicial
   de forma reproduzível. Execuções seriais e projetos temporários
   novos, 7 amostras por engine/bloco após aquecimento válido.
   42 grupos, 294 amostras de tempo, 42 aquecimentos e 42 passes
   independentes de RSS amostrada. Oito probes negativos (4 por
   binário). Registrar ordem, mediana, extremos, amostras, hash
   dos executáveis, arquivos de codec, lockfile, corpus e harness.
   Report completo apenas com todos os resultados e oráculos válidos.
   Rejeitar RSS sem observação, não fingir pico medido. Abrir relatório
   exclusivamente, preservar completo=false após erro.
5. Meta indicativa: mediana candidata <= 95% da mediana Calamine
   a 1000 e 10000 linhas (medidas lado a lado), sem regressão
   material nos demais cenários e sem perda da vantagem de memória.
   Relatar dispersão e pares; se inconclusivo repetir em condições
   controladas. Não confundir RSS amostrada com memória exata.
   Não prometer o melhor desempenho universal; se não atingir a
   meta, avaliar com o autor antes do aceite RF11.
   Windows local nao substitui CI cumulativa Windows/Linux.
   Nenhuma promoção da feature experimental nem abertura pública.

## Validação da preparação

15 testes Python (9 existentes + 6 novos) aprovados no ambiente
de preparação com provas de ordem balanceada, aborto em erro de
aquecimento, separação tempo/RSS, rejeição de RSS ausente, matriz
e restauração isolada dos arquivos de baseline. Verificados os
nove hashes de fixtures contra F4d.5. O ambiente de preparação
não tem toolchain Rust; os builds reais, smoke, matriz e resultados
do benchmark no ambiente Windows permanecem pendentes.

## Execução

    $validation = Join-Path "$HOME\Downloads" ("absoluta-f4d6e-validacao-" + [guid]::NewGuid().ToString("N"));
    python -B tooling/benchmarks/validate_f4d6.py --logs $validation;

Com a validação completa, reutilizar o Python do venv F4d.5:

    $result = Join-Path "$HOME\Downloads" ("absoluta-f4d6e-" + [guid]::NewGuid().ToString("N") + ".json");
    & $benchPython -B tooling/benchmarks/data_compare.py --output $result;

Enviar summary.json da validação e o JSON do comparativo.
A etapa F4d.6e não modifica o runtime nem declara o aceite RF11.

## Resultado Windows — 28/12/2026

Evidência: [relatório completo](F4d_6E_RESULTADOS_WINDOWS.json), protocolo
F4d.6e-paired-v1, execução em NTFS, Rust 1.100.1, Python 3.14.6,
12 processadores lógicos e 16 GiB aproximados de RAM.
Baseline e candidata recompiladas separadamente, SHA-256 distintos.

- Gate local funcional: fmt, check, Clippy padrão/experimental/PoC,
  994 ativos padrão e 1050 experimentais em debug e release,
  116 ativos na PoC em debug e release, zero falhas, um ignorado
  em cada execução (perfil manual PoC já aprovado separadamente).
  Testes Python, build release e smoke: exit 0. Log do terminal
  recebido; não se afirma que CI cumulativa passou.
- Comparativo completo: 42 grupos, 294 amostras válidas,
  42 aquecimentos e 42 passes RSS independentes, oito probes
  negativos (quatro por binário) sem alterar entrada nem publicar
  saída, com journal conferido. Versões das referências coincidem.
- XLSX filter_to_csv, mediana de sete amostras (ms, menor é melhor):

| Linhas | F4d.6a | Candidata | Calamine | OpenPyXL | Pandas/OpenPyXL |
|---:|---:|---:|---:|---:|---:|
| 100 | 53,548 | 53,347 | 59,082 | 390,272 | 800,351 |
| 1.000 | 70,854 | 70,144 | 67,612 | 420,753 | 842,258 |
| 10.000 | 145,873 | 117,816 | 99,500 | 606,981 | 1065,076 |

10 mil linhas: candidata reduz 19,23% da mediana end-to-end
da baseline (razão mediana pareada 0,808). Inspect XLSX reduz
25,78% (126,364 -> 93,788 ms). O decoder puro já havia reduzido
36,76%, mas custo de processo, segurança, I/O e journal é diferente.
A candidata é 9,71% mais rápida que Calamine aos 100 registros,
3,74% mais lenta aos 1.000 e 18,41% mais lenta aos 10.000.
A meta indicativa de 5% de vantagem nos dois tamanhos maiores
**não foi atingida**. Com as medianas atuais, os alvos seriam
64,232 e 94,525 ms, exigindo reduzir 5,912 e 23,291 ms.

RSS de árvore amostrada, um passe separado (MiB, não pico exato):

| Linhas | F4d.6a | Candidata | Calamine | OpenPyXL | Pandas/OpenPyXL |
|---:|---:|---:|---:|---:|---:|
| 100 | 5,59 | 5,61 | 18,29 | 41,54 | 85,29 |
| 1.000 | 5,89 | 5,89 | 18,89 | 41,73 | 85,27 |
| 10.000 | 9,60 | 9,75 | 22,83 | 44,11 | 87,94 |

A vantagem externa de memória permanece (~57% menor RSS que
Calamine no maior corpus); pequena alta de RSS sobre a baseline
deve ser observada novamente. Conversão JSON (10 mil) 75,366 vs
76,220 ms baseline, stdlib JSON 84,032 ms. Inspect CSV de 100 linhas
apresenta aumento de 14,38% da mediana (41,245 -> 47,176 ms);
conversão JSON de 100 linhas aumento de 5,05% (66,973 -> 70,357 ms).
São cenários sem alteração proposital do codec: investigar ruído
de execução/IO e repetir, sem declarar ausência de regressão material.
Referências não executam o mesmo sistema de capacidades e journal:
o comparativo mede a tarefa completa, não igualdade de contratos
de segurança nem superioridade universal de linguagem.

**Decisão:** aceitar a evidência e a matriz local; não aprovar ainda
a meta competitiva, RF11 ou promoção. Continuar [F4d.6f](F4d_6F_PERFIL_CLI.md)
para localizar a sobrecarga do caminho real sem remover validações.
