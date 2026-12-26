# F4b.6b — Execução de read/save em memória

26/12/2026 — verificada em release offline Windows após correção. F4b.6a verificada no Windows: 630 ativos
release offline (448 Core unitários + 12 Core integração + 170
CLI), 1 symlink ignorado, zero falhas; Clippy e check JSON
manual aprovados. O trecho debug recebido confirma 460 Core;
fmt/check/build release finais não constam do trecho.

## Objetivo

Executar a sintaxe aprovada pelo autor no pipeline real do Core:

```absoluta
conteudo = read "entrada/arquivo.txt"
save conteudo to: "saida/arquivo.txt"
```

As chamadas regulares equivalentes continuam válidas. Esta etapa
não introduz nova gramática, dependência, flag ou acesso ao
filesystem real. O simulador é privado e compilado exclusivamente
com cfg(test). O CLI instalado continua negando read/save e as
flags de arquivo, inclusive no dry-run público.

## Modelo experimental

- O interpretador usa a mesma rotina interna de execução para os
  dois modos. O host autorizado recebe o simulador somente no
  entry point privado de teste; a API pública continua deny-all
  para arquivos e possui defesa no evaluator mesmo sem preflight.
- Uma única travessia de efeitos verifica cada chamada potencial
  a builtin, antes de reduzir os requisitos a um exemplar por
  efeito. Funções alcançáveis, ramos não selecionados e
  short-circuit são tratados conservadoramente. Funções não
  alcançáveis não contribuem. O JSON público continua informando
  alvos não resolvidos, sem caminhos nem payloads.
- Restrição conservadora inicial de proveniência: exclusivamente
  expressão literal Text no argumento de caminho. Qualquer
  caminho calculado, variável, parâmetro, concatenação,
  interpolação ou texto importado é negado antes de executar
  qualquer statement, mesmo se o valor poderia ser autorizado.
  O conteúdo a salvar pode vir de read, ask ou expressões.
  Não há análise geral de taint; ampliar caminhos é tarefa futura
  e exige decisão de contrato, proveniência e autorização testadas.
- FileScope verifica o alvo relativo, grant por operação e
  interseção com teto de policy; read não implica write e
  vice-versa. O simulador repete a verificação concreta no
  gateway, depois do preflight. Console permanece independente.
- Snapshot virtual completo de diretórios e arquivos, montado
  pelos testes Rust. Ausência no snapshot é falha conhecida
  neste modelo fechado. Não confundir com fixture não fornecida
  no futuro dry-run público (que deve reportar incomplete).
  Não existe lookup do SO. Comparação lexical case-sensitive,
  normalização de separadores, sem modelar links, aliases,
  mounts, corrida, reparse points ou identidade de disco.
- read conserva bytes UTF-8, CRLF e conteúdo literal; inválidos
  ou ausentes falham sem expor dados. save cria somente novo,
  rejeita diretório, pai ausente ou destino existente; nenhum
  mkdir/overwrite/delete. Falha posterior não desfaz efeitos
  simulados anteriores confirmados.
- ReadBudget compartilhado com o POC: 1 MiB/arquivo, 8 MiB
  cumulativos, 64 tentativas, incluindo probe de excesso. O
  máximo da leitura também respeita o orçamento restante de
  texto do evaluator. Escrita experimental: 1 MiB/payload,
  8 MiB cumulativos e 64 tentativas; payload admitido é cobrado
  antes de verificar conflitos de destino. Os testes podem
  diminuir esses tetos. Limites de passos, texto e saída
  continuam aplicáveis. Não são limites de RSS ou tempo do SO.
- FileJournal em memória: admitido antes de cada operação,
  conclusão Confirmed, Denied, FailedKnown ou Unknown em falha
  interna. Capacidade de 128 registros, sem caminho ou conteúdo.
  Sem persistência, durabilidade ou recuperação de efeitos
  reais; a tentativa é recusada antes de tocar o snapshot
  se o journal não puder admiti-la.
- Diagnóstico candidato ABS-RUN-008 (FileOperationFailed, exit
  3) para falhas conhecidas de arquivo. CapabilityDenied e
  RuntimeLimit preservados. Mensagens fixas, sem caminho,
  bytes, fixture ou erro arbitrário de host. Spans ainda podem
  referenciar a fonte do programa. Contrato de erros reais
  permanece sujeito à homologação E05.

## Gates desta entrega

20 novos testes unitários em file_sim: execução completa das
duas formas, dados externos como payload, autorização por
site/ramo/função, grants e teto, rejeição de caminhos dinâmicos
e inválidos, console independente, no-clobber e pai ausente,
UTF-8, arquivo vazio, quotas de leitura/escrita/evaluator,
journal e defesa da API normal. Total verificado em release offline: 650 ativos
(468 Core unitários + 12 Core integração + 170 CLI), 1 ignorado
no Windows, zero falhas, Clippy e build release aprovados.
Correção de campo visit_call no teste de Analysis incluída no
checkpoint seguinte. O trecho debug recebido confirma 480 Core.

```powershell
cargo fmt --all
cargo fmt --all -- --check
cargo check --workspace --locked --offline
cargo test -p absoluta-core file_sim --locked --offline
cargo test --workspace --locked --offline
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo test --workspace --release --locked --offline
cargo build --workspace --release --locked --offline
```

## Próximo gate

Após validar esta revisão, revisar recorte efetivo E05 com o
autor, adaptar simulação/dry-run com distinção entre fixture
ausente e arquivo inexistente, resolver journal/reconciliação
real e validar identidade/FS no Windows e Linux antes de integrar
qualquer adaptador real. Não liberar flags ainda. F4c/CSV só
após o gate e revisão comparativa de ferramentas de dados.

A sintaxe principal e a restrição de caminhos deste checkpoint
foram revistas na candidata [F4b6c_READ_BINDING.md](F4b6c_READ_BINDING.md).
