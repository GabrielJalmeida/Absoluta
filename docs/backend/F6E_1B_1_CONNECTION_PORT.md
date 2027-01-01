# F6e.1b.1 — Porta host-only de prontidão PostgreSQL

Estado: implementação experimental em revisão; não equivale a adapter de armazenamento nem à conclusão de F6e.1b. Base: seleção F6e.1a (PR #77, merge 68f89253d210188b0909fefdc08cc0b19e3e55ba), PostgreSQL 18.7 / postgres 0.19.15. Sem nova sintaxe, dependência no workspace principal ou mudança no contrato HTTP.

## Protocolo e limites

- O host confiável fornece caminho absoluto do binário e porta IPv4 loopback; role e database fixos; opt-in da fixture e segredo sintético de 1–128 bytes ASCII gráficos. Não aceita URL, SQL, argv de negócio, host externo ou config de cliente. Sem TLS **somente** nesta fixture descartável; nenhuma autorização para produção.
- Processo filho direto descartável por operação: conexão síncrona, timeouts de sessão, verificação de role restrita, marcador de versão 1, leitura parametrizada de um dos escopos A/B e fechamento da conexão. Nada persiste; nenhum comando SQL arbitrário atravessa a fronteira. O código de saída só transporta categoria fechada; stdout/stderr do filho são descartados, ambiente limpo e sem segredo em argv. O segredo continua no ambiente do processo e na memória; não é cofre nem isolamento contra inspeção pelo mesmo usuário.
- Deadline monotônico fornecido pelo host, limitado a 10 s; cancelamento cooperativo do host, polling nominal 10 ms, kill seguido de confirmação via try_wait, até 1 s de janela de cleanup. Sucesso tardio descartado. O tempo de criação do processo e chamadas de SO não tem garantia hard real-time; timeout de socket e de statement isoladamente não cobrem handshake/servidor silencioso.
- Um filho por instância, empréstimo exclusivo; contadores started/reaped. Se não confirmar término, retorna CleanupUnconfirmed e mantém o slot ocupado; recover explícito antes de nova operação. Drop é melhor esforço, não substitui a responsabilidade do serviço de reter/quarentenar o port e escalar shutdown. Não há garantia de quota global, kill de árvore/processos descendentes, proteção de caminho de executável contra host comprometido ou cancelamento sem efeitos de uma futura escrita.
- Neste recorte a operação é somente prontidão read-only, não uma transação de negócio; FixtureRejected não comprova identidade de um servidor malicioso.

## Gates deste incremento

| Gate | Teste planejado |
|---|---|
| Configuração inválida e deadline/cancelamento antes do spawn | Nenhum filho |
| Falha no start | Estado sanitizado, nenhum slot ocupado |
| TCP fecha após aceitar | DatabaseUnavailable e filho coletado |
| TCP aceita mas não responde | DeadlineExceeded, EOF/reset observado e nova operação permitida |
| Cancelamento após aceite TCP | Cancelled, EOF/reset observado e filho coletado |
| PostgreSQL real 18.7 | Escopos A/B prontos, autenticação inválida rejeitada; debug/release em Linux |
| Regressões/CI | Probe original, fmt --check, Clippy, lock/audit isolado, CI e distribuição |

A CI executa testes sintéticos debug/release em Linux e Windows, testes reais Linux somente. Não alegar teste real Windows, recuperação de falha do SO na coleta, integração de domínio, pool reutilizável, segurança de produção, operação de escrita cancelável ou sucesso de gate até os resultados do SHA final.

## Evidência preliminar executada (não é o gate do SHA final)

Run [53093823167](https://github.com/GabrielJalmeida/Absoluta/actions/runs/53093823167), SHA de draft c315fb28e9d58f828e00beb6a47f20c10e7b60df, job Linux 164411207957: build e Clippy aprovados após rustfmt; 5/5 falhas sintéticas debug e 5/5 release; 6/6 regressões reais debug e 6/6 release; 1/1 novo teste de prontidão/autenticação real em cada perfil. Docker PostgreSQL 18.7 descartável removido. Os quatro arquivos Rust foram capturados, validados por SHA-256 e conferidos no branch final; a etapa temporária de formatação automática foi removida em favor de `cargo fmt --all -- --check`. No mesmo run, job Windows 164411207529: build/Clippy e 5/5 falhas sintéticas debug e 5/5 release com sucesso, sem DB real Windows. Auditoria isolada 164411207831: sucesso, 85 dependências. Os três jobs do probe preliminar concluíram verdes. O head definitivo, sem bootstrap, precisa repetir gates antes de qualquer merge.

## Continuidade

F6e.1b ainda depende da confirmação dos gates, contrato da fronteira de integração com o host de domínio, gestão global de capacidade/shutdown e revisão de comportamento em Windows real. F6e.1c (migrações versionadas) e seguintes não iniciadas. Não promover a dependência até revisão; não alterar sintaxe sem homologação.
