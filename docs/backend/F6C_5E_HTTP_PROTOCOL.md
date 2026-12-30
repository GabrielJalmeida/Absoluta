# F6c.5e / E7a — Contrato HTTP experimental e framing validado

30/12/2026. Base: PR #47 integrado em `c64a428e59cc1a0ddaa4b6cfff020152a4a9e6c0`.
CI pré-merge 52783379898 (15/15), distribuição 52783379851 (3/3),
preflight 52783539312 (75/75 cenários de admissão Windows) verdes.
[CI pós-merge 52785247518](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52785247518)
15/15 e [distribuição 52785247541](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52785247541)
3/3. Preview macOS opcional não executado.

## Recorte e contrato

- Um enum privado `WireError` define exclusivamente os pares
  status/código/Allow da fixture. Nenhum argumento de cliente ou
  diagnóstico interno é utilizado na composição dos erros públicos.
  Preservar os formatos e os códigos experimentais anteriores.

| HTTP | JSON error | Allow |
| --- | --- | --- |
| 400 | local-only ou input | — |
| 404 | route | — |
| 405 | method | GET ou POST |
| 413 | request-limit | — |
| 415 | media | — |
| 422 | execution | — |
| 500 | internal | — |
| 503 | busy ou not-ready | — |
| 504 | deadline | — |

Respostas do adapter continuam JSON, Cache-Control no-store,
Connection close; 200 retorna o valor escalar já admitido ou
health. Sem mudar o encoder/decode do Core ou criar um envelope
novo para sucesso; HEAD, parser e falhas de transporte são tratados
pelo HTTP stack e não prometem um corpo JSON. Nenhum wire definitivo.

## Framing

Hyper continua sendo o único parser HTTP. No HeaderMap entregue
à aplicação, ausência de CL/TE é corpo vazio; comprimento explícito
exige um valor decimal único que caiba em u64. Recusar CL+TE visíveis,
duplicidade visível, codificações de transferência diferentes de um
único chunked (case-insensitive) e header Trailer. Não prometer
visibilidade de todos os headers originais: o parser pode rejeitar
ou normalizar antes do adapter. A política local é mais restrita do
que as possibilidades da RFC; não implementar parser próprio,
intermediário, proxy ou suporte geral a HTTP.

- POST: validar framing e comprimento declarado antes de reservar
  invocação, ler body ou emitir 100 Continue. Conservar Content-Type
  literal application/json e recusa Content-Encoding. Limite
  de 65536 bytes, um permit, deadline original 2 s; não ampliar
  quotas, tempo, fila, grants ou listener.
- GET /health: somente framing conhecido vazio (sem CL/TE ou CL 0).
  Rejeitar chunked inclusive vazio; escolha técnica conservadora
  para que health não espere terminador de um body enviado em partes.
- Usar Limited + BodyExt::collect da versão já travada 0.1.3, com
  mesmo limite, e conferir a contagem final de dados contra CL.
  Recusar trailers entregues ao adapter antes do gateway. Sem
  descompressão. Não garantir quota física de memória de parsing
  ou que frames descartados/normalizados pelo parser sejam visíveis.

Referências: RFC 9112, seções 6.2–6.3 e 7.1
(https://www.rfc-editor.org/rfc/rfc9112.html);
http-body-util 0.1.3 (https://docs.rs/crate/http-body-util/0.1.3).

## Evidência

Três novos testes unitários: matriz HeaderMap, limites/contagem
de body/deadline/trailer entregue, toda a tabela WireError.
Quatro novos testes de TCP loopback: contrato e recuperação de erros,
aceite no limite exato fixed e chunked e recusa acima, recusa
pré-body com Expect para health chunked/trailer anunciado, rejeições
do transporte malformado e recuperação de conexão nova. Repetir
testes anteriores de admissão, deadline, shutdown, manifesto e
gateway. Parser malformado pode responder 400/501 ou fechar o
socket; não exigir corpo da aplicação nesses casos.

Gate: preflight de formatação, Clippy e testes local-http nos
dois SOs; CI + distribuição verdes no head exato antes do merge.
Sem nova dependência, Cargo.lock ou sintaxe .abs. Nenhuma permissão
externa, dados reais, publicação, OpenAPI, autenticação, DB ou
exposição externa. Não fechar E7a/G3: revisar evidência de fronteira
HTTP e contenção/lifecycle ainda abertos. G4/G6 abertos.

## Pré-verificação

[Preflight 52791467664](https://github.com/GabrielJalmeida/Absoluta/actions/runs/52791467664)
na branch de probe (única diferença: workflow temporário), executa
rustfmt, Clippy, debug/release e três repetições TCP por SO. A formatação
observada no Linux foi aplicada ao candidato e conferida por SHA-256
(normalização LF): http.rs 83d5b61b48ba4331b57fdefa62931fc46347676b334510d43bb96b1ac6f7d856;
local_http.rs 6b6d1d5a587215576499f08ebcc793dcef0a51f8eb395fbe5ed9ddd96a3871b2.
Linux 98 execuções de testes aprovadas; Windows ainda em validação
no momento do preparo deste commit. Acompanhar o resultado e CI
integral do PR antes de integrar. Não mesclar o workflow temporário.
