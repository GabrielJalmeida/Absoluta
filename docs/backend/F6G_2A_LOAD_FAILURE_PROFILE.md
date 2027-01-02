# F6g.2a — Perfil local de carga, falha, custo observacional e shutdown

02/01/2027. Candidato de testes, não serviço de produção. Base aceita: PR #102, main `64c92f8c7cb50b16f0d9b1e29cf8de373d4b191e`, árvore `93525c0e3f9867e0f7098118d1cf77585c0509ea`, 21/21 obrigatórios e 4/4 preview no head exato. [F6g.1](F6G_1_HOST_OBSERVABILITY.md) documenta o aceite. A demora Windows se repetiu (~2 s no teste antigo), que combinava supervisor + tentativa sem sucesso de conexão. Hipótese a testar: custo da conexão TCP pós-stop, distinto de encerramento real; não assumir causa antes dos dados.

## Metodologia candidata

Certificar apenas contrato experimental de memória, porta aleatória loopback IPv4, dados fictícios, sem acessos externos. Nenhuma alteração no código do servidor, runtime, dependências, sintaxe, quota, deploy, autenticação ou contrato HTTP.

1. Perfil pareado intra-runner, ordem A/B, B/A (A padrão sem coletor; B opt-in). Quatro instâncias novas, catálogo vazio, 4 aquecimentos e 16 listagens temporizadas por instância. Total 64 amostras medidas, 32 por modo. Mesma configuração cliente e servidor. Cada retorno 200 e JSON vazio. Capturar snapshot apenas após desligamento observado: 20 entradas e 20 respostas 2xx, pico 1 e zero em voo. Não confundir duração interna agregada do middleware com latência de ponta a ponta. Sem inferência causal estatística forte, sem limiar de regressão ou teste de throughput.
2. Instância observada separada, 1 produto fictício; 12 ondas com admissão confirmada por 100 Continue: duas health 200, duas invocações 503 busy, uma conclusão admitida 200, abaixo do limite de 8 conexões. 60 amostras de pressão: 24 health, 24 busy, 12 conclusões. Nenhuma repetição automática e nenhuma alteração de quota.
3. Atualização admitida com corpo deliberadamente não fornecido, expira pelo deadline existente de 2 s e retorna 504. Conferir catálogo inalterado; executar uma nova atualização válida depois do timeout e confirmar leitura final. Não generalizar ausência de mutação a falhas pós-dispatch ou commit incerto. A recuperação é observada, não uma repetição de operação ambígua.
4. Após cada uma das cinco instâncias: cronometrar separadamente sinal + conclusão do supervisor (join e reserva conferida) e tentativa de conexão TCP pós-stop que deve falhar. Limites de teste 10 s para supervisor e 8 s para probe, não limiares de performance. Registrar tipo de erro, não endereço nem credencial. Medições não isolam fases internas da função de encerramento.
5. Snapshot de pressão deve ter 65 entradas, 40 respostas 2xx, 24 respostas 503, 1 resposta 504, zero em voo/drops/outros, pico 2–5. Inclui seed e 3 verificações/operações de recuperação fora das amostras de pressão. Total 125 amostras operacionais temporizadas (64 + 60 + 1 timeout); 5 pares de tempos de shutdown/probe e 4 startups separados.

## Reproduzir após preparar toolchain/dependências

```powershell
cargo test -p absoluta-server --features local-http --release --locked --offline --test domain_http f6g_load_failure_and_shutdown_profile -- --exact --nocapture
```

A CI adiciona a execução explícita release nos jobs de validação existentes Linux/Windows. O marcador `F6G_LOAD_FAILURE_PROFILE` schema 1 contém metadados de runner, séries brutas e nearest rank, timeout, resultados de recuperação, shutdown e snapshots redigidos. Sem modificar a contagem de gates ou relaxar testes. Validar estruturalmente ambos os logs (ordem A/B/B/A, 64+60+1, quantis, status/contagens, shutdown/probe e integridade), exigir 21/21 obrigatórios no head exato, árvore equivalente antes/depois de integrar e registrar preview adicional.

## Limites e continuidade

O perfil é um ensaio pequeno de concorrência de memória, não uma prova de limite físico, SLO, capacidade de produção, segurança ou performance comparativa. A diferença entre observados e padrão inclui ruído de runner, agendamento TCP e execução de testes. Rejeições anteriores ao middleware não entram nas métricas. F6g.2 continua aberta: perfis PG e falhas pós-dispatch/isolamento e recuperação ainda devem ser caracterizados; não decidir pooling, cancelamento de commit, quotas novas, escalabilidade ou contrato público sem aceite. Gates pré-produção F6f mantidos.

## Aceite confirmado em 02/01/2027

PR #103 integrado na main `5afa70078c3eda77dd7ae5f3efad11732d8f2c40`, árvore `6d721e3446fb65b53b6e0f9f18259d753241d045` idêntica ao head `9ddcda2cf42fc2921f7318adfac352359f4e88c1`. [CI 15/15](https://github.com/GabrielJalmeida/Absoluta/actions/runs/53240871934), [PG 3/3](https://github.com/GabrielJalmeida/Absoluta/actions/runs/53240871924), [distribuição 3/3](https://github.com/GabrielJalmeida/Absoluta/actions/runs/53240871885), [preview 4/4](https://github.com/GabrielJalmeida/Absoluta/actions/runs/53240871918). Dois marcadores release de 125 observações cada, quantis recalculados das amostras brutas. Cada perfil confirmou 65 entradas, 40 2xx, 24 503, 1 504, pico 3, zero em voo/drops; catálogo preservado e recuperação confirmada.

| Medição | Linux | Windows |
|---|---:|---:|
| Supervisor (faixa, ms) | 0,116–0,192 | 0,169–0,252 |
| Probe pós-stop (faixa, ms) | 0,057–0,081 | 2.005,895–2.022,503 |
| Listagem sem coletor p50 (32 amostras, ms) | 0,215 | 0,349 |
| Listagem com coletor p50 (32 amostras, ms) | 0,208 | 0,345 |

Todos os probes deram ConnectionRefused. O atraso do teste antigo ocorreu no probe TCP pós-stop nestes runners, não no supervisor; mecanismo exato do SO não determinado. Pequena diferença de p50 não demonstra custo zero, aceleração causal, limite físico ou SLO. F6g.2b prossegue em PG.
