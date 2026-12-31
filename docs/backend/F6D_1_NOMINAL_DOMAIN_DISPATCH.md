# F6d.1i — ponte de domínio nominal local

**Estado verificado em 31/12/2026:** PR #61 integrado: merge `c503661`, CI 52967888542 (15/15), E3 52967888558 (2/2), distribuição 52967888555 (3/3); pós-merge verde. Veja o [checkpoint de retomada](F6D_HANDOFF_2026-12-31.md); referências a CI pendente abaixo são históricas.

## Escopo homologado

- `list Produto catalogo = listar(produtos)`: a atribuição tipada recebe a lista pronta de uma função; declaração literal e imutabilidade preservadas.
- `ModuleProject` deriva contratos de modelos e listas nominais de funções checked exportadas em allowlist explícita. Invocação exclusivamente no host Rust confiável e local.
- Converte por movimento valores possuídos e valida identidade de esquema, aridade, tipos e limites agregados antes do runtime. O avaliador sem efeitos admite e contabiliza os campos, listas internas e externas, incluindo passos e cópias. A saída é convertida e revalidada contra o contrato checked.
- `invoke_export` continua restrito a dados escalares/listas escalares. Não altera o gateway ou manifesto HTTP existente, efeitos, dependências, quotas ou formato wire.

## Evidência prevista

Seis testes de integração da ponte nominal e dois do binding de lista retornada. Cobrem identidade por programa e tipo, listas vazias/populadas, campos, contabilidade, rejeição de export não autorizado/efeito/allowlist duplicada e imutabilidade. CI integral em Windows/Linux e workflows exigidos ainda pendem.

## Limite

Optional/result compostos e transporte HTTP de domínio ainda são etapas separadas. Nenhum teste usa dados reais ou código enviado por clientes. Não é uma ABI estável ou um servidor de produção.
