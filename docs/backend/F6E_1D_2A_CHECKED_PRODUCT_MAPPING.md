# F6e.1d.2a — mapeamento nominal checked de Produto

Status: draft dependente do PR #81, head estrito `f698717e`. Nenhum merge desta fatia antes do predecessor e CI exato.

## Recorte
- DTO `ProductRow` e `SnapshotLimits` compartilhados pelo pacote std-only `absoluta-postgres-port`; PoC reexporta os mesmos tipos e mantém SQL e migrations intactos. O DTO não prova identidade nominal; Debug não expõe os campos.
- A partir da lista de estado do próprio DomainGateway já bootado com manifesto checked, o ProductMapper exige o schema exato `estoque.Produto` (id: int, nome: text, quantidade: int) e seu registry original. Nem nome igual, nem layout igual, nem id de schema igual em outro programa substituem identidade por ponteiro. Não aceita registry ausente, incluindo lista vazia.
- `decode_rows`: valida quantidade, id, ordem/ordinais, unicidade, UTF-8 String, nome não vazio, budgets de lista total/per-lista e texto total/per-nome; constrói models com campos nomeados usando o registry checked; valida a lista completa via DomainContract. Nenhum estado publicado.
- `encode_rows`: revalida tipo nominal, registry, lista e invariantes antes de materializar binds tipados para escrita futura. Ordinal é posição da lista (zero-based) e pode compactar lacunas do armazenamento; não é campo de Produto, não altera a ordem lógica nem os IDs. Nenhuma escrita é executada.
- `limits(runtime)` reduz SQL ao mínimo dos tetos da fixture e dos budgets ativos do chamador (incluindo max_total_list_items). A fronteira conta texto/lista; o ledger do interpretador continua separado e é aplicado na invocação real. Não é limite de RSS nem orçamento HTTP.
- Token/deadline do chamador são preservados, checkpoints por registro, sem retry. Retorno parcial nunca publicado. Sem IPC de dados, conexão adicional, dispatch de negócio, transação de negócio ou persistência HTTP.

## Gates
Cinco novos testes `preflight_mapping_*` no gateway (executados no probe Linux/Windows, debug/release): roundtrip exato pela função checked `listar`, isolamento nominal entre projetos, limites apertados/capacidade lógica e invariantes, registry ausente e models inválidos, cancelamento/deadline e lista vazia. CI de regressão do PoC deve continuar verde. Draft usa rustfmt no runner apenas para capturar a formatação; revisão estrita obrigatória antes de merge.

## Próxima fatia
F6e.1d.2b: canal de dados host-only com protocolo fechado, limites antes da alocação, cancelamento/deadline e cleanup comprovado; integração real do snapshot com o mapper. Depois, named binds de escrita sob transação F6e.1e e CRUD F6e.1f. Sem nova sintaxe, grants, dependências, lockfile, API pública ou documento de distribuição.
