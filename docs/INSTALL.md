# Install Absoluta — 0.1.0 Pre-alpha

[Português (Brasil)](#instalação-em-português) · [Online manual](https://absoluta-manual.vercel.app/)

## Windows (x86-64)

The distribution workflow builds two clearly labelled candidates:

- **standard** — recommended for getting started; core language and simulated effects.
- **experimental** — adds real file and AI operations under explicit authorization. This is not a sandbox. Use trusted programs, test data and services. No provider credentials or models are installed.

After the release gate, obtain the installer and its SHA-256 sidecar from the same
official GitHub release. Before the release, maintainers can use the
**Absoluta distribution candidate** Actions artifacts corresponding to the reviewed commit.
Check the installer hash in PowerShell:

```powershell
Get-FileHash .\absoluta-0.1.0-windows-x86_64-standard-setup.exe -Algorithm SHA256
Get-Content .\absoluta-0.1.0-windows-x86_64-standard-setup.exe.sha256
```

Run the installer normally as your user (not as administrator). Choose an empty
directory, language (English or Brazilian Portuguese), and optionally the user
PATH and source-file registration (selected by default on a fresh install). The default directory is
`%LOCALAPPDATA%\Programs\Absoluta`. This candidate is unsigned: a checksum
verifies integrity against its source, not publisher identity. Windows may show
a reputation warning. Do not disable Windows security or install unknown copies.

Open a **new** terminal, then:

```powershell
absoluta --version
```

Create a UTF-8 file `hello.abs` containing:

```abs
show "Hello, World!"
```

```powershell
absoluta hello.abs
```

If PATH was not selected, use the full installed executable path.
If another copy is on PATH, check `Get-Command absoluta` and choose the intended binary.
The optional .abs registration adds an Open with entry for a text editor (Notepad);
it never executes a script and does not change the user's default file handler.
Windows shows the transparent source-file icon when the registered handler is selected; another default editor can provide a different icon.
Applications started from an already-open terminal may still inherit its old PATH.

### Visual Studio Code (Windows and Linux)

Every distribution includes `absoluta-language.vsix`, a local declarative extension
for .abs recognition and transparent icons in light and dark icon themes.
The interactive Windows installer offers to install it when stable VS Code is
found in its standard locations; you may uncheck the option. Silent installs
never launch VS Code. For other installations, open Extensions in VS Code,
choose **Install from VSIX...**, and select the bundled file, or run from its folder:

```sh
code --install-extension absoluta-language.vsix
```

Reload VS Code if needed. Themes that override or disable language icons may
show another icon; the installer does not change your chosen theme. The extension
has no executable code and is not published to the Marketplace. It remains
installed independently of Absoluta; remove it from the editor if desired.

Install a newer candidate or switch mode in the same directory; both installers
share a single installation identity. The choice of folder is retained.
To move it, uninstall first. Uninstall from Settings or the Start menu;
only the installer's own files and registration are removed. The installer
records whether it appended its PATH entry, and does not remove an entry
that already existed. Personal configuration, user programs and models are
not intentionally removed. Back up your own data and use a separate project
directory; uninstall before relocating an installation.

The Windows ZIP is an alternative: extract into its own directory and run
`absoluta.exe` from there. No Rust toolchain is required at runtime.
The candidates are built with a static MSVC CRT; actual clean Windows 10
compatibility still needs a local test beyond the Windows Server 2025 CI runner.
Native Arm64 and 32-bit builds are not provided.

## Linux (x86-64)

Use the `standard.tar.gz` or `experimental.tar.gz` candidate and its SHA-256
sidecar. Built and tested on Ubuntu 24.04 x86-64, using the distribution's
system libraries; compatibility with older glibc distributions is not guaranteed.

```bash
sha256sum -c absoluta-0.1.0-linux-x86_64-standard.tar.gz.sha256
tar -xzf absoluta-0.1.0-linux-x86_64-standard.tar.gz
cd absoluta-0.1.0-linux-x86_64-standard
./absoluta --version
./absoluta examples/core/first_program.abs
```

Keep the full directory for documentation, examples, licenses and dependency notices.
No macOS package is provided yet.

## Instalação em português

- **Windows x86-64:** baixe a variante `standard-setup.exe` e o arquivo
  `.sha256` da mesma release (antes da publicação, use os artifacts do workflow
  privado). Compare o hash com `Get-FileHash` como acima. Execute normalmente,
  sem privilégios de administrador. O instalador permite escolher pasta e idioma.
  PATH do usuário é opcional (marcado por padrão); a opção .abs apenas registra
  Abrir com Bloco de Notas (marcado por padrão na instalação limpa), sem executar scripts nem trocar o programa padrão.
  O ícone transparente aparece no Explorer quando esse manipulador é selecionado.
- **VS Code:** os pacotes incluem `absoluta-language.vsix`. O instalador interativo
  oferece registrá-lo automaticamente quando encontra o VS Code estável em uma
  pasta padrão. Também é possível selecionar **Install from VSIX...** nas
  extensões do editor ou executar `code --install-extension absoluta-language.vsix`.
  Recarregue o editor se necessário. Não alteramos seu tema de ícones, e a extensão
  permanece instalada independentemente da desinstalação do compilador.
- Abra um novo terminal e execute `absoluta --version`. Crie `hello.abs`
  com `show "Hello, World!"` e execute `absoluta hello.abs`.
- A variante experimental permite arquivos e IA reais sob autorizações explícitas;
  não é sandbox. Nenhuma chave, modelo ou serviço de IA é instalado.
- Para atualizar ou trocar a variante, use a mesma pasta. Para mudar de pasta,
  desinstale primeiro. A desinstalação preserva arquivos próprios do usuário
  e não remove configurações/modelos pessoais deliberadamente.
- Os candidatos são **não assinados**; não ignore avisos de segurança.
  O ZIP portátil pode ser extraído sem instalar. Windows 10 ainda exige
  teste local; a CI usa Windows Server 2025.
- **Linux:** extraia o TAR.GZ x86-64 após conferir o hash; abra o terminal e
  execute `./absoluta --version`. Build validada em Ubuntu 24.04; versões
  antigas de glibc e outras arquiteturas não são garantidas.

A versão 0.1.0 é pré-alpha. Backend, servidor HTTP e APIs são trabalhos futuros.

## Third-party notices

Windows installers are built with [Inno Setup](https://jrsoftware.org/inno-setup)
by Jordan Russell and Martijn Laan; see its [license](https://jrsoftware.org/files/is/license.txt).
The installed package also preserves the original Rust runtime attribution and
the discovered crate notices in `third-party/`. Absoluta's own dual license
does not relicense third-party components.
