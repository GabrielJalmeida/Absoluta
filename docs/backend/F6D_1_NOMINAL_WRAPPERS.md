# F6d.1j — optional/result nominais

Homologado explicitamente: `optional Produto`, `optional list Produto`, `result Produto text`, `result list Produto text`, `none`, `ok`, `fail`, `has`, `is_ok`, `value`, `error`, parâmetros/retornos tipados com return explícito, e bindings tipados que recebem wrappers retornados de funções. Wrappers aninhados, propagação automática, mutação, coerções e erro nominal não foram adicionados. As formas escalares locais preexistentes seguem sua representação original.

Uma família nominal finita na inferência, com identidade de modelo exata verificada pelo checker, wrapper owned imutável e variante ativa única. Acesso à variante indisponível resulta em erro controlado. Cópias e entrada do host cobram payloads e passos no ledger existente; limpeza sob checkpoints. Contratos de domínio de funções checked incluem optional/result nominais e o host Rust puro convertido por movimento. Scalar/CompoundBundle continuam restritos.

Seis testes de integração previstos; CI pendente. Sem novo efeito, wire, dependência ou release. O codec JSON estrito foi separado; integração HTTP ainda é uma etapa distinta.
