# F6d.1b.2 — Instâncias locais de model por indentação

Checkpoint de 30/12/2026. PR #53 integrado à main `47e0903` após preflight
52867056249, CI 52867586209 (15/15), E3 52867586171 (2/2), distribuição
52867586185 (3/3); validação pós-merge anterior verde.

## Sintaxe homologada pelo autor

A opção C foi escolhida para manter a identidade visual da linguagem:
cabeçalho com dois nomes e dois-pontos, campos nomeados em bloco indentado,
sem igual, parênteses, chaves ou vírgulas delimitadoras da construção.

```abs
model Produto:
    int id
    text nome
    int quantidade

Produto produto:
    id: 1
    nome: "Notebook"
    quantidade: 10

show produto.nome
show produto.quantidade
```

O tipo é explícito. O bloco instancia uma entidade local, não declara
outro esquema nem executa métodos. Campos escalares e listas escalares,
inclusive lista vazia com tipo conhecido, usam os tipos exatos do esquema.
Os campos podem ser escritos em outra ordem; a avaliação ocorre uma única
vez, na ordem escrita. A instância não está visível nos próprios
inicializadores. Identidade nominal do esquema é mantida na resolução.

## Layout de execução inicial

- AST e lowering representam construção e leitura nomeada. O resolvedor
  mantém uma entrada lexical nominal com ModelId e um mapa de slots
  de campos; confere todos os nomes, ausências, duplicidades e conflitos.
- O checker verifica a correspondência exata dos campos com o esquema,
  o layout e cada tipo. O solver existente restringe os slots aos tipos
  declarados e infere assinaturas escalares/listas a partir das projeções.
- No runtime, os campos são materializados em slots privados, avaliados
  sob o mesmo ledger da execução, e publicados só após todos os
  inicializadores terem sucesso. Nenhum estado de modelo é compartilhado
  entre frames; blocos limpam os slots inclusive em iterações e retornos.
- A leitura `produto.nome` resolve ao slot específico do campo, sem busca
  de string repetida durante a execução. Listas lidas têm a semântica de
  cópia já existente. O modelo e seus campos permanecem imutáveis.
- Efeitos de inicializadores são atravessados pelo analisador e conservam
  as preflights/grants existentes. Projeções de model não são provas de
  caminho literal para o gateway de arquivos. Sem ampliação de autoridade,
  IO real, wire HTTP, dependências ou formato de distribuição.

## Recorte e pendências

Este é um layout local especializado, não a implementação completa de
`Type::Model` como valor de primeira classe. A construção é permitida
na raiz, funções e blocos, mas não como expressão arbitrária, argumento
ou retorno de modelo inteiro. Não há atribuição de modelo inteiro,
mutação de campo nem listas de models. A leitura por ponto é para nome
de instância visível e campo direto; não há acesso encadeado nem
interpolação direta de campos (pode ler o campo em uma variável escalar).
`ai` continua reservado como nome de instância para não tornar ambíguo
o namespace contextual de comandos AI. As declarações seguem os limites
de 256 esquemas e 64 campos, não há quota nova de instâncias: source/
tokens, slots e ledger existentes limitam trabalho.

Próxima etapa: representação nominal de primeira classe, assinaturas e
listas de models, sem aceitar automaticamente novas formas de construção
embutida, cópia ou mutação. Optional/result e módulos continuam pendentes
de regras de construção e uso; F6d.1, G1/G2 composto e G5a seguem abertos.
Os nomes já aprovados não implicam gramática completa aprovada.

## Evidências

Primeiro preflight 52872242429 detectou integração incompleta no dispatcher
do resolvedor e em file_sim; correções no segundo probe e preservação da
gramática de interpolação existente.

Preflight 52872496844 verde nos dois SOs: Linux 2212, Windows 2211 execuções
aprovadas (4423 no total; 2+3 ignoradas condicionais/preexistentes).
Oito testes de instância e um de preflight de arquivo novos; workspace
default, Core experimental, release dirigido, fmt e Clippy verdes.
Os SHA256 dos onze arquivos Rust formatados coincidem entre Windows,
Linux e a preparação da branch final. Pós-merge do PR #53: CI
52871446314 (15/15) e distribuição 52871446355 (3/3) verdes.
Merge condicionado à CI oficial, E3 quando acionado e distribuição verdes.
