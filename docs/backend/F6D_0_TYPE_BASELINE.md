# F6d.0 — Entrada e caracterização de tipos de domínio (E1b / E2)

Início condicionado ao aceite F6c no mesmo PR. Autor solicitou iniciar
a F6d em sequência, sem aprovar nova sintaxe, novos grants ou wire.
Este checkpoint valida o estado de partida e desenha a próxima fatia;
não implementa tipos compostos públicos nem CRUD.

## Inventário verificável no código

- `types.rs`: `Type::ALL` tem 9 candidatos finitos de assinatura:
  Int/Float/Text/Bool/Unit e List de cada um dos quatro escalares.
  Table tem SchemaId local e Document é associado ao runtime;
  não são tipos gerais de fronteira. O solver atual não deve ser
  estendido por bitmask arbitrária.
- `value.rs`: ListValue possui vetor de Value e tipo escalar, verifica
  tipo de itens; Value::List já existe na linguagem. Não há Record,
  Sum/Option/Result ou List de compostos.
- `backend_contract.rs`: contrato detached escalar validado a partir
  da referência checked pertencente ao programa; não prova anotação
  explícita, exportabilidade ou ausência de efeito. List/Table/Document
  não são admitidos. Valor owned e sem coerção.
- `backend_invoke.rs`: PureBundle só aceita assinatura escalar e
  raízes allowlistadas verificadas com análise transitiva. Handle
  vinculado ao bundle, contexto por execução, sem topo/host/grant.
  `backend_codec.rs`: JSON posicional escalar, sem estruturas.
- Crate server: manifesto Rust interno, método+path fixos; adapter
  HTTP continua local, sem novos endpoints de domínio.

## Teste novo (sem mudar produção)

`crates/absoluta-core/tests/f6d_type_baseline.rs` usa a sintaxe
já existente de inferência e lista literal para quatro famílias:
Int, Float, Text, Bool. Para cada família verifica:
1. checker preserva List<Scalar>, retorno escalar, retorno lista;
2. ScalarContract recusa parâmetro lista e retorno lista de forma tipada;
3. PureBundle recusa a allowlist inteira que inclui um root incompatível;
4. allowlist apenas escalar continua funcionando, sem admitir os outros
   roots. Não promete execução composta, transporte ou serialização.
Repetir default/experimental, debug/release, durante preflight.
Não mudar a política de análise/controle/erros existente.

## Próxima fatia técnica E1b.1 (proposta, não homologada)

Começar com as listas homogêneas **já suportadas pela linguagem** em
um descritor interno versionável/owned e validação de tamanho/tipo.
Comparar uma extensão pequena do contrato interno com descriptor
separado para compatibilidade; conservar o contrato escalar e rejeição
de Table/Document. Não promover a lista ao HTTP sem teste de invocação
composta, quotas agregadas, codec bounded, schema e gate de segurança.
Depois propor, com exemplos em .abs para o autor decidir:
- representação de records nominais e campos obrigatórios/opcionais;
- Option/Result e modelagem de erros de domínio;
- módulos/import local, visibilidade e assinatura explícita;
- contratos de APIs, binding/manifesto vs alternativas, JSON estrito,
  documentação gerada, CRUD fictício em memória e tarefas DX.

Não implementar nova gramática antes de decisão do autor. Sem registro
público, I/O real, credenciais, banco, chamada externa ou release.
G1/G2 composto/G5a-b continuam abertos.
