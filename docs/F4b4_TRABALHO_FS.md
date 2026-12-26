# F4b.4d — Limites de trabalho do filesystem (verificada em release Windows)

**Atualização 26/12/2026:** Gabriel confirmou expressamente a
aprovação no Windows de toda a F4b.4, inclusive revisões cujos logs
detalhados não conseguiu compartilhar. As descrições de pendências
de validação Windows abaixo são históricas. Linux e homologação E05
continuam pendentes.

26/12/2026. O autor informou que tudo estava OK até o checkpoint
anterior; não foram compartilhados os logs detalhados da F4b.4c,
portanto 584 ativos continuam como previsão, não contagem verificada.
F4b.4d: 590 ativos em release offline, zero falhas, 1 symlink ignorado;
Core 440/440 no trecho debug, alvo 29 ativos em debug, Clippy e build
release offline aprovados. Não houve log de symlink separado desta revisão.
Linux pendente. Último commit/push comprovado: 6cdf580.

## Por que esta fatia

Limitar apenas o payload, bytes observados e tentativas não controla
o volume de varreduras e revalidações de nomes e identidades.
Além disso, o modelo lexical permite várias raízes aninhadas; cada
cadeia do POC mantém sua própria cópia dos handles dos ancestrais.

O objetivo é limitar o trabalho explícito da sessão antes de criar um
adapter real. Somente tests/support/file_read_identity.rs muda no
código; não se adiciona autorização, API de arquivo, dependência ou
sintaxe à linguagem. O POC F4b.4a original continua como referência
experimental, e não utiliza este novo orçamento.

## Contrato experimental

- Teto cumulativo: 2.000.000 unidades de trabalho de metadata por sessão,
  inclusive a fixação inicial das raízes e todas as tentativas futuras.
  O valor é candidato, não limite de produção nem resultado de benchmark.
- Conta uma unidade antes de cada operação explícita do adapter:
  clone de handle, consulta de fatos de objeto aberto (um grupo de
  chamadas internas), metadata do nome, abertura relativa de
  diretório/arquivo, criação de iterador e avanço de iterador (inclusive
  erros e EOF). O limite existente de 4.096 avanços por busca permanece.
- Falhou a operação: não devolver unidades. Falta de orçamento impede
  nova consulta e resulta em Limit; não há fallback para resolução por
  caminho nem retorno de payload que não foi inteiramente validado.
- Requisição inválida/negada lexicalmente não faz lookup, mas consome
  tentativa do orçamento de leitura F4b.4c. A contabilidade de bytes
  e tentativas permanece independente. Bytes lidos antes de uma falha
  de revalidação não são reembolsados.
- Teto de 256 componentes de raízes fixadas por sessão; somam-se todos
  os níveis das cadeias, inclusive duplicatas de ancestrais, antes de
  iniciar o pin. A raiz confiável já recebida é considerada separadamente.
  As cadeias de descendentes transitórias continuam limitadas por
  MAX_PATH_COMPONENTS; verificações mantêm handles temporários.
  Não se afirma um teto de descritores do processo inteiro ou das
  bibliotecas, apenas das cadeias persistentes deste POC.
- Configurações menores só restringem os tetos; orçamento local não
  renovável, sem reset por leitura. Ao falhar a criação da sessão,
  handles já adquiridos são liberados pelo RAII normal de Rust.

Não se mede a quantidade real de syscalls, tempo, uso de CPU, memória
interna de bibliotecas, tráfego de disco ou bloqueio de um driver.
Uma chamada pode demorar arbitrariamente; metering não é timeout.
Também não se garante atomicidade nem isolamento de escritor hostil.
Os números precisam de medição e revisão antes de virar política.

## Testes novos (6, todos no alvo CLI file_read_poc)

1. Teto absoluto e exaustão sem renovação.
2. Plano de retenção conta ancestrais repetidos, limites zero/baixo/alto.
3. Criação da sessão rejeitada por limite de componentes ou metadata.
4. Busca real em fixture consome unidades mesmo sem achar o nome.
5. Orçamento compartilhado em múltiplas operações; negação lexical
   não consulta FS e busca malsucedida não restitui unidades.
6. Exaustão simulada na fronteira posterior à leitura impede retorno
   do payload, mantém a cobrança e bloqueia nova consulta.

Resultado cumulativo release Windows: 590 ativos (440 Core + 150 CLI), 1 ignorado
no padrão Windows; alvo file_read_poc com 29 ativos e 1 ignorado
no Windows. No Linux o symlink é ativo e o teste de junction é
exclusivo do Windows: previsão também 590 ativos sem esse ignorado.
Linux ainda não comprovado.

## Gates

    cargo fmt --all
    cargo fmt --all -- --check
    cargo check --workspace --locked
    cargo test --workspace --locked
    cargo clippy --workspace --all-targets --locked -- -D warnings
    cargo test -p absoluta-cli --test file_read_poc --locked -- --nocapture
    cargo test -p absoluta-cli --test file_read_poc --locked -- --ignored --nocapture
    cargo test --workspace --release --locked --offline
    cargo build --workspace --release --locked --offline

--ignored é a execução separada Windows quando permissão de criar
symlink está disponível; não elevar privilégios automaticamente.

## Próximo passo e condição de produção

Após validar esta fatia, encerrar os experimentos específicos de leitura
com uma decisão de autoridade/FS (E05), incluindo a matriz Windows/Linux
e os riscos de identidade e mutação descritos em F4b4_IDENTIDADE.md.
Não transformar mais limites experimentais em requisitos sem evidência
de necessidade. Próxima fatia funcional planejada: POC isolado de escrita
de arquivo novo sem sobrescrever, em diretórios temporários fictícios;
testes de falha e limpeza, concorrência no destino, grants de escrita
independentes e estado incerto após o commit. Não publicar escrita antes
de resolver o recorte/contrato de segurança.

Proposta a homologar com Gabriel antes de habilitar read/save: iniciar
em workspace local de operador confiável, com raízes explícitas e dados
sintéticos, fora de compartilhamentos remotos e ambientes com escritores
hostis, e recusar classes de FS não verificadas por critérios técnicos.
Não tratar confiança no operador como autorização universal ou sandbox.
Se a contenção desejada exigir garantias que o adapter não consegue
demonstrar, restringir o recorte ou alterar o mecanismo, não divulgar
uma garantia inexistente. Conferir quotas, provenance, identidade,
dry-run honesto sem fallback e sintaxe com o autor antes da integração.
A trilha F4c–F8 e ROADMAP_BACKEND.md permanecem como aprovados.
