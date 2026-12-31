# F6d.2a — contrato JSON experimental de domínio (codec)

**Estado verificado em 31/12/2026:** PR #62 integrado: merge `6ca4a50`, CI 52970572808 (15/15), E3 52970572827 (2/2), distribuição 52970572935 (3/3); pós-merge verde. Veja o [checkpoint de retomada](F6D_HANDOFF_2026-12-31.md); referências a CI pendente abaixo são históricas.

Homologação do autor em 31/12/2026: modelos como objetos com campos obrigatórios, listas homogêneas como arrays, optional ausente como null, result como objeto de variante exclusiva {"ok": valor} ou {"fail": erro}. Nenhuma coerção, chave extra, campo ausente ou duplicado; sem rede externa ou execução de código de clientes.

A prévia é direcionada pelo schema/contrato, e não por um DOM JSON genérico. Os argumentos permanecem um array posicional e os resultados são serializados no tipo exato; nomes de campos ordenados pelo schema na saída. Orçamentos cumulativos de texto e listas são debitados durante a decodificação; limites existentes de corpo/retorno/aridade e cancelamento são preservados. O resultado completo é revalidado antes de escrever no buffer privado limitado. Erros não incluem dados do cliente.

Sete testes de integração com dados fictícios, incluindo duplicatas via escape Unicode, inteiros/float estritos, listas vazias, variantes exclusivas, budgets, cancelamento e bytes. CI pendente. Este codec não publica endpoint nem altera o transporte escalar. Integração com manifesto/dispatch de domínio e lifecycle do gateway local precisa de validação própria.
