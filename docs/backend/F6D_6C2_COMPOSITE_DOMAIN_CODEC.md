# F6d.6c2 — domínio e codec JSON de valores compostos finitos

Subfatia da decisão C aprovada pelo autor em 31/12/2026. A F6d.6c1 liberou
campos compostos na linguagem; esta subfatia faz os mesmos valores atravessarem
a fronteira de domínio do host e o codec JSON estrito, sem sintaxe nova e sem
declarar contrato público estável.

## Superfície

Um `Pedido` composto pode ser parâmetro/retorno de export de domínio e pode ser
decodificado/codificado como objeto JSON aninhado:

```json
{"cliente":{"nome":"Ana"},"itens":[{"id":1,"nome":"Caderno"}],"observacao":null,"principal":{"id":2,"nome":"Caneta"},"brindes":[]}
```

- campo model vira objeto aninhado;
- campo `list Model` vira array de objetos;
- campo optional vira o payload ou `null`; `null` continua proibido fora de
  optional;
- a fixture HTTP local ganhou a rota stateless de probe `/pedido`, fora do
  contrato candidato, no mesmo padrão das rotas de probe existentes;
- o manifesto Rust do servidor aceita especificação recursiva de campo
  (`FieldSpec`), e a geração de OpenAPI/cliente TypeScript sabe emitir schema e
  interface de campo composto quando um tipo composto entrar no contrato
  candidato. O candidato atual continua sendo só o CRUD de `Produto`
  (`0.1.0-candidate.1`, instável); nenhuma rota candidata nova foi publicada.

## Regras preservadas

- Identidade nominal é por ponteiro de schema do mesmo programa/registry,
  inclusive aninhada: um `Cliente` estruturalmente igual de outro programa é
  rejeitado dentro de um `Pedido`.
- Codec continua estrito em todos os níveis: campo extra, ausente ou
  duplicado, tipo errado e coerção são rejeitados; sem DOM JSON genérico.
- Orçamento de fronteira conta texto e itens de lista aninhados no mesmo
  total; profundidade de composição continua limitada pelo schema validado
  (máximo 32) e pelos limites de bytes do codec.
- A admissão do avaliador cobra texto/listas aninhados no ledger da invocação.
- Erro nominal em `result` é a próxima subfatia da decisão C; propagação
  automática continua fora. A F6d continua aberta e o site público da
  documentação permanece intocado.
