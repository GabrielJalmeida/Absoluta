# F4a — E03: números de ponto flutuante

> Registro histórico do subcheckpoint. Em 25/12/2026, RF06 e o gate técnico local F4a foram aprovados (454 testes debug/release offline); consultar [STATE.md](STATE.md) e [F4a_RF06.md](F4a_RF06.md) para o estado atualizado.

Data: 21/12/2026.

Estado: adoção do nome `float` aprovada pelo autor. A implementação foi preparada sobre o checkpoint de funções com 384 testes aprovados no Windows. Os 26 testes adicionais foram aprovados, totalizando 410 testes em debug. cargo fmt, cargo check e Clippy aprovados, instalação do binário release e execução de float.abs confirmadas. Testes integrais em release e fechamento de F4a continuam pendentes. A decisão de entrada foi tomada posteriormente em F4a_ASK.md.

## Superfície

```abs
altura = 1.75
float temperatura = 21.5
float medidas = [1.5, 2.0, 3.25]
float vazias = []
show altura
show 10.0 / 4.0

fn media(float a, float b) -> float:
    (a + b) / 2.0

resultado = media(1.5, 2.0)
show "Média: {resultado}"
```

O prefixo é contextual, como int, text e bool. Literal decimal: dígitos ASCII, ponto e pelo menos um dígito após o ponto. O sinal negativo continua sendo operador unário. Nesta entrega, não há expoente, separador de milhares ou vírgula decimal. O lexer preserva span; parser, lowering e resolver preservam os dígitos originais até o checker.

## Regras propostas para esta implementação

- Float é o quarto tipo escalar, representado internamente por f64 finito, encapsulado em FiniteFloat. A construção e operações não admitem NaN ou infinito. Os dois zeros são normalizados como 0.0.
- Inferência local fixa o tipo do slot. Int continua i64 checked. `10 / 4` produz 2; `10.0 / 4.0` produz 2.5. `1 + 2.0` e `float x = 1` são erros estáticos; não há coerções, promoções nem conversões explícitas implementadas neste recorte.
- Aritmética +, -, *, /, %, menos unário, comparações de ordem e igualdade entre Floats. Igualdade usa os valores binários representados, sem tolerância implícita. Resultado não finito: ABS-RUN-001; divisão e resto por zero: ABS-RUN-002. Literais fora de faixa finita: ABS-TYPE-001. Erros de execução continuam com exit 3; erros de análise com exit 2.
- f64 é binário e aproximado: 0.1 + 0.2 produz 0.30000000000000004. Subnormais finitos e arredondamento de magnitude muito pequena para zero são permitidos. Não há garantia de aritmética decimal exata, e a aproximação não substitui um futuro tipo decimal.
- Saída e interpolação usam representação decimal curta de ida e volta, preservando o marcador decimal: 2.0 aparece como 2.0, zero como 0.0. Mantêm os orçamentos existentes de saída, texto, passos e listas.
- List<Float> é homogênea, com cópia por valor, show, len, for, igualdade, atribuição de elemento e indexação existentes. Índices permanecem Int. Tipos distintos não são misturados em listas. Interpolação de um identificador Float é permitida; listas e expressões arbitrárias dentro das chaves continuam fora do escopo.
- Inferência de funções passa de sete a nove tipos internos (quatro escalares, quatro listas homogêneas e Unit). Operandos numéricos devem ter o mesmo tipo; a aritmética preserva o tipo. Assinaturas não são sobrecarregadas ou especializadas por chamada. `fn dobro(n): return n * 2.0` (em duas linhas) infere Float; `fn multiplicar(a, b): return a * b` exige contexto de uso ou assinatura. Sem escolher Int/Float arbitrariamente.
- Sem mudança de arquitetura, dependências externas, sistema de permissões, recursão ou módulos.

## Validação

Executar cargo fmt, check, test, clippy (com warnings tratados como erros), test/build em release e o exemplo examples/core/float.abs. O exemplo deve imprimir 1.75, 2, 2.5, 3.0, 4.0, 6.5, Média: 1.75, [1.5, 2.0, 3.25], 0.0 e 0.30000000000000004, cada valor em sua linha.

A aprovação do nome float não equivale a aprovação de todas as regras técnicas acima. Revisar eventuais ajustes com o autor. Decisões e evidências consolidadas em F4a_DECISOES.md, STATE e plano mestre. A instrução ask foi aprovada, implementada e validada no recorte posterior documentado em F4a_ASK.md; total mais recente: 444 testes debug.
