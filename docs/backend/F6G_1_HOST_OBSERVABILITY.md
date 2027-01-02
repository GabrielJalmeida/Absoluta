# F6g.1 — Observabilidade local, host-only

Data: 02/01/2027. Escopo experimental; não é servidor público.

## Evidência de entrada

F6g.0 integrada pelo PR #101 (main `79d8e0a6013656573d6c06c7f5889e5b006c3f6f`, árvore `567f51b0a48feedec1a4114be68cbd269a099f43`), com 21/21 gates obrigatórios e 4/4 adicionais no head exato. Logs release de Linux e Windows: 88 observações por plataforma, total 176.

| Operação | Linux p50 (ms) | Windows p50 (ms) |
|---|---:|---:|
| Leitura | 0,148 | 0,548 |
| Atualização | 0,176 | 0,573 |
| Health | 0,104 | 0,780 |
| Recusa por saturação | 0,110 | 0,711 |

Amostras experimentais, não uma comparação controlada entre plataformas. Shutdown de aproximadamente 2,028 s observado em Windows: investigar sem pressupor causa.

## Implementação proposta

- `serve_domain_fixture_observed` retorna ao host confiável um handle de leitura `HttpMetrics` e o futuro do servidor. Cada fixture possui armazenamento independente; clonagem do handle não duplica contadores.
- Snapshot coerente protegido por mutex breve, sem await sob lock, contadores saturantes de tamanho fixo. Opt-in; fixtures existentes continuam sem coletor.
- `started`, `in_flight`, `peak_in_flight`; respostas 2xx, 4xx, 503, 504, outros 5xx e demais status; `dropped`; soma e máximo de duração monotônica das respostas concluídas (ns).
- A observação inicia na entrada do middleware e registra exatamente um terminal por conclusão ou drop. O tempo inclui as verificações do middleware, não mede entrega pela rede.
- 503 agrega recusa por capacidade e indisponibilidade; 504 representa status da resposta (não comprova interrupção de worker). Drop não prova rollback, cancelamento do worker ou ausência de efeito. Rejeições anteriores ao middleware não são contabilizadas.
- Nada de payload, rota, cabeçalhos, identidade, credenciais, identificadores por requisição, logs de cliente ou labels dinâmicos. Nenhum endpoint de métricas. Nenhum contador de sistema operacional, heap, filas internas ou PG.
- Sem novas dependências, sintaxe .abs, alterações de contrato JSON/HTTP, limite operacional, configuração de segurança, persistência ou deploy.

## Validação e aceite

Testes unitários: categorias fixas, contabilização terminal, drop e gauge, saturação de contadores e isolamento.
Teste de integração HTTP local: fixture opt-in, duas instâncias, health, JSON inválido, rota /metrics inexistente, sobreposição controlada e 503, retorno do gauge a zero, cópia do snapshot e isolamento de instâncias.

Executar CI obrigatório integral (21/21), registrar checks adicionais e confirmar head exato e equivalência da árvore antes do merge. Não considerar PR em validação como integrado.

## Continuidade

F6g.2: carga e falhas reproduzíveis, caracterização da anomalia de shutdown no Windows e medição do overhead opt-in. Não declarar desempenho de produção. Gates da F6f para produção permanecem: autenticação real, ACL/RLS, TLS, egress, credenciais e listener autenticado.
