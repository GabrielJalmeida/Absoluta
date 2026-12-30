# B04 — Efeitos e replay (decisão restrita da PoC)

Status: E5a simulado aceito para Perfil A local após gate F6c, sujeito à
CI do fechamento. Não autoriza efeito externo, journal durável, política
pública ou retry automático. Referência: [revisão G3a](../../backend/F6C_3_GATE_REVIEW.md),
[efeitos fake](../../backend/F6C_3C_FAKE_OUTPUT.md),
[replay](../../backend/F6C_3D_STRICT_FAKE_REPLAY.md).

Preflight por raiz checked; grants fake explícitos, deny by default,
recibos redigidos e classificação conhecida/incerta preservada. Replay
estrito por raiz, ordem e bytes, divergência sem dispatch e sem fallback.
HTTP fixture usa PureBundle sem host autorizado; **nenhum efeito real**.
Alternativas como grant por efeito de topo, generic JSON call, blind retry
ou confundir audit log com replay continuam rejeitadas. Nenhuma nova
dependência. A homologia de I/O real, transação/idempotência, controle
e reconciliação fica em E5/E6/G4 e exige decisão específica do autor.
