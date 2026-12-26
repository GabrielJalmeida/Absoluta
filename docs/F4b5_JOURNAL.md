# F4b.5b — Journal experimental de efeitos de arquivo

26/12/2026 — testes release e correção de Clippy aprovados no Windows. F4b.5a comprovada em release offline Windows:
600 testes ativos (440 Core + 160 CLI), nenhuma falha e um symlink
ignorado. Core debug 440/440 no trecho recebido, alvo file_read_poc
39 ativos, Clippy e build release aprovados. Dois bloqueios de
mutação por erro 32 aparecem no log intercalado; não atribuir a
testes individuais. Symlink separado desta revisão e Linux pendentes.

O autor confirmou expressamente a aprovação de toda a F4b.4 no
Windows, mesmo nos checkpoints sem logs detalhados. Linux e E05
continuam pendentes.

F4b.5b: 613 ativos release offline (448 Core + 165 CLI), zero falhas,
1 symlink ignorado. Core debug 448 e alvo 44 ativos no trecho recebido;
build release aprovado. Clippy falhou apenas pelo uso de chunks_exact
com tamanho constante (chunks_exact_to_as_chunks); a correção troca
para as_chunks::<EVENT_BYTES>() com comparação direta do array e
mantém o tratamento de restos. A revisão corretiva foi validada pelo autor: fmt, check, Clippy
sem avisos e 613 ativos release offline aprovados, 1 ignorado.
Não aparecem no novo log fmt --check, debug integral, build release
da revisão ou symlink separado. Não desativar o lint.

## Objetivo

Registrar a intenção de uma operação e seu resultado, distinguindo
uma falha conhecida de um efeito que pode ter ocorrido. Não repetir
automaticamente uma gravação de resultado incerto.

- Core: módulo file_journal.rs, modelo puro, sem I/O ou autorização.
- CLI: apenas tests/support/file_write_noclobber.rs utiliza o modelo,
  com arquivo de journal criado exclusivamente dentro da fixture
  sintética, fora da raiz de trabalho do programa.
- Nenhuma alteração na sintaxe, interpreter, policy, flags ou grants.
  Nenhuma operação de arquivo disponível para scripts.

## Contrato experimental

Um journal contém até 128 operações e aceita uma operação em andamento.
Cada efeito recebe um ID sequencial local. A capacidade para início
e conclusão é reservada no mesmo registro do modelo.

| Evento/estado | Significado |
|---|---|
| Begin / Pending | Operação admitida no journal; conclusão ausente |
| Denied | Escopo recusado |
| FailedKnown | Falha conhecida; esta tentativa não publicou um novo destino |
| Confirmed | Operação observada como concluída pelo POC, não prova de durabilidade após crash |
| Unknown | Publicação ou limpeza não estabelecida; bloquear novas operações |

FailedKnown não significa ausência de todo I/O (por exemplo, estágio
criado e limpo), nem ausência de um arquivo que já existia no destino.
Denied registra a tentativa, mas não concede acesso ao alvo.

Formato experimental: cabeçalho ASCII versionado ABS-FS-JOURNAL-POC-1
seguido de frames de seis bytes (ID u32 little-endian, operação, fase).
Somente Read/WriteNew e estados acima; sem caminho, payload, mensagem
do SO, segredo ou timestamp. O limite é cabeçalho + 128 x 2 x 6 bytes.
IDs não identificam recursos, sessões globais ou usuários.
Não é formato público estável.

No teste de escrita, criar journal exclusivo, escrever e sincronizar
cabeçalho; antes de chamar a operação de arquivo, escrever Begin e
sync_all; no retorno, escrever Finish e sync_all. Falha ao registrar
Begin impede a escrita; falha ao registrar Finish é Unknown mesmo
se o destino já foi publicado. A sessão fica bloqueada em caso de
falha de armazenamento do journal. Não apagar o destino como rollback.

O leitor puro rejeita cabeçalho desconhecido, frames inválidos,
truncamento, estados inconsistentes, sequência fora da ordem e
entrada acima do teto. Um journal com último Begin sem Finish
ou com Unknown bloqueia novas operações no modelo recuperado.
O modelo permite conclusão pelo chamador confiável durante a
operação normal; não há API de reconciliação nem rotina de retomada.
Read é representável, mas a integração com I/O de leitura ainda
não foi feita.

## Garantias NÃO oferecidas

- Não há autenticação, checksum, assinatura ou vínculo persistente
  entre journal, run e destino. O journal não identifica um arquivo
  para o operador reconciliar. É um modelo de estado, não auditoria
  forense, trilha completa ou prova de integridade.
- Sem fsync de diretório, sem teste de desligamento abrupto, sem
  promessa de ordenação persistente entre journal e destino após
  falha de energia. sync_all não estabelece essas garantias sozinho.
  Perda de frames inteiros ou alterações que mantêm formato válido
  podem não ser detectadas. Nenhum reinício real da CLI é protegido
  por este POC; não reutiliza journal anterior.
- Failpoints determinísticos antes/depois do append não simulam
  falha física, escrita parcial ou perda de cache do dispositivo.
- Pressupõe fixtures confiáveis e ausência de mutação hostil
  concorrente. Não se constitui sandbox, transação atômica ou
  autorização real. O contrato de F4b.5a continua limitado.

## E05 — recorte candidato para aprovação do autor

Atualização posterior: em 26/12/2026 o autor aprovou a forma
principal `save conteudo to: "saida/arquivo.txt"`. Ver F4b_E05.md
e F4b6a_SUPERFICIE.md; a proposta histórica abaixo é alternativa.

Antes de integrar filesystem de produção, delimitar explicitamente
o primeiro adapter: pasta de trabalho controlada pelo operador, FS
local previamente homologado, sem concorrência hostil; caminhos
relativos a raiz explícita a definir (recomendação: diretório do
programa, não o cwd), escopos de leitura/escrita independentes,
negação por padrão, escrita apenas de arquivo novo, sem overwrite,
delete, criação implícita de diretórios ou rede. Não prometer
contenção para scripts adversariais sem resolver as corridas e
verificar a autoridade efetiva por plataforma. Definir política
de journal/reconciliação, identificação e retenção de operações
sem expor dados, evidência de I/O, e testes de dry-run.

Proposta de superfície mínima para arquivo Text, ainda não aprovada
nem implementada:

```absoluta
conteudo = read "entrada/arquivo.txt"
save(conteudo, "saida/arquivo.txt")
```

read retornaria Text UTF-8; save criaria apenas arquivo novo e
não retornaria valor útil. A forma regular de chamada com dois
argumentos já existe na gramática. A forma de arquivo CSV com
opções nomeadas (schema/to) continua futura, a ser revisada com
o autor; não se assume que a proposta acima a substitui.
As flags futuras -r/-w, --read/--write permanecem rejeitadas.

## Validação e próximo gate

8 testes Core do modelo e 5 testes CLI em fixtures, total de
613 ativos cumulativos aprovados em release Windows (448 Core + 165 CLI), com 1 symlink ignorado
por padrão no Windows; alvo file_read_poc 44 ativos comprovados.
Linux: mesma previsão ativa pela troca do teste específico Windows
pelo symlink ativo. Não houve compilação no ambiente de entrega.

Cobertura validada: ordem Begin/Finish, estados conhecidos, limite, recuperação,
frames malformados, falhas antes do efeito e após publicação,
bloqueio após Unknown e ausência de payload/nome. Completar gates
remanescentes, incluindo symlink separado e Linux. Fechar recorte E05
com Gabriel conforme F4b_E05.md antes da integração; se não houver
garantias adequadas, manter POC isolado.
