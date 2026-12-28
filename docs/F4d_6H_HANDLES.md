# F4d.6h — empréstimo de handles e comparação ponta a ponta

## Motivação

F4d.6g comprovou redução pareada do workload puro (-6,15% a 10 mil
linhas). O perfil F4d.6f mostrou que, além do decoder, a admissão,
leitura e publicação são custos relevantes. Não usar resultados
de perfil instrumentado como medição de competição.

## Alteração limitada

- A verificação de diretório obtém visão emprestada de std::fs::File
  do mesmo Dir mantido aberto, usando a API segura AsFilelike
  reexportada por cap-std (versão já presente no Cargo.lock).
  Mantém a função handle_facts existente: os mesmos metadados,
  verificação de tipo, reparse point no Windows, volume, identidade,
  links, comprimento e mtime, sem reabrir um caminho ambiente.
  Não há uso de unsafe no código Absoluta, nova dependência,
  alteração de configuração ou alteração de lockfile.
- A caminhada verify_chain empresta o anchor na primeira iteração;
  cada diretório subsequente continua sendo aberto e possuído
  normalmente. Conserva todas as chamadas exact_entry,
  symlink_metadata, open_dir_nofollow, directory_identity e as
  comparações de identidades novas e fixadas. Não memoriza
  metadados nem suprime rechecagens. O orçamento mantém os mesmos
  débitos lógicos, inclusive quando a cadeia está vazia.
- ResourceObservation e DirectoryIdentity do vínculo e journal
  passam pelo mesmo helper; permanecem as validações existentes.
  Clones para transferir posse a sessões e estruturas duráveis
  não são removidos. Nenhuma mudança de sync_all, no-clobber,
  recovery, grants, limites, ordering do journal ou decoder XLSX.

A diferença intencional é que deixa de existir a operação de
duplicação temporária do handle e a possibilidade de falhar
especificamente nessa duplicação. Todos os erros e checagens
da consulta de metadados propriamente dita seguem no contrato.
Isso não torna o adaptador resistente a toda mutação concorrente;
o recorte de filesystem local controlado permanece.

API consultada:
- https://docs.rs/cap-std/latest/cap_std/#reexports
- https://docs.rs/io-lifetimes/latest/io_lifetimes/trait.AsFilelike.html
- https://docs.rs/cap-std/latest/src/cap_std/fs/dir.rs.html

## Validação

Três testes Rust adicionais comparam os fatos completos com
o caminho de duplicação anterior, exercitam a vida útil de
handles, volume incompatível e orçamento (0, 1, 2 créditos e
cadeia vazia). Reexecutar toda suíte de CLI experimental e smoke
(principalmente rejeições, hardlinks, links, no-clobber, journal,
archive, conversão e inspect). A variante padrão não recebe novos
poderes. Os testes do módulo file_adapter são condicionais à
feature experimental; a contagem final da matriz será observada.

O harness compare_fs.py reutiliza os oráculos F4d.5 e infraestrutura
F4d.6e. Restaura em snapshot separado somente os três arquivos
originais do adaptador e usa o mesmo decoder F4d.6g em ambos.
Compila binários independentes offline release e registra hashes,
versões, corpus, ordens e amostras. Testes Python: 5/5 aprovados
na preparação. Rust indisponível nessa preparação; cotejo de
compilação, Clippy, matriz cumulativa, CI e desempenho pendentes.

15 blocos (JSON e XLSX filter_to_csv; CSV, JSON e XLSX inspect;
100, 1.000, 10.000 linhas). Compara antes/depois em todos os blocos,
acrescenta Calamine nos três de conversão XLSX:
33 grupos, 231 medições de tempo, 33 aquecimentos, 33 passagens
RSS independentes (observação amostral, não pico exato) e oito probes
negativos para sete repetições. Não instala nada, não modifica o
checkout, não usa documentos reais. Ordem rotacionada e serial.
Toda amostra, incluindo aquecimentos e RSS, deve validar bytes
de entrada/saída, conteúdo, preview e journal dos fluxos Absoluta.
Sem afirmar ganho antes da comparação. Meta Calamine: candidata
<= 95% da mediana medida no mesmo protocolo a 1.000 e 10.000 linhas.
Se piora ou ausência de evidência, isolar/decidir o que manter;
não eliminar verificações nem sincronização para forçar resultado.

## Comandos Windows

    cargo fmt --all;
    cargo check --workspace --locked --offline;
    cargo test -p absoluta-cli --features experimental-files --lib --locked --offline --quiet;
    cargo test -p absoluta-cli --features experimental-files --test adapter_api --release --locked --offline --quiet;
    cargo clippy --workspace --features absoluta-cli/experimental-files --all-targets --locked --offline -- -D warnings;
    cargo build -p absoluta-cli --features experimental-files --release --locked --offline;
    python scripts/ci/smoke_files.py;
    python -B -m unittest discover -s tooling/benchmarks -p test_compare_fs.py -v;

Reusar o Python de benchmarks F4d.5 com python-calamine 0.11.0 e
psutil 7.2.2. Se o ambiente temporário não estiver mais disponível,
recriar explicitamente. Rodar com resultado novo:

    $result = Join-Path "$HOME\Downloads" ("absoluta-f4d6h-" + [guid]::NewGuid().ToString("N") + ".json");
    & $benchPython -B tooling/benchmarks/compare_fs.py --output $result;

Encaminhar resumo e JSON para decisão da próxima otimização.
RF11, validação cumulativa e CI ainda pendentes; sem commit desta
etapa até o gate. F5 não iniciada.


## Resultado Windows — 28/12/2026

Fmt, check, Clippy experimental, build release e smoke integral
aprovados. CLI experimental lib: 83 ativos, zero falhas, um ignorado;
adapter_api: 57 ativos, zero falhas. Cinco testes Python aprovados.
Relatório [F4d_6H_RESULTADOS_WINDOWS.json](F4d_6H_RESULTADOS_WINDOWS.json)
completo: 231 medições, 33 aquecimentos, 33 passagens RSS, oito probes.
Todos os oráculos do protocolo passaram.

| Formato | Operação | Linhas | F4d.6g ms | F4d.6h ms | Redução | Razão pareada mediana |
|---|---|---:|---:|---:|---:|---:|
| csv | inspect | 100 | 47.867 | 43.609 | +8.90% | 0.907 |
| csv | inspect | 1000 | 47.766 | 51.480 | -7.78% | 1.079 |
| csv | inspect | 10000 | 49.712 | 49.516 | +0.40% | 1.008 |
| json | filter_to_csv | 100 | 66.319 | 69.220 | -4.37% | 1.060 |
| json | filter_to_csv | 1000 | 64.252 | 66.603 | -3.66% | 1.003 |
| json | filter_to_csv | 10000 | 75.699 | 73.352 | +3.10% | 0.991 |
| json | inspect | 100 | 40.892 | 41.157 | -0.65% | 1.043 |
| json | inspect | 1000 | 50.228 | 49.372 | +1.71% | 1.005 |
| json | inspect | 10000 | 65.563 | 54.742 | +16.50% | 0.932 |
| xlsx | filter_to_csv | 100 | 68.906 | 68.813 | +0.14% | 1.016 |
| xlsx | filter_to_csv | 1000 | 68.145 | 67.402 | +1.09% | 0.983 |
| xlsx | filter_to_csv | 10000 | 128.603 | 124.089 | +3.51% | 0.991 |
| xlsx | inspect | 100 | 43.513 | 46.426 | -6.70% | 1.034 |
| xlsx | inspect | 1000 | 48.617 | 49.558 | -1.94% | 1.002 |
| xlsx | inspect | 10000 | 93.973 | 93.074 | +0.96% | 0.980 |


Na conversão XLSX de 10 mil linhas, a redução das medianas é 3,51%,
mas a razão mediana pareada é 0,991 (cerca de 0,9% de redução).
Há regressões observadas em vários cenários, incluindo 1.000 CSV
inspect (-7,78% de redução) e 100 XLSX inspect (-6,70%).
A distinção entre ruído, efeito da plataforma e regressão sistemática
não está demonstrada. Não há ganho transversal comprovado. Calamine
mediu 58,808 / 69,442 / 101,259 ms; candidata 68,813 / 67,402 / 124,089 ms.
A meta de vantagem de 5% a 1.000 e 10.000 linhas não foi atingida.
RSS de árvore amostrado a 10 mil linhas para conversão: candidata
9,56 MiB, Calamine 24,13 MiB; não é pico exato nem prova universal.

**Decisão F4d.6i:** não consolidar a mudança de handles. Restaurar os
três arquivos do adaptador e o arquivo de testes à versão conhecida
F4d.6g (reposição dos arquivos originais efetivamente entregues);
os três testes específicos do empréstimo deixam de fazer parte da
suite ativa. Manter scripts de comparação, documentação e evidências
F4d.6h como histórico; nenhuma mudança no Cargo.lock. A regressão
funcional não foi observada, mas a vantagem de desempenho não
justifica consolidar a alteração neste checkpoint. Essa decisão
não invalida o ganho puro F4d.6g, que permanece.
