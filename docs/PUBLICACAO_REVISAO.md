# Revisão de publicação — evidência técnica, não certificação

## Resultados do candidato inicial do PR #16

- Main anterior `eff5073`: CI #65 concluída com sucesso.
- PR #16, workflow distribution #1 (run 52422753441), checkout de merge
  `263a0ab625bbbf59f0a48927fd7aa2a8c681bacb`: Gitleaks v8.30.0 sem
  candidatos de segredo; triagem adicional de 102 commits, 873 blobs,
  18 refs locais, sem candidato a segredo. Um caminho de usuário sintético
  de teste e quatro limitações de ZIP/XLSX malformados previamente avaliados.
  Resultados redigidos permanecem em artifacts privados; não copiar dados
  brutos de varredura para o Git.
- Títulos/corpos e comentários dos 16 PRs visíveis ao mantenedor verificados
  com padrões de credenciais/chaves e caminhos de usuário: sem candidato.
  Nenhuma issue separada encontrada pela busca. A listagem de branches
  mostrou as 17 branches do desenvolvimento, inclusive main e o PR #16.
  O mantenedor já autorizou a permanência do e-mail de autoria no histórico.
- Windows: compilação dos dois EXEs de instalação, instalação padrão, troca para experimental e desinstalação verificadas. A reinstalação imediata do teste falhou porque o desinstalador ainda limpava seus arquivos; a revisão seguinte espera a conclusão do processo antes de reinstalar, sem alterar a proteção de pasta vazia. Nenhum EXE Windows promovido pelo candidato #1.
- Linux x86-64: ambos TAR.GZ do primeiro candidato tiveram hash conferido,
  origem no checkout acima e modo executável 0755; CI de distribuição Linux verde.
- ZIPs Windows do preview #6 e TAR.GZ Linux do candidato #1: 109 declarações
  externas, arquivos de atribuição para todas. A declaração de `r-efi`
  oferece MIT ou Apache-2.0 ou LGPL-2.1-or-later; o pacote anterior só
  tinha README e aponta AUTHORS. Os candidatos seguintes também procuram
  AUTHORS/CREDITS/attribution e arquivos de avisos do runtime Rust. 
  Inventário all-features inclui deps target-specific, build e dev, não é
  lista de bibliotecas efetivamente ligadas. Os demais avisos incluem
  expressões ISC, BSD-3-Clause, Unicode-3.0, CDLA-Permissive-2.0, Zlib,
  LLVM-exception e outros; preservar o texto original, sem relicenciar.
  Verificar a licença efetiva e atribuição de binários finais antes da release.

## Canal de segurança

O mantenedor escolheu exclusivamente o reporte privado pelo GitHub, sem
designar seu e-mail para segurança. Conforme a documentação oficial, o
formulário de reporte privado é destinado aos repositórios públicos:
<https://docs.github.com/en/code-security/how-tos/report-and-fix-vulnerabilities/configure-vulnerability-reporting/configure-for-a-repository>.
Ativar e verificar o formulário imediatamente após eventual mudança de
visibilidade; não prometer disponibilidade enquanto privado.

## Gates que continuam abertos

- CI integral e distribuição Windows/Linux do commit final da main.
- Teste do instalador na máquina Windows 10 do mantenedor (CI Windows Server 2025).
- Revisão de atribuição final dos crates, runtime, compilador do instalador,
  assets próprios e material de teste. Não presumir cobertura jurídica de
  todos os componentes ou permissões de terceiros por ausência de alertas.
- Revisão de conteúdo hospedado, incluindo logs/artifacts ainda retidos;
  triagem Git e PRs não cobre automaticamente conteúdo apagado, credenciais
  locais, dados privados fora do Git ou segredos fora dos padrões.
- Preparar release privada com os hashes validados e revisão humana do draft.
  Ausência de assinatura deve permanecer explícita.
- Autorização final do mantenedor para tornar o repositório público.
