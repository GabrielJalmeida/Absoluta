# F4a — Registro consolidado de decisões S2

Data: 21/12/2026. Registro complementar aos ADRs 0001 e 0002; preserva as decisões de S1 e substitui propostas S2 incompatíveis. A aprovação da superfície pelo autor não congela todos os parâmetros técnicos do protótipo. Implementação local verificada: 454 testes debug/release offline; gate técnico F4a aprovado em 25/12/2026. Ver STATE.md e F4a_RF06.md.

## Superfície aprovada

| Tema | Decisão |
|---|---|
| Variáveis | `total = 10`; = cria ou atualiza, sem var/set. Tipagem estática forte, inferência local, tipo fixado. |
| Texto | Nome de superfície `text`, não string/str. Internamente Text. |
| Blocos | Indentação, dois-pontos, if/else if/else, sem chaves para blocos. |
| Chamadas | `show 10 + 10` e `show(10 + 10)` equivalentes; imprimir sem armazenar é válido. |
| Listas | Homogêneas; `numeros = [1, 2]`, `int numeros = []`, não `numeros: List<Int> = []`. |
| Percorrer/contar | `for item in numeros:`, `len(numeros)`; não length. |
| Interpolação | `show "Olá, {nome}!"`, sem f; manter + como alternativa. |
| Índice | `nomes[0]`, `nomes[1] = "Ana"`; zero-based, sem negativos. |
| Funções | Forma simples sem anotação e return explícito; forma avançada prefixo `int a` (não int: a), `-> int`, expressão final sem return. |
| Float | Usar `float`, não decimal para este recorte. Float é aproximação, não decimal exato. |
| Entrada | `ask nome`, `ask int idade = "Idade? "`; nova instrução reservada de binding, não input/read nem função de retorno. |
| Visibilidade futura | Funções internas ao módulo por padrão; pub explícito. Não implementada nem equivalente a capability. |
| Publicação | Manter GitHub privado até os gates planejados; não publicar alpha por antecipação. |

## Contratos técnicos implementados

- Layout: quatro espaços, indent/dedent, comentários/linhas vazias neutros, grupo/lista multilinha sem layout, tab estrutural inválido. Limites de descida.
- Escopo: local de bloco não vaza, atualizações de slots externos existentes permitidas, corpo de for verificado mesmo vazio, snapshot por valor. Sem shadowing implícito.
- Listas: tipadas e homogêneas de escalares, sem tuplas/dicionários/listas heterogêneas ou aninhadas. Índice Int, fora da faixa = ABS-RUN-004. Cópia por valor e quotas.
- Interpolação: somente identificadores escalares, campos resolvidos/checados estaticamente, {{/}} literais, sem reinterpretação de valores.
- Funções: todas as assinaturas inferidas são monomórficas; ambiguidade gera erro, sem adivinhar; forma avançada anotada escalar, não mistura formas; todas as rotas de função com resultado o produzem. Sem recursão/closures/captura de globais. Frames separados, max_call_depth 32, limite combinado de descida 136.
- Float: FiniteFloat/f64 finito; -0 normalizado; sem coerções com int; divisão zero e overflow diagnosticados; sem expoente na fonte.
- ask: prompt avaliado antes da leitura; Text default para binding novo, tipo escalar existente preservado. Mensagem Text opcional. Entrada host limitada, UTF-8 e controles selecionados checados, parsing estrito de escalares; Text preserva espaços. Falha encerra sem retry, sem rollback de saída. Sem prompt durante check. Nenhum privilégio adicional é concedido por ask.
- Contratos detalhados e limites provisórios: F4a_LISTAS.md, F4a_FUNCOES.md, F4a_FLOAT.md e F4a_ASK.md. Segurança adicional não implícita.

## Encerramento de F4a e pendências explícitas

- RF06 concluída tecnicamente: fonte única de assinatura e efeito direto de show/len; metadados de ask e teste de assinatura simulada sem parser específico.
- Gates F4a aprovados: 454 testes em debug/release offline, build release, fmt, check, Clippy. Commit/push ainda pendentes no momento da preparação deste documento.
- F4b: autorização e execução de efeitos; depois automação CSV com dados fictícios. Módulos, demais coleções, conversões, Decimal, segurança de terminal mais ampla, timeouts/cancelamento e tooling avançado são temas posteriores.
