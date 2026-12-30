# F6c.5d / E7a — Contrato declarado e manifesto tipado verificado

30/12/2026. Base: PR #46 integrado em `5e984684bf08d25bb6282aefcd8d96a8036b71cc`.
[CI pós-merge 52778793049](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52778793049)
com todos os jobs obrigatórios verdes (preview macOS opcional ignorado);
[distribuição 52778793278](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52778793278)
3/3. As quatro etapas HTTP Linux/Windows debug/release concluíram com sucesso.

## Problema e recorte

Até aqui o operador fixava cada caminho da fixture por índice de declaração.
Mover duas funções com a mesma assinatura poderia ligar uma rota à função
errada sem nenhuma falha da validação de tipos. Além disso, alterar a
assinatura de uma função admitida podia modificar o seu contrato de
entrada/saída sem recusa de boot.

Introduzir **somente metadata Rust experimental do operador**, sem parser
de arquivo, sintaxe .abs, novas keywords, grants ou contrato público.

- `ManifestRoute`: caminho HTTP literal, nome exato da função checked,
  sequência de tipos escalares esperados e tipo de retorno esperado.
- `Gateway::boot_manifest` limita quantidade, resolve nomes exatos no
  programa checked (não aceita nomes do cliente), reutiliza o boot
  existente e compara ordem, aridade, tipo e retorno do contrato admitido.
  Falha redigida (`UnknownRoot` ou `SignatureMismatch`); nunca retorna
  gateway parcialmente pronto. A checagem de proveniência, análise de
  efeitos transitivos, unicidade de raiz/path, limites e ausência de
  execução de topo permanecem na fronteira já existente.
- O worker HTTP e o roteador consomem a mesma tabela de manifesto.
  Nenhum índice de declaração em ROUTES. Antes de publicar ready, todos
  os contratos precisam bater; o bind inicial é apenas loopback efêmero.
  A tabela continua fixa: POST /multiply (Int,Int -> Int), /echo
  (Text -> Text) e /fail (Int -> Int). GET /health permanece separado.
- Não muda o formato de request/resposta, enum de erros de despacho
  ou limites HTTP, nem ativa backend por padrão. O boot por referência
  continua disponível para os testes locais existentes.

## Provas planejadas

Sete novos testes determinísticos em `tests/manifest.rs`:
1. Mesmo nome e assinatura com funções reordenadas; duas raízes de
   assinatura igual retornam resultados distintos corretos; hidden não
   acessível e topo inválido não executado.
2. Nome inexistente, vazio e case incorreto.
3. Aridade, ordem e tipos incorretos, e controle positivo.
4. Tipo de retorno alterado (inclusive Unit).
5. Drift de assinatura em segunda rota; recusa do manifesto inteiro.
6. Path inválido/reservado/duplicado, alias de raiz e efeito potencial
   continuam negados.
7. Cap de rotas e limites de argumentos/body preservados.

CI existente: fmt, Clippy, testes de workspace e feature local-http
debug/release em Windows e Linux, distribuição; não presumir resultado
antes dos jobs reais. O ambiente de edição não possui Rust local.

## Limites e próximo gate

Um nome + assinatura idênticos não provam equivalência de comportamento
nem identidade criptográfica do programa; não são versão de contrato,
assinatura digital, aprovação de exportação ou autenticação. Não há
formato de arquivo/manifesto externo homologado. Não implementar
sintaxe sem consentimento do autor. Nenhum dado real, acesso externo,
DB, deployment ou release. Revisar compatibilidade e política de erros,
framing e contenção de rede antes de declarar E7a/G3 concluídos;
G4/G6 permanecem abertos.

## Incidente de CI E4.4c independente do HTTP

No [CI 52782493158](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52782493158),
as quatro etapas HTTP Linux/Windows debug/release passaram no primeiro
head. O job Windows E4.4b/c/d (163374679789) falhou no assertion
`active_processes == 0` de `backend_admission_probe.py:317`.
O cenário hold_a reportou processo cancelado, spawned/reaped true,
exit 1 e 7 bytes observados, mas o snapshot do Job Object ainda era
total_processes=1, active_processes=1. O relatório ficou complete=false;
o pool registrou zero ocupação. Outros cenários do mesmo job não tinham
essa discrepância. Não assumir vazamento nem desprezar o contador:
a hipótese é defasagem entre sinalização do handle e a contabilidade.

Correção do **supervisor experimental de quota**, não do runtime .abs ou
HTTP: manter o Job Object e a reserva até confirmação de ambas as
observações. Reconsultar accounting por até a janela CLEANUP existente
(3 s) apenas depois de recolher o filho, sem ampliar CPU, memória,
deadline de execução ou número de processos. Se não zerar, a contagem
for inesperada ou o filho não tiver sido recolhido, devolver
cleanup_failed sem bytes, mantendo a reserva conservadora; a falha
permanece observável. O snapshot final também rege o watchdog CPU.
Depois da limpeza, não publicar sucesso se o deadline original ou
cancelamento tiver ocorrido. Sem assumir que a espera é uma quota física
ou um prazo hard do SO. Não reiniciar o job sem alteração nem apagar
a evidência do primeiro incidente. Artefato do cenário falho
18252539134, SHA-256 registrado no log:
5ccd5f92a680410f186dadf886f57a24cd334045f232aa6af7f6b55e9c7ac0c0.

Quatro regressões Python simulam contabilidade convergente, timeout
persistente, contagem/reap inválidos e cancel/deadline durante cleanup.
12/12 testes locais do recurso (inclui controles Linux reais) e 8/8
testes de admissão locais passaram. A prova de Windows real ainda
depende de nova CI; os mocks não são evidência de comportamento do
kernel. A fatia HTTP mantém os 7 novos testes do manifesto.
