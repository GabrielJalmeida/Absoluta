# E05.6 — Bootstrap e status do journal pela CLI experimental

26/12/2026. Validada no recorte local observado. E05 permanece fechado; não é release.
E05.5: ver evidência e ressalvas em F4b_E05_5_ADAPTER.md.

## Objetivo

Permitir que o operador prepare e inspecione o journal persistente
em um workspace local controlado. O executável ainda não pode
executar efeitos de arquivos de scripts. A feature Cargo
experimental-files não é padrão. Sem alteração na sintaxe .abs,
nas dependências resolvidas ou no formato do journal.

## Contrato de operação (experimental; não API estável)

Em uma pasta local dedicada, com a fonte em uma subpasta:

```text
workspace/
    projeto/
        programa.abs
        entrada/
        saida/
    run-journal/    (criado explicitamente por files init)
        binding.bin
        run-00000001.bin    (somente quando existir run admitido)
```

Com binário construído com --features experimental-files:

```powershell
absoluta files init projeto/programa.abs
absoluta files status projeto/programa.abs
```

O diretório atual do processo é a âncora explicitamente escolhida
pelo operador; não o diretório de um script executado. A CLI abre
um Dir da âncora, entrega ao adapter a fonte relativa UTF-8 validada
e não reconstrói um caminho absoluto via canonicalize. Exige fonte
em subpasta, extensão .abs exata, sem . ou .., prefixos absolutos,
aliases proibidos, componentes inválidos ou argumentos adicionais.
O adapter valida identidade de diretórios/arquivo e tamanho;
não há busca ascendente, escolha automática de âncora ou fallback.
O store é irmão da árvore de fonte, não está sob seus grants.

A âncora deve ser confiável e dedicada: não selecionar raiz do
disco, diretório compartilhado, repositório com dados de terceiros,
rede/FS remoto ou namespace sujeito a modificações hostis. O
diretório atual é escolhido pelo operador; a abertura ambiente
desse único handle não autentica a origem do diretório nem isola
a CLI de adversários. Regras e limitações E05.3–5 continuam válidas.

Init é uma operação administrativa de I/O real, não efeito de
script. Cria exclusivamente run-journal e seu marker, recusa
store existente (mesmo vazio) sem modificar arquivos. Depois
reabre e verifica vínculo e histórico vazio antes de sucesso.
Se a fase após criação falhar, reporta estado desconhecido e
preserva o que ficou no disco, sem deleção/reparo/retry automático.
A fonte é lida de forma limitada para seleção de raiz; init/status
não fazem parsing/execução e sucesso não afirma sintaxe válida.
O vínculo é entre âncora, raiz (pai da fonte) e store, não identidade
permanente de um arquivo .abs específico nem hash do conteúdo.

Status valida o journal existente somente leitura e produz
estado bounded (available / needs-review / full), contagem,
IDs de run, selo e registros de efeito/outcome, com indicação
de evidência quando presente. Não imprime caminhos, nomes,
identidades nativas, bytes de arquivos ou do marker.
Exit 0 significa que foi possível inspecionar o estado, inclusive
needs-review/full; não significa autorização nem execução futura
possível. Histórico inconsistente retorna erro; não produz relato
parcial que possa parecer seguro. Sem status, criação ou concessão
automática; não remove registros mesmo se o histórico estiver cheio
(16 runs); não sela um run interrompido, não reexecuta efeitos,
não concede poderes à saída de status.

## Diagnósticos

Reutiliza códigos e exit codes existentes; mensagens fixas, sem
detalhe de SO, caminho ou conteúdo arbitrário:

- ABS-CLI-001 / 1: seleção/opção inválida ou feature desativada.
- ABS-CAP-001 / 4: objeto inseguro ou não autorizado.
- ABS-RUN-003 / 3: limite excedido.
- ABS-RUN-008 / 3: indisponível ou store existente.
- ABS-RUN-009 / 6: estado/vínculo/journal desconhecido, preservar.

A interface administrativa nesta candidata é humana, sem --format,
--policy ou flags de grant; não é a interface permanente de
manutenção. Policy externa restritiva, integração das flags do
autor e rota de execução serão validadas separadamente.
Run/check/simulate sem novos efeitos; mesmo binário com feature
rejeita -r/-w/--read/--write. Build padrão não anuncia comandos
administrativos e os rejeita. Setup não habilita acesso de script.

## Evidências locais

- Conjunto padrão Windows: 750 ativos esperados (500 Core unitários,
  32 integração Core, 218 CLI), 1 symlink ignorado.
- Alvo adapter_api com feature: 10/10 release offline Windows
  aprovados (3 anteriores + 7 novos), check, Clippy -D warnings e
  build release com feature aprovados; repetidos com sucesso.
- Log padrão release truncado no início: 683 ativos nos resumos
  visíveis, 0 falhas, 1 symlink ignorado (75 ativos no alvo
  file_read_poc; 500 Core unitários + 32 integração Core).
  Build release padrão aprovado. Total previsto 750, não afirmar
  contagem integral. Fmt/check/debug e Clippy padrão não constam
  integralmente; Linux/FS e symlink separado não comprovados.
- Testes: default não expõe administração; init/status válidos,
  falta de store/recusa de duplicação, parâmetros/path inválidos,
  hardlink e fonte grande, store preexistente/corrompido, vínculo
  com outro diretório, histórico gerado pela API com evidência,
  remoção sintética de selo e histórico cheio/corrompido, sem
  alteração indevida, sem vazar payload, flags ainda negadas.
- Repetir fmt/check/Clippy/test/build offline padrão e com feature,
  conferir Cargo.lock local já validado. Testar Linux e OS/FS
  específicos antes de homologar. Nenhum teste de segurança
  prova contenção absoluta. Não usar como sandbox.
- Toolchain Rust indisponível no ambiente de geração; pacote
  revisado estruturalmente, validação de compilação ainda local.

## Próximo passo

E05.7 candidata integra grants e policy restritiva ao binário exclusivo
de desenvolvimento, com preflight antes da reserva, mantendo build
padrão bloqueada. Validar essa rota antes de qualquer promoção;
operação de retenção, matriz Windows/Linux/FS e gate E05 continuam
pendentes. Ver F4b_E05_7_EXECUCAO.md.
