# F6e.1b.2 — Ponte de prontidão entre o gateway de domínio e PostgreSQL

Estado: implementação experimental em revisão. Base: F6e.1b.1 (PR #78), porta com processo descartável, prazo e confirmação de coleta; PostgreSQL 18.7 e driver 0.19.15 permanecem no workspace isolado.

## Decisão de engenharia

- Extração mecânica do supervisor e protocolo de saída para o pacote interno `absoluta-postgres-port`, somente biblioteca padrão. O worker continua no PoC e apenas ele depende de `postgres`. Um único código de supervisão atende tanto ao probe anterior quanto ao gateway; sem copiar lógica, sem novo pacote externo. Os dois lockfiles registram o pacote local; o root não contém os drivers PostgreSQL.
- Feature Rust explícita `local-postgres-probe` em `absoluta-server`; desabilitada por padrão. `PostgresProbeGateway` possui o `DomainGateway` já checked, a porta supervisora, configuração sintética confiável e um escopo fixo A ou B. Não recebe SQL, credenciais, escopo ou nomes de operação de clientes.
- Cada chamada de prontidão lê o resultado efetivo do novo processo e, só em sucesso, verifica a prontidão do gateway através de seu health interno existente. Uma única deadline monotônica e o mesmo `CancellationToken` passam por toda a operação. Sem cache, fallback em memória, retry automático, porta compartilhada, novos endpoints ou alteração de sintaxe.
- O bridge **não oferece dispatch de negócio**: o gateway ainda possui snapshot em memória, e prontidão do banco não comprova CRUD persistente. O adapter futuro deve fazer o banco a única fonte durável (sem dual-write independente), preservar as regras `.abs`, identidade nominal e codec e distinguir commit confirmado de resultado incerto.
- Estado Ready do gateway original não é prova de prontidão PostgreSQL; o chamador usa o resultado `ProbeOutcome` de cada operação. Cancelamento e deadline são categorias fechadas do Core, falhas da conexão e gateway permanecem sanitizadas. Se o filho não estiver coletado, o slot fica indisponível até recover explícito. Drain nega novas verificações; try_stop não declara Stopped antes de confirmação de cleanup. O host deve reter a instância e escalar shutdown na falha de coleta; Drop não é garantia. Uma instância tem um filho por vez, não quota global/process tree ou proteção contra executável host comprometido.
- Segredo sintético permanece no ambiente/memória do worker; só o operador fornece caminho absoluto. TLS, autenticação de usuários, escopo real, role/grants de produção, migrations versionadas, transações e exposição externa continuam fora do recorte.

## Gates do incremento

1. Boot do manifesto real de domínio existente; cancelamento/deadline antes do spawn; drain/stop idempotente sem novo processo.
2. Worker verdadeiro, conexão TCP sintética: peer fecha, peer silencioso sob deadline, cancelamento do token do Core após aceite; observar fechamento/reset real e contadores de coleta. Debug/release Linux e Windows.
3. PostgreSQL descartável fixado Linux: A/B prontos, duas verificações independentes por escopo (sem cache), credencial inválida rejeitada. Debug/release.
4. Repetir probe F6e.1a/1b.1, root CI, Clippy, fmt estrito, locks, auditorias; provar ausência de driver postgres/tokio-postgres no lock principal. Não alegar gate aprovado até SHA final e merge.
5. Windows DB real e falha do SO na coleta não são provados por TCP sintético. Gestão global de capacidade dentro do serviço e TLS não estão implementadas.

## Evidência preliminar (antes do gate do SHA definitivo)

- F6e.1b.1 (#78) mergeada em `f247109d719bc30146e22ac1f2b960337c525755` após 15/15 CI geral e 3/3 jobs do probe, ambos no head `dd86e286`. 
- Run preliminar [53095341074](https://github.com/GabrielJalmeida/Absoluta/actions/runs/53095341074), SHA `089cac0d69960bf49a7be4b0fa2b19800a81fb29`: Linux 34 execuções aprovadas (24 regressões + 10 novas); Windows 18 (10 regressões + 8 novas); total 52, debug/release. Novas provas do bridge: 1/1 preflight/drain em cada perfil/OS, 3/3 falhas TCP em cada perfil/OS e 1/1 PG real em cada perfil Linux. Root lock sem postgres/tokio-postgres; Clippy de ambos os workspaces e auditoria isolada verdes. PostgreSQL real Windows permanece não testado.
- Captura do rustfmt de cinco arquivos Rust em job Linux 164415952810, descompressão conferida por SHA-256, conteúdo remoto idêntico; etapa temporária removida, `fmt --check` restaurado. Repetir todos os gates no head definitivo.

Comparação com `main` após merge #78: base `f247109d`, ancestral comum `dd86e286`, apenas 14 arquivos da nova ponte; `main` contém somente um merge a mais, nenhum delta de código anterior pendente. O PR #79 só deve ser integrado após os gates completos do seu head definitivo.

## Próxima entrega

Após validação do head e merge, revisar fechamento da fronteira **no recorte local** da F6e.1b. Depois F6e.1c: migrations versionadas, papel DDL separado, assinatura/versão verificável, constraints e teste de schema incompatível em serviço descartável. Não avançar para operação de negócio sem gate; sem decisão de sintaxe, documentação pública de persistência ou mudança no contrato HTTP.
