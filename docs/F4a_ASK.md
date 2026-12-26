# F4a — Entrada interativa: ask

> Registro histórico do subcheckpoint. Em 25/12/2026, RF06 e o gate técnico local F4a foram aprovados (454 testes debug/release offline); consultar [STATE.md](STATE.md) e [F4a_RF06.md](F4a_RF06.md) para o estado atualizado.

Data: 21/12/2026.

Estado: o autor aprovou a superfície da instrução e o tratamento explícito de entradas tipadas. A implementação foi preparada sobre o checkpoint Float com 410 testes aprovados no Windows, Clippy aprovado, binário instalado e exemplo float.abs executado. Os 34 testes adicionais foram aprovados: 444 testes debug (364 Core + 80 CLI), zero falhas. cargo fmt, check, Clippy, instalação release e execução interativa de ask.abs confirmados. A validação completa de release e o fechamento formal de F4a permanecem pendentes.

## Decisão de superfície

```abs
ask nome
ask nome = "Qual seu nome? "
ask int idade
ask int idade = "Qual sua idade? "
ask float altura = "Qual sua altura? "
ask bool ativo = "Ativo? (true/false) "

show "Olá, {nome}!"
```

- ask passa a ser palavra reservada e instrução própria, não uma função nativa ou expressão. Não pode ser usado como nome, chamado com parênteses, nem usado dentro de expressões. Identificadores como asking permanecem válidos. show continua nativa.
- Gramática: ASK [SCALAR_TYPE] IDENTIFIER [ASSIGN expression]. O prefixo de tipo é contextual: dois Identifier após ask significam tipo e nome; um único Identifier é nome (inclusive int, float, text ou bool). A expressão à direita de '=' é a mensagem, não o valor que será armazenado. Sem mensagem não há saída automática.
- A mensagem é expressão de tipo Text, inclusive interpolação, concatenação e chamadas com retorno Text, avaliada uma única vez antes da leitura. Quando fornecida é emitida literalmente em stdout sem LF adicional, com flush pelo host CLI. Mensagem ausente não chama emit_output. Se o prompt chama uma função, suas dependências e efeitos seguem as regras normais; a análise impede ciclos.
- A nova variável é criada no escopo corrente; sem anotação recebe Text. A atualização preserva o tipo escalar e o slot existentes; anotação incompatível é erro estático. O prompt só enxerga nomes previamente definidos, inclusive a variável-alvo se já existia. Nomes de funções e builtins protegidos, escopos de funções/condições/laços preservados. Listas e destinos indexados estão fora do escopo. Em função avançada ask não é expressão de retorno.
- Lexer, AST, lowering, resolver, inferência e checker distinguem a instrução. A execução só alcança I/O depois de todo o programa ser resolvido e verificado; check não lê nem exibe prompts. Ramos não executados e funções não invocadas não leem.
- A entrada é uma linha de texto externo validada como dado, jamais interpretada como programa. Entrada tipada não introduz coerção de variáveis ou conversão automática entre Int e Float.

## Contrato de leitura e validação

- RuntimeHost.read_input(max_bytes) retorna Ok(Some(bytes)) para uma linha sem LF/CRLF, Ok(None) em EOF sem resposta, ou InputError::Unavailable/Io/TooLarge. Implementação padrão falha fechada, preservando compatibilidade de hosts que só fornecem saída. O método deve cumprir o limite antes de materializar a linha; Core verifica o limite novamente, pois hosts personalizados são responsáveis pelo seu próprio consumo de recursos.
- CLI usa BufRead::fill_buf e consume, com reserva falível e sem read_line ilimitado. No máximo o orçamento da linha mais um CR pendente; encerra no excesso, sem drenar resposta arbitrariamente longa. Aceita LF, CRLF e última linha sem terminador; uma linha vazia não é EOF. Limites contam bytes do conteúdo sem terminador. Um CR sem LF não é removido.
- Limites padrão/provisórios: 64 KiB por resposta e 1 MiB cumulativo por execução, compartilhado por funções e laços. RuntimeLimits permite reduzir, mas não elevar esses tetos. Cada leitura ocorre dentro dos passos existentes. Text também respeita orçamento individual e cumulativo de texto antes da alocação e durante a materialização; prompts usam os orçamentos de texto e saída.
- Validação UTF-8 para todos os tipos. Text mantém espaços e tabulação originais e aceita resposta vazia. Rejeita controles C0/C1/DEL (exceto TAB) e controles direcionais selecionados para evitar reemissão de sequências de terminal recebidas, sem prometer sanitização total de toda saída ou do próprio eco do terminal. O programa ainda pode produzir seu próprio texto de saída.
- Int: decimal ASCII, sinal '+' ou '-' opcional, faixa i64. Float: decimal ASCII finito, sinal opcional, parte fracionária com dígitos de ambos os lados do ponto quando ele estiver presente; entrada "10" produz Float 10.0. Isso não altera a gramática de literais no código nem permite mistura de tipos em expressões. Sem expoente, vírgula decimal, NaN ou infinito. Bool: exatamente true ou false em minúsculas. Int, Float e Bool ignoram espaços ASCII e TAB nas bordas, rejeitam entrada vazia e não aceitam conversão implícita por verdade/falsidade.
- Erro de entrada aborta a execução, sem repetição automática, valor padrão ou atualização parcial. O conteúdo inválido não é incluído em diagnósticos. Saída já emitida (inclusive prompt) não sofre rollback. O host pode bloquear aguardando resposta; limites de bytes e passos não constituem timeout ou cancelamento. Não há entrada secreta, assíncrona, leitura de arquivos, ou autorização de capacidades adicional nesta entrega.

## Diagnósticos

| Código | Condição | Exit CLI |
|---|---|---:|
| ABS-PAR-001 | Sintaxe de ask inválida | 2 |
| ABS-NAME-001/002 | Nomes não definidos/conflitantes | 2 |
| ABS-TYPE-001 | Prompt não Text ou tipo de destino incompatível | 2 |
| ABS-RUN-003 | Limite de entrada/texto/saída/passos | 3 |
| ABS-RUN-005 | UTF-8, controles ou valor digitado inválidos | 3 |
| ABS-RUN-006 | Fim de entrada antes de resposta | 3 |
| ABS-RUN-007 | Host de entrada indisponível ou falha de leitura | 3 |

Os diagnósticos seguem os formatos humano e JSON existentes. Mensagem de prompt é parte da saída do programa; diagnósticos de run ficam em stderr.

## Validação

Comandos de qualidade: cargo fmt --all, cargo check --workspace --locked, cargo test --workspace --locked, cargo clippy --workspace --all-targets --locked -- -D warnings. Depois, testar/build em release e reinstalar pela CLI. Exemplo interativo: absoluta examples/core/ask.abs. Respostas Gabriel, 25, 1.75 e true devem resultar em saudação, idade, altura e booleano correspondentes. Testes adicionais abrangem parser, spans, resolução, inferência, escopos de iteração, funções, erro de host, EOF, Unicode, limites de leitura e stdin da CLI.

As regras de formatos de entrada, limites e falha sem repetição constituem decisões técnicas provisórias do recorte implementado, sujeitas a revisão do autor. STATE, plano mestre e F4a_DECISOES.md reconciliados neste checkpoint. A extensão do editor ainda requer sincronização com a sintaxe S2 no checkpoint de ferramentas; publicação pública não autorizada.
