# E05.8 — Arquivamento explícito de histórico experimental

27/12/2026 · decisão do autor aprovada; release Windows validada; CI #1 verde; promoção pendente.
Base confirmada: d667788; E05.7 validada em Windows/NTFS e Kali Linux/ext4.
Sem mudança de sintaxe, grants, dependências ou Cargo.lock. Feature não padrão.

## Contrato e uso

O operador escolhe uma âncora local dedicada e uma fonte dentro de um
projeto, tal como em E05.6/7. Não usar dados reais ou o repositório como
âncora de demonstração. Sem execução de scripts ou concessão de permissões:

```text
absoluta files status projeto/programa.abs
absoluta files archive projeto/programa.abs
```

- Somente uma janela cheia de 16 runs consecutivos, selados com efeitos
  conhecidos, permite arquivar. Selado como stopped não significa sucesso.
- O comando cria exclusivamente um arquivo novo `archive-00000001.bin`
  no store vinculado. Inclui formato versionado, vínculo observado, número
  do lote e os 16 registros originais prefixados pelo tamanho. Sem incluir
  texto do programa, payload de arquivos ou paths de efeitos.
- Nenhum run original é movido, apagado, sobrescrito ou renumerado.
  A capacidade de 16 ativos volta a ficar disponível; o próximo run
  recebe #17. A próxima manutenção cria o lote #2, e assim por diante.
- Toda nova admissão, status e manutenção conferem a sequência de runs,
  os lotes e seus originais byte a byte. Status lista também os arquivados.
- Histórico parcial não é elegível para a operação (erro de uso).
  Run pendente, incerto, interrompido ou inconsistência do conjunto
  bloqueia admissão e arquivamento. Sem reparar, completar selo, restaurar,
  reexecutar efeitos, remover evidência ou repetir operação automaticamente.
- Criação exclusiva, sync do arquivo e verificação posterior. Um arquivo
  parcial é preservado e bloqueia nova admissão; investigar, não apagar.
- Limites: 16 lotes arquivados (256 runs), mais 16 ativos, 272 runs totais.
  Ao atingir o teto, para sem descartar nada. Contagem global apenas no
  mesmo store; não é identidade universal. Mantém teto por run e orçamento
  de metadata existentes. O formato de run/binding anterior é preservado;
  binário antigo não admite inventário com arquivos de arquivamento.

## Limites e riscos

Arquivamento lógico: **não libera espaço em disco**, duplica apenas
metadata e não é backup autônomo, exportação restaurável, compactação,
retenção ilimitada ou trilha inviolável. Formato canônico/comparação não
autentica conteúdo nem prova que os efeitos persistiram. Operador confiável,
operações administrativas sequenciais, namespace local controlado;
sem garantia contra alteração coordenada de originais e arquivos, remoção
de uma cauda inteira sem evidência externa, crash/power loss ou escritor
hostil concorrente. Nenhuma promessa de transação, rollback ou exactly-once.
Antes de workload prolongado, decidir retenção/exportação e manutenção
confiáveis sob limites, com critérios próprios e validação independente.
Se o recorte experimental não for suficiente, manter bloqueio.

## Testes acrescentados

3 Core: codificação/vínculo/lote, rejeição de registros incertos/fora da
ordem, classificação do prefixo arquivado. 3 adapter em testes padrão:
arquivamento e IDs, incerteza, teto máximo. 7 integração real com feature:
dois lotes, setup/cheio, interrupção, truncamento/alias, falta de marker
ou original, stopped conhecido, vínculo estrangeiro e original alterado.
Teste existente de CLI padrão ampliado para rejeitar archive.

27/12/2026: Windows local E05.8 — cargo fmt, cargo check padrão e Clippy padrão/experimental aprovados; release offline 757 ativos padrão e 783 com feature, zero falhas, 1 symlink ignorado por suite; adapter_api 27/27 (incluídos nos 783). Debug integral, fmt --check, symlink separado e builds release separados não constam do log local; CI #1 posteriormente verde nos dois jobs obrigatórios, sem logs individuais nesta revisão.

CI #1 verde no resumo; consultar [homologação](F4b_E05_HOMOLOGACAO.md) e [parecer](F4b_E05_PARECER.md).

## Demonstração smoke (automatizada na CI)

Em fixture inédita com arquivo de texto fictício e programa
`read dados from: "entrada/dados.txt"`, sem gravação de arquivo de dados:
init; 16 execuções sequenciais explicitamente concedidas com `-r entrada`;
status deve mostrar full, 16/16. Uma 17ª tentativa antes do archive deve
falhar sem efeito ou novo run. Executar archive; status disponível,
0/16 ativos, 1/16 lotes arquivados, 16 runs arquivados. Executar uma vez
mais com -r, conferir #17 e preservação dos 16 originais. O smoke automatizado em scripts/ci/smoke_files.py roda nos dois runners
Windows/Linux e confere os originais byte a byte. Verificar FS nos logs. Não usar o binário global.
Não manipular o journal para fazer essa demonstração passar.

Gate E05: parecer para encerramento restrito em F4c, aprovado pelo autor em 27/12/2026; promoção segue bloqueada.
