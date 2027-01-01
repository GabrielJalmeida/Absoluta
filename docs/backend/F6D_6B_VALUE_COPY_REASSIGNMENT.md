# F6d.6b — Cópia e reatribuição por valor

Data: 31/12/2026  
Estado: fatia aprovada pelo autor; F6d continua aberta.

## Decisão

```abs
Produto copia = caderno
list Produto outra_lista = produtos
outra_lista.add(caneta)
produtos = outra_lista
```

Cópia e reatribuição são por valor, sem aliasing e sem `.copy()`.

## Semântica

- Binding novo de model ou lista nominal exige tipo escrito e valor existente
  do mesmo tipo nominal exato.
- Variável ou parâmetro já tipado pode receber outro valor inteiro do mesmo
  tipo nominal exato.
- A leitura do valor de origem materializa cópia independente e cobra texto,
  itens e campos no ledger existente.
- `add`, `remove` e atribuição indexada na cópia não alteram o original.
- Campos de model continuam imutáveis; só o valor inteiro pode ser trocado.
- Parâmetro é local: reatribuí-lo não altera o chamador.
- Variável de iteração continua sendo leitura do item atual e não pode ser
  reatribuída.
- Igualdade estrutural de model ou lista nominal continua fora.
- Wrapper `optional`/`result` inteiro não ganhou cópia ou reatribuição nesta
  fatia.

## Evidência

`crates/absoluta-core/tests/value_copy_reassignment.rs` cobre cópia de
Produto, lista nominal e lista escalar, mutações na cópia, reatribuição,
parâmetro local, tipo divergente, campo imutável, igualdade rejeitada, CRLF
e ledger de texto/lista.

## Limites restantes

Composição adicional de tipos, execução de projeto e fechamento da F6d são
fatias separadas. O site público da documentação permanece intocado até o
fechamento real da F6d.
