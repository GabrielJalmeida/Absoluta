# F6d.1d — Ponte checked para contratos de domínio

31/12/2026. Base `6cfb161b90b0d9c262b410bccfac9177b89d4492`, PR #55
integrado. Checks do head 52889580670 (CI), 52889580643 (E3),
52889580665 (distribuição), e do merge 52890766265 (CI),
52890766386 (distribuição): todos concluídos com sucesso.

## Implementação nesta fatia

- `DomainContract::from_checked`: deriva a assinatura exata da função
  realmente pertencente ao programa checked. IDs coincidentes de
  outro programa não são aceitos. Para o universo atual, mapeia
  apenas escalares, listas existentes e retorno unit.
- `ModuleProject::export_domain_contract`: consulta a assinatura
  somente após verificar o módulo, dependência direta e allowlist
  explícita, compartilhando a resolução com `invoke_export`.
- `ModuleProject::invoke_domain_export`: valida aridade, tipo, orçamento
  agregado e controle antes de preparar valores. Delega exclusivamente
  ao caminho CompoundBundle existente, sem host de efeitos. Confere
  o retorno e conserva o ledger. Recusa wrappers/model no contrato
  escalar/lista atual; nenhuma coerção implícita.
- Erros de fronteira e do avaliador continuam distintos. Sem publicação
  parcial, autoridade nova, exposição externa, novo formato wire,
  dependências ou alteração de release.

## Testes

Sete testes novos destinados a Windows/Linux: identidade checked,
visibilidade do contrato, listas inclusive vazias, falhas de tipo/aridade/
quota antes do avaliador, cancelamento e erro runtime distintos,
entrada não allowlisted e dependência direta autorizada. Nenhum
resultado de teste novo é declarado até os runners validarem o head.

## Próximo passo homologado

Autor aprovou em 31/12/2026 os modelos inteiros como parâmetros e retorno
(`fn consultar(Produto produto) -> Produto:`, `return produto`) e
listas nominais vazias/preenchidas, indexação e iteração. Preservar
campos imutáveis e construção por indentação. Os exemplos aprovados
estão no documento [decisões de superfície](F6D_1_SURFACE_DECISIONS.md).

A próxima implementação deve migrar os slots especializados para
valores nominais, resolver referências ao ModelId local, integrar a
inferência/checker/runtime e conservar orçamento e contenção. Depois,
listas nominais e wrappers em assinaturas, antes de JSON composto.

Esta ponte é deliberadamente transitória, com validação dupla do
domínio e da fronteira existente. Não é ganho de desempenho medido,
não habilita valores nominais em .abs nem fecha F6d.1, G1/G2 ou G5a.
