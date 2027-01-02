# F6g.0 — baseline operacional do backend local

01/01/2027. Base aceita `95ab64661070e32e511a30a1b150b82899697153` (#100): F6f.0–5 encerrada exclusivamente no recorte local experimental. [CI 15/15](https://github.com/GabrielJalmeida/Absoluta/actions/runs/53215855796), [distribuição 3/3](https://github.com/GabrielJalmeida/Absoluta/actions/runs/53215855582), [PG 3/3](https://github.com/GabrielJalmeida/Absoluta/actions/runs/53215855578), [preview 4/4](https://github.com/GabrielJalmeida/Absoluta/actions/runs/53215855504), árvore exata `00f31d9a92f4cf449b04db90e59ae12224b0660d`. A entrada F6g.0 é candidata até CI estrito.

## Escopo e inventário

Medir antes de mudar concorrência, filas, quotas, pooling, observabilidade ou deploy. O fixture HTTP continua legado, não autenticado, loopback com dados fictícios; a porta Rust protegida F6f é distinta. Não medir isolamento de segurança, persistência real ou desempenho comparativo a partir deste teste.

| Componente | Controle existente | Prova futura necessária |
|---|---|---|
| Gateways checked, autorização host-only | F6c–F6f; transições puras, identidade fictícia e escopo fixo | Observabilidade e custo; qualquer integração HTTP autenticada exige decisão |
| Transporte | IPv4 loopback, 8 slots de conexão, 1 invocação, 2 s request, 5 s conexão | Carga, recuperação, quotas agregadas; não inferir SLO/limite físico |
| Worker | Cancelamento/deadline cooperativo, join e retorno dos permits | Falhas e shutdown, observabilidade de recursos |
| PostgreSQL | F6e: scope fixo, worker supervisionado, commit incerto sem retry | Custo PG, indisponibilidade, recuperação; sem pool/HA definido |
| Executor | E3 A síncrono provisório; B/C ensaios separados | Comparação equivalente de domínio antes de selecionar novo modelo |
| Distribuição | Windows/Linux e candidatos de release | Procedimento de operação, configuração e recuperação local |

## Teste e metodologia

No alvo `domain_http`, com feature existente `local-http`, teste estatístico de nearest rank e teste TCP real:
- Criar oito produtos fictícios e aquecer com quatro leituras.
- Executar 32 listagens e 16 atualizações sequenciais, verificando estado e JSON integral.
- Oito ondas: listagem admitida por 100 Continue (sem sleep arbitrário); simultaneamente duas health com 200 e duas listagens com 503 busy; concluir corpo original e conferir resposta 200. Cinco conexões lógicas por onda, abaixo do teto de oito, não prova saturação do SO. Nenhuma repetição automática.
- Conferir catálogo final, parar e verificar fechamento do socket, reiniciar fixture com catálogo vazio e parar novamente. Reinício de memória não mede durabilidade PG.

Contabilidade: **88 observações temporizadas** (32 listagens + 16 atualizações + 16 health + 16 busy + 8 conclusões admitidas). Seed, aquecimento e conferências finais não entram nas séries; startup, shutdown, restart e segundo shutdown são medidas separadas. JSON `F6G_LOCAL_HTTP_BASELINE` com schema, OS, arquitetura, perfil e paralelismo disponível, amostras brutas em ns, contagem, mínimo, p50/p95 nearest rank e máximo. Latências seriais/health/busy incluem TCP até resposta completa; conclusão admitida exclui retenção artificial. Startup mede obtenção de endereço pronto; shutdown inclui verificação do socket. Sem limiar arbitrário, SLO, benchmark de throughput, comparação de linguagens ou claim de produção.

Reproduzir (após preparar toolchain/dependências):
```powershell
cargo test -p absoluta-server --features local-http --release --locked --offline --test domain_http f6g_loopback_operation_baseline -- --exact --nocapture
```

A CI mantém os 21 jobs obrigatórios e adiciona essa execução release aos jobs de validação já existentes Linux/Windows, após a suite release HTTP, para conservar o JSON bruto nos logs. Sem novo lock, dependência, syntax, runtime, contrato, quota ou deploy.

## Sequência proposta, revisável

1. F6g.0 — baseline local.
2. F6g.1 — contadores e observabilidade redigida no host, sem endpoint de métricas público.
3. F6g.2 — carga, falha, concorrência, quotas, recuperação e perfis PG.
4. F6g.3 — comparação A/B/C com workloads equivalentes, promoção apenas com evidência e eventual aceite arquitetural.
5. F6g.4 — operação e empacotamento local, startup/shutdown/restart.
6. F6g.5 — gate de operação experimental, antes de F6h ERP de referência.

Levar pendências F6f: quatro versões yanked registradas, locks auxiliares, autenticação real, ACL/RLS, TLS/credenciais, isolamento/egress e listener protegido são gates pré-produção. Não escolher nova sintaxe/contrato, decisão de produto ou exposição externa sem aprovação.

## Gate de entrada

Exigir 15/15 CI, 3/3 distribuição, 3/3 probe PG no head exato, dois marcadores release Linux/Windows válidos com 88 observações cada, revisão do diff e equivalência da árvore de merge. Preview adicional separado; macOS opcional não constitui suporte. Nenhuma execução local alegada sem toolchain. Corrigir falha, não relaxar gates. Medidas por runner, não certificação nem publicação de versão.
