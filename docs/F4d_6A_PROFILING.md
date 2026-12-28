# F4d.6a — Diagnóstico de desempenho XLSX

Decisão aprovada pelo autor após [F4d.5](F4d_5_PARECER.md):
a Absoluta deve buscar liderança em operações relevantes de dados,
IA, automação, backend e APIs, sem reduzir garantias para ganhar tempo.

## Implementação

O baseline de 10.000 linhas é 152,830 ms contra 106,837 ms do wrapper
Calamine. A diferença não identifica a causa. O decoder XLSX usa
verificação do envelope ZIP, descompressão com verificação física,
guard XML e validação/materialização de células, incluindo outras
abas. A execução real adiciona interpretação, preflight, budgets,
I/O, journal e serialização.

Instrumentação **somente na compilação cfg(test) da PoC XLSX isolada**
por macro `profile_step!`. No build normal a macro expande à mesma
expressão anterior, sem clocks, registros, flags ou configuração
extra. O teste usa o decoder verdadeiro, não uma reimplementação.
Nada é alterado em tipos, permissões, limites, ordenação, tratamento
de erros, publicação de dados ou lockfiles.

Tempos exclusivos por amostra (ns), sem incluir a verificação do
oráculo e sem spans aninhados:
- schema: schema declarado;
- envelope: leitura/verificação de framing ZIP;
- zip_index: abertura da estrutura ZIP e consistência de cabeçalhos;
- physical: leitura, descompressão bounded e integridade física;
- xml_guard: inspeção XML para cada parte;
- graph: fechamento do grafo e identificação das planilhas;
- resources: shared strings e estilos;
- worksheets: scanner/materialização ou preview de todas as abas;
- residual: demais instruções, incluindo checagens individuais de
  metadados, movimentação, temporização e outros custos não atribuídos.

A mediana do residual é computada por amostra. As medianas dos estágios
não precisam somar a mediana total. Contagens de chamadas registradas
e verificadas por amostra. Reserva de expansão medida à parte.
Nenhum clock no loop de células, nem saída dentro da janela medida.

Sete amostras release e um aquecimento por função/tamanho de fixture
(100/1000/10000), sem limite aumentado. A prévia é validada em valores,
categorias, contagens e nomes; leitura tipada verifica todas as células,
origens e ordem. Dois testes normais verificam resultado idêntico com
instrumentação e preservação do erro na entrada corrompida.
O teste de desempenho é manual, ignorado normalmente (não é falha).

Exemplo separado `data_profile` usa Core normal, em processo,
com o decoder real, bridge canônico, filter_eq e serialização CSV.
Mede read (decode + bridge), filter, save e total; valida todas as
células originais, filtradas, proveniência e bytes da saída após
cada amostra. Não inclui interpreter, runtime budgets/declared
expansion, host, startup externo ou filesystem/journal. Assim não
subtrair a mediana do exemplo da mediana end-to-end e atribuir a
diferença a uma causa única. Os tempos são complementares.

## Validação necessária

    cargo fmt --manifest-path tooling/xlsx-poc/Cargo.toml;
    cargo fmt --all;
    cargo clippy --manifest-path tooling/xlsx-poc/Cargo.toml --all-targets --locked --offline -- -D warnings;
    cargo test --manifest-path tooling/xlsx-poc/Cargo.toml --release --locked --offline --quiet;
    cargo test --manifest-path tooling/xlsx-poc/Cargo.toml --release --locked --offline --lib profiling::profile_xlsx_phases -- --exact --ignored --nocapture;
    cargo run -p absoluta-core --example data_profile --release --locked --offline --quiet;

O ambiente de preparação não possui compilador Rust. Revisão estática
e conferência do arquivo compactado realizadas; compilação, testes
e medições reais dependem do Windows e posterior CI.

## Sequência de engenharia e critérios

F4d.6a: registrar tempos de cada fase e contagens; não otimizar
pensando que toda diferença é culpa do journal ou retirar validações.

F4d.6b: analisar e reduzir trabalho duplicado com prova de equivalência
e testes negativos; F4d.6c: aperfeiçoar decoder XLSX mantendo bounds,
framing, CRC, grafo, fórmulas, tipos, erros, abas e integridade;
F4d.6d: otimizar bridge, filtragem e alocações se dados comprovarem
gargalos; F4d.6e: rodar benchmark reproduzível com versões fixadas e
mesmo computador, comparar baseline e candidato com alternância de
execuções, amostras completas, memória e dispersão.

Meta prioritária: superar a mediana do Calamine no workload XLSX a
1.000 e 10.000 linhas com margem mensurável (alvo indicativo de
pelo menos 5%, em nova comparação no mesmo ambiente), sem degradar
materialmente os outros cenários nem perder a vantagem de memória.
O baseline fixo de 106,837 ms é referência, não limite comparável
em computadores diferentes. Sem prometer vitória universal; se a
meta não for alcançável dentro das garantias, registrar evidência e
decidir com o autor antes de avançar. Nenhuma medição inválida conta.
Toda otimização exige regressões, smoke de permissões/journal e CI
Windows/Linux; sem promoção da feature experimental.

Diretriz transversal permanente: pesquisa de referências, protótipos,
benchmark de correção e desempenho antes/depois, limites explícitos
e avaliação de segurança/manutenibilidade. Estender o mesmo processo
às futuras APIs de consumo e construção, IA, automação e visualização.

## Evidência recebida

106 ativos aprovados na PoC release, um profiling ignorado na suíte e aprovado explicitamente. Clippy e fmt aprovados; exemplo Core validado. 10.000 linhas: tipado 76,1366 ms (guard 32,6549; worksheets 38,4310); inspect 73,3162 ms; Core 77,5489 ms. Ver [F4d.6b](F4d_6B_ALOCACOES_XML.md).
