# F4d.4f.3 — Inspeção documental real experimental

Gate de entrada aprovado localmente no Windows: F4d.4f.2, matriz
986 padrão / 1036 experimental nos dois perfis, zero falhas,
um ignorado por configuração e exit 0. CI do checkpoint ainda pendente.
A etapa foi aprovada localmente no Windows; não é autorização de produção.

## Uso

A mesma sintaxe de simulação vale no executor experimental autorizado:

    inspect clientes from: "entrada/clientes.xlsx"
    show clientes sheets

    inspect clientes from: "entrada/clientes.xlsx" sheet: "Clientes"
    show clientes columns
    show clientes

    inspect clientes from: "entrada/clientes.csv"
    show clientes columns
    show clientes

    inspect clientes from: "entrada/clientes.json"
    show clientes

Exige build com experimental-files, journal vinculado ao projeto e
permissão de leitura. Exemplo (em âncora de projeto válida, após build):

    absoluta files init projeto/programa.abs
    absoluta projeto/programa.abs -r entrada
    absoluta files status projeto/programa.abs

O executável usado deve ser o build experimental atual, não uma
instalação antiga no PATH. Não requer -w para inspecionar. Caminhos
relativos ao diretório da fonte, conforme E05; nenhuma alteração de
sintaxe, tipos, lockfile ou dependências. O exemplo de simulação não
acessa arquivos reais até ser preparado explicitamente no projeto.
O smoke prepara uma âncora sintética descartável e usa o binário
release recém-compilado.

## Autorização e contrato

- inspect é fs.read; show é console.write. Um Document de inspeção
  é snapshot imutável, não Table tipada; não pode ser salvo/filtrado e
  não confere permissões novas ao script. A operação não escreve o
  documento. A infraestrutura do host ainda registra o journal
  durável, separado dos efeitos do script.
- O checker comum continua rejeitando documentos antes da execução.
  Somente a preparação experimental explícita cria um CheckedProgram
  habilitado para a porta confiável. A flag interna é compartilhada
  com tabelas e não constitui grant. Um programa preparado para
  simulação continua rejeitado na porta real, inclusive se a
  inspeção estiver em ramo não selecionado.
- A análise conservadora prova todos os caminhos possíveis e aplica
  grants e teto de policy antes de console, leitura ou reserva de run.
  O Core repete essa preflight conforme a capacidade real do port.
  O port legado textual admite CSV e JSON quando todos os candidatos
  comprovados são textuais; qualquer candidato XLSX exige supports_xlsx,
  inclusive ramo inativo. A extensão não é heurística:
  extensão validada, opções conforme F4d.4f.2.
- A leitura binária exige site previamente comprovado e extensão .xlsx;
  CSV/JSON passam pela leitura textual UTF-8. A simulação permanece
  separada: nenhum fallback para disco.
- Reutiliza ReadSession, BoundProject, journal e verificações de
  identidade do E05/F4d.4e sem relaxar limites de leitura, trabalho,
  saída e materialização. O snapshot completo é validado antes de show;
  metadados/preview não modificam arquivos. Não há leitura parcial
  heurística, execução de fórmulas ou resolução de links externos.
- Erros conhecidos de leitura física: fs.read failed-known; retorno
  bem-sucedido do snapshot com decode inválido: fs.read confirmed e
  run sealed-stopped. Incerteza preservada, sem retry/fallback/replay.
  A saída de instruções anteriores já concluídas não é revertida.
- Modelo experimental de segurança, não garantia de sandbox de OS
  nem de snapshot atômico em filesystem hostil. Nenhuma promoção
  automática da feature.

## Validação

8 novos testes Core experimentais (document_file_port): porta textual,
binária, caminhos possíveis, autoridade/policy/console, isolamento do
checker de simulação, decode integral, erros da porta e budgets.
Atualização do teste que anteriormente bloqueava toda inspeção real:
agora prova gate explícito e mantém rejeição do programa de simulação.

6 novos testes físicos adapter_api: três formatos sem grant de escrita,
journal e grant obrigatórios, candidatos/policy, conteúdo inválido,
hardlink/limite físico e rejeição de save Document. Smoke adicional
com preview idêntico em relação às fixtures, negação de grant,
input intacto, quatro leituras, nenhuma gravação de script e journal
selado; workbook corrompido falha sem emitir preview.

    cargo fmt --all;
    cargo check --workspace --locked --offline;
    cargo test -p absoluta-core --features experimental-files --test document_file_port --test document_simulation --locked --offline --quiet;
    cargo test -p absoluta-cli --features experimental-files --test adapter_api --release --locked --offline --quiet;
    cargo test -p absoluta-cli --test document_simulation_cli --test depth_cli --locked --offline --quiet;
    cargo clippy --workspace --all-targets --locked --offline -- -D warnings;
    cargo clippy --workspace --features absoluta-cli/experimental-files --all-targets --locked --offline -- -D warnings;
    cargo build -p absoluta-cli --features experimental-files --release --locked --offline;
    python scripts/ci/smoke_files.py;

Depois: matriz completa debug/release nos dois modos, auditoria e
checkpoint Git/CI conforme F4d.5. Prevê 986 padrão e 1050 experimental
(14 testes exclusivamente experimentais novos); contagem real do
autor prevalece. Smoke Python verificado sintaticamente, fixtures
reconferidas; compilação e execução do patch dependem da validação
Windows/CI, pois o ambiente de preparação não possui Rust.

Próximo: F4d.5 homologação RF11, benchmarks comparativos reproduzíveis
e gate de publicação posterior. Sem mudança de prioridade de backend,
APIs, automação e IA.

## Evidência local recebida

Matriz Windows após F4d.4f.3: 994 ativos padrão e 1050 experimentais, debug e release; zero falhas, um ignorado e exit 0 por configuração. Previsão anterior do número padrão substituída pela observação real. Core document_file_port 8/8 e document_simulation 20/20 experimentais; adapter_api 57/57 release; depth_cli 3/3; document_simulation_cli 4/4. Check, fmt --check, Clippy em ambos os modos, build experimental release e smoke real (inclusive inspect) aprovados. Audit: 75 dependências examinadas, 1695 advisories carregados, exit 0. Não é garantia de ausência de vulnerabilidades. CI cumulativa e inventário final de licenças permanecem pendentes.
