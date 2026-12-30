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
