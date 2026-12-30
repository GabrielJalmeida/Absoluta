# F6d.1 — Decisões de superfície do autor (30/12/2026)

## Decisões confirmadas em conversa

| Tema | Decisão |
|---|---|
| Tipo de domínio | `model Produto:`, em vez de record; campos com tipo prefixado, como `int id` e `text nome`. |
| Import | `use estoque`. Visibilidade interna por padrão e pub explícito já foram planejados no F4a; resolução de projetos ainda requer gate. |
| Lista | `list int numeros = [10, 20, 30]`, `list text nomes = ["Ana", "Pedro"]`, futuramente `list Produto produtos = []`. |
| Compatibilidade | Preservar `int numeros = []` e lista inferida `numeros = [1, 2]`. Novo prefixo `list int` também nas assinaturas. |
| Ausência | Palavra-chave `optional`, não option. Representa valor que pode estar ausente, não operação de busca. |
| Sucesso/falha | Palavra-chave `result`, não outcome, output ou reslt (grafia confirmada pelo autor). |
| Construção de model | Campos nomeados, sem parênteses. Acesso por ponto e campos inicialmente imutáveis constituíram a proposta da pergunta aceita com essa alteração. Forma exata da construção requer especificação/testes próprios. |

Os conceitos discutidos são distintos: um model define o formato de um
valor; uma fn executa comportamento; optional descreve ausência
esperada; result descreve desfecho de operação com sucesso ou erro
esperado de domínio. Não equivale a return nem a exceção do runtime.

O autor preferiu nomes intuitivos mesmo ligeiramente mais longos.
Preservar prefixo de tipo, indentação e compatibilidade. Comparar a
ergonomia posteriormente com tarefas reais (tempo de compreensão,
erros, correção, escrita), sem assumir superioridade ou desprezar
custos de complexidade.

## Entrega incremental

Primeira aplicação: anotação contextual escalar de lista. As formas
`list int`, `list float`, `list text`, `list bool` são para os quatro
tipos que o checkout já suporta; a anotação exige lista do elemento
exato, sem coerção, e permite vazio tipado. O prefixo nas assinaturas
expande somente a anotação, não o universo finito do solver.

```abs
list int quantidades = [10, 20, 30]
list text nomes = []

fn total(list int valores) -> int:
    soma = 0
    for valor in valores:
        soma = soma + valor
    soma

fn vazia() -> list int:
    []
```

`list Produto` depende da implementação de models e de coleções de
model; esta aprovação de sintaxe não significa que esteja implementada.
A fronteira HTTP permanece escalar e não recebe nova autoridade.

## Decisões pendentes

- Gramática completa de construção e acesso de model, identidade nominal,
  resolução de campos, rejeição de duplicados/ausentes/extras, tipos de
  campos e layout/cópia de valores.
- Forma de construção e inspeção de optional/result (valor ausente,
  sucesso, erro, análise exaustiva), sua composição com listas/models,
  anotações de result com dois tipos, sem tratamento implícito de falhas.
- Regras precisas de módulo/import (manifesto, visibilidade e resolução
  no projeto, ciclos, nomes e imports sem efeitos implícitos).
- Contratos e JSON compostos públicos, política de estado em memória,
  bindings HTTP e gate de segurança.

A aprovação das palavras-chave não homologa automaticamente operadores,
novos efeitos, mutabilidade, acesso externo, sintaxes de construção
ainda não decididas ou política pública. G1/G2 compostos e G5a continuam
abertos até as entregas e gates correspondentes.
