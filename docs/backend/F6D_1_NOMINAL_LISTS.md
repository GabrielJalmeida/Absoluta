# F6d.1g — Listas nominais locais

31/12/2026. Base PR #58, main `5ae370b`, CI 15/15, E3 2/2 e distribuição
3/3. Sintaxe previamente homologada pelo autor.

```abs
model Produto:
    int id
    text nome

fn ler(Produto produto) -> text:
    produto.nome

Produto p1:
    id: 1
    nome: "Notebook"
Produto p2:
    id: 2
    nome: "Monitor"

list Produto vazio = []
list Produto produtos = [p1, p2]
show ler(produtos[0])
for produto in produtos:
    show produto.nome
```

## Engenharia

- Declaração explícita por literal; modelo resolvido no módulo correto.
  A representação interna `Type::ModelList(ModelId)` e um valor boxed
  preservam uma identidade nominal exata inclusive nas listas vazias.
  Modelos de formato idêntico não são intercambiáveis.
- Inicialização em ordem escrita, uma única avaliação por item, publicação
  do slot somente após sucesso. Limites de tamanho, itens cumulativos,
  texto, passos e campos são compartilhados com o avaliador existente.
- Indexação zero-based com erro controlado para índices inválidos.
  Copia somente o elemento selecionado, não o vetor inteiro.
- Iteração sobre binding imutável; não exige snapshot ou duplicação
  da lista. Copia o modelo visitado individualmente e libera o slot de
  iteração com checkpoints por campo; retorno antecipado não copia
  elementos não visitados. O bloco tem escopo lexical, sem shadowing.
- Corrige regressão de F6d.1f no resolver: a leitura de um nome nominal
  não pode descartar operadores pendentes, mesmo se a operação não for
  válida. O checker deve rejeitar operadores sobre modelo inteiro.
- O domínio do solver usa um bit de lista nominal local; Type::ALL
  permanece inalterado. As fronteiras escalar/lista do host continuam
  rejeitando valores nominais, e a análise de efeitos visita os
  inicializadores e o corpo de iteração.

## Evidência pretendida

Nove testes de integração e casos negativos de operadores: formas
homologadas, identidade, índices e bounds, escopo, retorno antecipado,
limites agregados, ausência de cópia da lista inteira, efeitos e
operações não autorizadas. CI Windows/Linux 52948187387 15/15, E3 52948187404 2/2 e distribuição 52948187317 3/3 verdes. PR #59 integrado em `b45719b`; pós-merge CI e distribuição 52949900580 e 52949900558 verdes.

## Fora do escopo

Sem atribuição de lista inteira, mutação por índice, listas de models
como parâmetros/retornos, modelos aninhados, wrappers nominais, len de
lista nominal ou novos formatos HTTP. Não altera a superfície anterior
de listas escalares, autoridade do host, dependências ou releases.
F6d.1, G1/G2 composto, G5a e CRUD ainda abertos.
