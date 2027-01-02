# F6g.2b — Perfil HTTP persistente PostgreSQL e resposta de commit perdida

02/01/2027. Candidato experimental; base aceita #103, main `5afa70078c3eda77dd7ae5f3efad11732d8f2c40`, árvore `6d721e3446fb65b53b6e0f9f18259d753241d045`. [F6g.2a](F6G_2A_LOAD_FAILURE_PROFILE.md) aceita com 21/21 obrigatórios e 4/4 adicionais, 250 medições Linux/Windows. A demora Windows antiga foi localizada no probe TCP posterior ao stop. Não há claim de mecanismo de SO ou produção.

## Desenho

Usar exclusivamente a fixture descartável PG 18.7 existente, executada por CI em Linux, role e escopos A/B fixados pelo host, worker pinado e testes serializados. O perfil não cria conexão externa, não muda servidor/driver/contrato, não expõe dados reais, não altera quota ou política de retry. Nenhuma nova dependência ou sintaxe.

- Validar sementes A/B controladas antes de escrever; adicionar um produto sintético A. Aquecer quatro listagens e quatro health. Cronometrar 16 listagens, 8 health reais e 8 atualizações, com respostas verificadas integralmente. Health PG usa o worker exclusivo, diferente da fixture em memória.
- Quatro pares de criações concorrentes em dois listeners/proprietários independentes do mesmo escopo, 8 observações. Cada operação deve confirmar seu próprio item; catálogo final contém todos os 10 registros esperados (inclui seed e produto inicial). Ordem dos pares não assumida. Sem replay. Verificar B intacto e restaurar A com exclusão explícita por identificador.
- Exercitar o fault worker já existente: descarta resposta após commit real. Cronometrar 500 redigido, health 503, escrita bloqueada 503, observação 200 por proprietário novo, e exclusão explícita 200 do registro de teste. Conferir commit efetivo, latch permanece bloqueado mesmo após limpeza independente, A e B restaurados. Não repetir a mutação ambígua nem usar a resposta perdida como sinal de rollback.
- 45 amostras medidas: 16 + 8 + 8 + 8 + 5. Tempos de boot do host e seu shutdown separados, boot não prova readiness PG. Quantis nearest-rank e valores brutos nas quatro séries, cinco valores individuais na falha. Seed, aquecimento, checagens extras, provisionamento e limpeza normal fora dos tempos. Sem medição de espera SQL isolada, saturação física ou throughput.
- O perfil usa a mesma infraestrutura da F6e já aprovada; antigo teste de restart real e fault tests continuam obrigatórios intactos. Windows continua com compilação e falhas sintéticas, não PG real.

## Reproduzir no ambiente descartável preparado pela CI

O passo `F6g persistent HTTP operation and commit-loss profile (release)` executa o teste ignorado explícito com os workers release existentes e a configuração de fixture já criada/validada pelo workflow; exige marcador e exatamente um teste aprovado. Não executar contra uma base de produção.

```text
cargo test -p absoluta-server --features local-postgres-probe,local-http --lib --release --locked --offline http::persistent::tests::f6g_postgres_http_profile -- --ignored --exact --test-threads=1 --nocapture
```

O marcador JSON `F6G_POSTGRES_HTTP_PROFILE` schema 1 contém metadados de runner, amostras em ns, códigos e flags de integridade, nunca credenciais, endereços, payloads, SQL, nomes de usuário ou dados de clientes. Validar schema, plataforma release Linux, cardinalidades/quantis, sinais de fault, isolamento de escopo e restauração. Exigir 21/21 gates obrigatórios no head exato, conferir preview em separado e árvore de merge idêntica.

## Limites

Não comparar diretamente com as listagens de memória de F6g.2a: fixture, cardinalidade, health e caminhos de persistência são diferentes. Este perfil inclui TCP HTTP, domínio checked, IPC/worker, driver e banco. Medidas de concorrência incluem sobreposição no cliente e não provam paralelismo SQL ou isolamento contra um atacante. Sem novos critérios de performance hard-coded. F6g.2 ainda requer revisão conjunta e decisão de continuidade; não homologa pooling, autenticação real, deploy, contrato, HA/DR ou SLO. Gates pré-produção anteriores permanecem.
