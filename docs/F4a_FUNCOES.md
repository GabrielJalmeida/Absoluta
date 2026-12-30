# F4a — Funções próprias: superfície, semântica e execução

**Adendo F6d.1a.2 (30/12/2026):** autor aprovou `list int numeros = []` e `list int` nas assinaturas; ver [anotações explícitas](backend/F6D_1_EXPLICIT_LISTS.md). Preservar o recorte F4a e anotações antigas; a ampliação depende do gate técnico posterior. O texto abaixo documenta o checkpoint histórico.

> Registro histórico do subcheckpoint. Em 25/12/2026, RF06 e o gate técnico local F4a foram aprovados (454 testes debug/release offline); consultar [STATE.md](STATE.md) e [F4a_RF06.md](F4a_RF06.md) para o estado atualizado.

Data: 21/12/2026. Estado: frontend, resolver, checker e execução de funções validados no Windows com 384 testes aprovados, cargo check e Clippy; executável instalado e functions.abs executado. A extensão Float e ask foram validadas posteriormente, totalizando 444 testes debug (ver os documentos respectivos). F4a não encerrada.

## Decisões do autor

Forma principal, sem anotações obrigatórias e com retorno explícito:

```abs
fn multiplicar(a, b):
    return a * b
```

Forma avançada, com assinatura tipada e retorno implícito:

```abs
fn multiplicar_tipado(int a, int b) -> int:
    a * b
```

O autor escolheu prefixo de tipo com espaço, `int a`, rejeitando `int: a`. Mantém a nomenclatura int, text e bool já utilizada nas variáveis; float passa a integrar o conjunto conforme F4a_FLOAT.md. `-> int` declara o tipo do resultado; a expressão final produz seu valor. `return` pertence à forma simples. A visibilidade não depende da forma da assinatura; `pub` fica para a fase de módulos.

## Recorte técnico desta entrega

- `fn` e `return` são palavras reservadas; `->` é um token. Tipos escalares continuam contextuais.
- Declarações nomeadas somente no topo do arquivo. Parâmetros posicionais, sem valores padrão, sem vírgula final; teto provisório de 32 parâmetros. Parênteses aceitam múltiplas linhas.
- Forma simples: nenhum parâmetro anotado, nenhuma seta; aceita `return expr`, `return` sem valor e corpos de ações sem return. O checker valida a consistência de tipos e caminhos de retorno.
- Forma avançada: todos os parâmetros anotados e retorno escalar anotado. Zero parâmetros é permitido. Assinaturas mistas e sintaxe de tipo anterior (nome: tipo) não são aceitas neste recorte. Anotações de listas e Unit ainda não definidas.
- A última instrução diretamente no corpo avançado deve ser expressão ou chamada. Outras instruções podem antecedê-la. Expressão isolada antes da última, `return` explícito e expressão isolada em subbloco avançado são rejeitados. Condicional como expressão de resultado é uma possibilidade futura; para casos complexos, usar a forma simples ou calcular uma variável e colocá-la na expressão final.
- Dentro do corpo direto avançado, `a - b` é subtração; chamadas com argumento negativo precisam de parênteses (ex. `f(-b)`). A sintaxe de comandos existente permanece nos outros contextos.
- AST distingue Return/ImplicitReturn; lowering transforma ambas em LoweredStmtKind::Return, preservando spans e assinatura.
- A tabela global de nomes de funções é coletada antes da resolução dos corpos; permite chamadas futuras. FunctionId é estável na ordem de declaração. As declarações saem da sequência de statements executáveis do programa e ficam em uma tabela separada. Parâmetros e locais usam slots por função, começando do zero, independentes dos globais. Não há captura implícita de variáveis globais nem closures; comunicar valores por parâmetros e retorno.
- Nomes de builtins/funções são protegidos em todos os escopos, inclusive parâmetros, bindings e iteração. Funções não são valores nesta fatia. Variáveis de mesmo nome em funções diferentes ou no topo são independentes. Parâmetros duplicados são erros; reatribuição local usa o slot existente. Os blocos continuam tendo escopo léxico. Todos os corpos são resolvidos mesmo quando não chamados.
- Chamadas próprias são normalizadas para FunctionCall(FunctionId, args), separadas das chamadas nativas; Return normalizado é propagado. Aridade e tipos ficam no checker, não no resolver.
- Grafo de dependências calculado estaticamente; inclui chamadas em ramos não executados. Ordenação topológica iterativa, callee antes do caller; rejeita recursão direta/indireta com ABS-SEM-001 e span da chamada no ciclo. Chamadas repetidas contam corretamente; sem recursão nativa no algoritmo.
- O checker determina as assinaturas antes de materializar a representação CheckedProgram. A inferência trabalha com os sete tipos da versão validada (Int, Text, Bool, Unit e três tipos de listas homogêneas); com Float, a extensão passa a nove tipos, domínios finitos, igualdades e relações lista/elemento. Restrições são propagadas por fila de trabalho; cada variável perde possibilidades, nunca ganha. Sem busca combinatória, sem especialização por chamada, sem coerção implícita. A assinatura é única e monomórfica para cada função, inclusive chamadas em ramos não executados e chamadas de funções não utilizadas.
- O tipo de parâmetros sem anotação emerge do corpo, argumentos, usos dos resultados e dependências entre funções. Se continuar ambíguo, ABS-TYPE-001 com span e sugestão de informar assinatura ou chamada compatível. Exemplo: `fn dobro(n): return n * 2` (em duas linhas) determina Int mesmo sem chamadas; `fn identidade(x): return x` precisa de contexto ou assinatura. `+` pode ser Int, Float ou Text na extensão Float; operações numéricas sem contexto também podem ficar ambíguas. Não escolher um tipo padrão quando há ambiguidade.
- Funções simples podem inferir parâmetros e retornos de listas homogêneas. A forma avançada permanece escalar neste recorte. Contexto conhecido de parâmetro/retorno pode determinar uma lista vazia; regras anteriores de declaração de listas vazias permanecem no checker concreto (não passa a ser permitido declarar `x = []` e só fixar o tipo numa atribuição posterior).
- Aridade inválida: ABS-TYPE-004; incompatibilidade ou ambiguidade de tipo: ABS-TYPE-001. Todos os corpos são verificados, inclusive os que nunca serão chamados. Cada parâmetro inicia com tipo fixado em seu slot. A assinatura explicita Unit quando não há retorno de valor. `return` sem valor e fim do corpo são permitidos em função de ação; Unit não pode ser atribuído, exibido ou retornado como expressão de valor.
- Análise conservadora de retorno: uma função com retorno de valor deve retornar em todos os caminhos. If exige retorno em todos os ramos, incluindo else, ou retorno posterior; for não garante retorno porque pode ter zero iterações. Retornos incompatíveis são rejeitados mesmo se um ramo nunca executar. Sem avaliação de condições em tempo de checagem para provar alcançabilidade.
- `check` aceita funções próprias válidas e detecta erros semânticos nelas, sem executar. `ast`/`lowered` continuam disponíveis. Todos os erros de resolução e checagem ocorrem antes de qualquer efeito no host.
- Execução: CheckedProgram guarda funções verificadas separadas do código de topo; declarações não executam seus corpos. Cada chamada avalia argumentos exatamente uma vez da esquerda para a direita no frame do chamador. O novo frame tem parâmetros nos slots iniciais e demais slots inicialmente vazios; restauração do chamador em sucesso ou erro. Argumentos e retornos são valores possuídos, sem compartilhamento mutável de listas. A leitura de valores existentes usa as regras anteriores de cópia e cobrança de orçamento. Não captura locais do chamador nem variáveis globais.
- Return explícito e implícito propagam um fluxo interno distinto de continuar a execução. Retorno dentro de if/else e for encerra a função inteira; blocos de iteração não vazam locais e limpeza percorre apenas instruções executadas. A ausência de return em uma função de ação produz Unit. Funções não chamadas não causam efeitos.
- Limites: profundidade de 32 corpos de funções simultâneos (RuntimeLimits.max_call_depth pode reduzir, não elevar o teto); limite interno de 136 unidades de descida combinada de instruções, expressões e frames, com cobrança adicional de duas unidades ao entrar em um corpo de função. Os argumentos ainda são avaliados no contexto do chamador, portanto f(f(1)) não exige dois frames de corpo simultâneos. O limite combinado protege contra multiplicação de profundidade de expressões em cadeias acíclicas; não constitui garantia formal de uso de stack em todos os ambientes.
- Orçamentos de execução, saída, texto e listas são únicos por programa; chamadas não renovam quotas. Cada slot do frame é cobrado como um passo adicional antes de reservar memória; argumentos e corpo continuam cobrados normalmente. Alocação falível de slots, erros checked de aritmética/índice, diagnósticos com spans do corpo e interrupção em erro, sem rollback de saídas anteriores. Limites excedidos: ABS-RUN-003, exit 3. Recursão ainda rejeitada no resolver, mesmo se o host ampliar max_call_depth.
- Exemplo para validação manual: `absoluta examples/core/functions.abs` (reinstalar binário após passar os gates). Testes novos incluem argumentos, frames, retorno antecipado, limites de chamadas e descida, diagnósticos humanos/JSON e compatibilidade com execução direta. O gate de execução geral de funções foi removido e a funcionalidade foi comprovada nos testes debug e na execução do exemplo.
- Próximo subgate atual: concluir o catálogo de intents RF06 com assinaturas e metadados de efeitos, incluindo a leitura de console de ask como primitiva. Depois validar a suíte atual integral em release/offline e fechar F4a. Sem recursão, closures e módulos neste recorte.

A decisão de superfície atualiza as propostas antigas da EBNF/funções anotadas do plano mestre; consolidada em F4a_DECISOES.md e no documento mestre neste checkpoint. Não confundir total de testes escritos com testes executados.
