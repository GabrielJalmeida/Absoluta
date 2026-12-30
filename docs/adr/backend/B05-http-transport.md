# B05 — Adapter HTTP e lifecycle (PoC local)

Status: implementação Axum/Tower/Tokio no recorte F6c (aceite condicionado
ao gate final); não seleção definitiva de stack para produção.
[Transporte](../../backend/F6C_5B_LOCAL_HTTP.md),
[lifecycle](../../backend/F6C_5F_SUPERVISED_LIFECYCLE.md),
[fechamento](../../backend/F6C_6_GATE_REVIEW.md).

Versões fixadas nos manifests/lock: Axum 0.8.9 (http1,tokio), Tokio
1.55.1 (rt-multi-thread, net, time, sync, io-util, macros), Tower 0.5.3,
http-body-util 0.1.3; defaults off, feature local-http opt-in. Inventário
de licenças/MSRV e auditoria original constam de F6C_5B; nenhuma nova
dependência aqui. Comparação: parser HTTP próprio descartado, Hyper
transitivo processa HTTP; Hyper+router direto ou Actix apenas se
necessidade mensurável. Sem comparação HTTP universal, sem SLO.
Loopback IPv4 porta efêmera, 8 sockets, 64 KiB, 2s request/5s connection,
worker único dedicado, shutdown supervisionado e contabilidade final de
reservas. Não garantir hard sandbox, quotas físicas, cancelamento de I/O
real ou teardown runtime. G6 e G4 bloqueiam exposição pública.
