# F5.2 — Engine de classificação offline e limites

28/12/2026 — candidato para validação Windows e CI.
Entrada: F4d e3a6021 publicado, F5.1 aprovada nos testes direcionados
(11/11 em padrão e experimental, depth_cli 3/3, Clippy ambos).
Não pressupor CI de e3a6021 verde.

## Entrega

A API Rust ai::runtime executa classify@1 sobre Table, usando as mesmas
opções e o mesmo esquema do checker. Session recebe autorização explícita
do host (Denied ou FixtureOnly), Limits que só podem estreitar ceilings e
um AiProvider selado. O único provider instalado neste recorte é
FixtureProvider, uma fila em memória para testes, não um modelo real:
até 128 passos e 256 KiB de respostas fornecidas pelo host. O spy interno
verifica as informações visíveis na fronteira.

A linguagem não expõe JSON, credenciais, provider ou opção para alterar
grants. O provider recebe apenas o texto da coluna selecionada,
categorias declaradas, versão do intent e limite de resposta. Não recebe
ID, outras colunas, caminho, fallback ou origem. O engine não faz I/O.
Nenhuma nova dependência: serde e serde_json já estão no Core.

Decoder só admite um objeto JSON de exatamente um campo:

    {"category":"Suporte"}
    {"abstain":true}

Rejeita segundo campo, inclusive duplicado; chaves desconhecidas, tipos
incorretos, UTF-8 inválido, valor extra após o JSON e categoria fora do
domínio (comparação exata, sem coerção). Retorna um índice de categoria
declarada, não copia texto arbitrário gerado pelo provider ao resultado.

O resultado preserva linhas, tipos, ordem e RowOrigin; schema acrescenta
três colunas Text. Status e razões são dados fixos da linguagem:

| Situação | status | reason |
| --- | --- | --- |
| Categoria declarada | valid | none |
| Abstenção com fallback | fallback | abstained |
| Texto vazio ou somente whitespace com fallback | fallback | empty_input |
| Estrutura inválida com fallback | fallback | invalid_response |
| Categoria fora do domínio com fallback | fallback | out_of_domain |

Sem fallback, essas quatro situações resultam em erro. Categoria
Outros escolhida validamente pelo modelo é distinta de fallback para
Outros. Erros de transporte, cancelamento, autorização, limites, cota
ou fixture esgotada abortam mesmo com fallback declarado. Sem retries.
O CSV continua sujeito à validação de risco de fórmulas e seus limites
originais. Nenhuma tabela parcialmente classificada é retornada.
Isso não desfaz invocações já cobradas.

## Orçamentos provisórios do recorte

| Limite | Ceiling por sessão |
| --- | ---: |
| Invocações não vazias | 128 |
| Bytes lógicos de entrada acumulados | 512 KiB |
| Bytes observados de resposta acumulados | 128 KiB |
| Bytes UTF-8 de texto por linha | 8 KiB |
| Bytes por resposta | 1 KiB |
| Reserva lógica de materialização acumulada | 8 MiB |

Cada invocação custa bytes do texto + soma dos bytes das categorias +
bytes do identificador classify@1; não equivale a bytes HTTP, tokens,
dinheiro ou consumo de RAM. A reserva lógica inclui schema (64 + bytes
do nome por coluna); para cada linha, 64 + 32 por célula resultante +
96 + comprimento da maior categoria + 32 para staging e valores
derivados, além dos bytes de textos originais. Não é medição de heap.
O teto de linhas/células da tabela continua independente da reserva.

Preflight da tabela completa verifica autorização, opções, schema,
linhas/células, tamanho do texto, campos vazios sem fallback, cota de
chamadas/entrada e reserva de materialização antes de contatar o
provider. O limite de resposta é reduzido ao saldo disponível a cada
chamada; excesso detectado após receber os bytes aborta, registrando
os bytes observados, mesmo quando excedem a cota. Em adapter real,
aplicar limite durante leitura do stream, não só depois de alocar.
Reserva de materialização é cobrada antes de começar e não reembolsada;
chamadas e bytes lógicos de entrada são cobrados antes da invocação.
Resposta retornada é cobrada antes de interpretar. Nada zera a sessão
automaticamente entre operações, inclusive nas falhas.

A fixture é criada com bytes já existentes no host; seus limites
controlam o que a sessão aceita, não a alocação anterior pelo chamador.
Timeout e cancelamento são estados simulados, não há relógio,
cancelamento real, custo financeiro ou tokens nesta entrega.

## Gate

17 testes de integração ai_classify_engine e 1 spy unitário, incluindo
plano estático -> engine -> CSV, igualdade de schema, proveniência,
Unicode, rejeição estrita (inclusive duplicatas), fallback, erros
redigidos, denial, preflight, limites cumulativos, sem retry, limites de
tabela e proteção original do encoder CSV. Testar também F5.1 e
depth_cli, com Clippy nos dois modos. Não foi possível compilar aqui
por ausência de Rust no ambiente de preparação. Não alegar aceite
antes dos resultados locais.

Ainda não há conexão entre Session e a execução de CheckedProgram.
Todos os construtores de programa executável continuam rejeitando
ai.classify. O próximo gate liga o intent a simulação/replay sintético
e autorização explícita sem rede, com consumo por execução, associação
à requisição e diagnóstico seguro. Só então avaliar PoC de modelo local
e um adapter real. Não há provider remoto, SDK, custo ou salto de
autoridade neste pacote. Não alterar a sintaxe aprovada.


## Evidência posterior — 28/12/2026

Logs Windows do autor: fmt/check aprovados, ai_classify_engine 17/17 com e sem experimental-files, spy 1/1, ai_classify_types 11/11, depth_cli 3/3, Clippy em ambas as configurações sem warnings. F5.2 aprovada no recorte direcionado. Matriz cumulativa e CI ainda não comprovadas neste checkpoint. [F5.3](F5_3_REPLAY_E07.md) integra somente o replay sintético ao simulate.
