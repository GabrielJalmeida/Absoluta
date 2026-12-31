# F6d.1e — Armazenamento nominal no runtime

31/12/2026. Base `802d1213394dbdcf3c791dac9b8b550f51d1721f`, PR #56 integrado
após CI 52894092532 (15/15), E3 52894092588 (2/2) e distribuição
52894092512 (3/3).

## Mudança

- `Type::Model(ModelId)` e `Value::Model(Box<RuntimeModel>)` preservam
  identidade de esquema no frame. O ModelId compacto de 16 bits preserva
  o limite de 4 bytes de Type; o registro já é limitado a 256 modelos.
  O valor é construído exclusivamente
  pelo avaliador com a forma indentada já homologada. Campos imutáveis
  armazenados em ordem do esquema; avaliação uma única vez em ordem
  escrita e publicação do slot apenas ao finalizar com sucesso.
- Resolver, checker e runtime verificam identidade/posição/tipo em cada
  projeção. O solver usa um bit local de armazenamento e os tipos
  escalares/listas de campo exatos, sem habilitar modelos na inferência
  das assinaturas. O esquema não é exportável por seu índice local.
- Um slot substitui os slots especializados de campos. Mantém a
  contabilidade lógica anterior de frames (um custo por campo), o
  ledger compartilhado, a cópia de listas e texto, a leitura direta
  por índice sem materializar uma lista inteira e a limpeza de escopo
  com checkpoints por campo.
- Análise de efeitos continua visitando os inicializadores; uma
  projeção não prova caminho literal para efeitos de arquivo.
  Contratos escalares e lista já existentes rejeitam valores nominais.
- `Type::ALL` mantém o universo anterior; não há comparações, mutação,
  printing, atribuição ou cópia de modelos inteiros nesta etapa.

## Validação

Três testes novos: um slot nominal por instância com identidade distinta
mesmo para esquemas estruturalmente iguais; orçamento de indexação direta
de lista em campo; equivalência do custo lógico de frame em ramo pulado.
Os testes anteriores cobrem ordem, visibilidade, imutabilidade, efeitos,
isolamento, tipos e limites. CI inicial detectou inflação de Type > 4 bytes; corrigida com ModelId
compacto de 16 bits, sem aumentar o limite do registro ou relaxar testes.
CI final Windows/Linux 52912328417 (15/15), E3 52912328395 (2/2), distribuição 52912328374 (3/3) verdes; PR #57 integrado em `7f328b6a288c2e28981dcdc0a4ea22db1522c10e`. Verificação pós-merge em execução.

## Próximo passo

Integrar tipos nominais exatos ao domínio de inferência e as anotações
homologadas em parâmetros/retorno (`fn consultar(Produto produto) -> Produto:`)
e transferência do valor inteiro, preservando identidade e orçamento
nas chamadas. Em seguida listas nominais, wrappers compostos e JSON.
Nenhuma nova sintaxe executável, dependência, autoridade, wire HTTP,
publicação de release ou fechamento de F6d.1/G1/G2/G5a.
