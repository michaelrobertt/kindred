# Cadeia de suprimentos e verificação de releases — KINDRED

> **Regra deste documento:** só aparece como verificável o que qualquer pessoa consegue conferir sem confiar no autor. O que depende de configuração ainda não feita aparece como **NÃO CONFIGURADO**.

O KINDRED guarda senhas da Riot. Por isso, a pergunta "este `.exe` é mesmo o código deste repositório?" precisa ter uma resposta que não seja "confie em mim".

## 1. O que cada release traz

| Arquivo | O que prova | Estado |
|---|---|---|
| `SHA256SUMS.txt` | Que o arquivo baixado é o mesmo que foi publicado | **ATIVO** |
| Atestado de proveniência (SLSA, Sigstore) | Que o arquivo foi gerado pelo workflow `release.yml` deste repositório, a partir de um commit específico, em um runner do GitHub | **ATIVO** a partir da próxima tag |
| `KINDRED-<versão>-desktop.cdx.json` | Lista (SBOM CycloneDX 1.5) de todas as crates Rust ligadas ao `riftvault-desktop.exe`, com versão, licença e hash do `Cargo.lock` | **ATIVO** a partir da próxima tag |
| `KINDRED-<versão>-cli.cdx.json` | O mesmo para o `riftvault.exe` (CLI) | **ATIVO** a partir da próxima tag |
| Atestado do SBOM | Que o SBOM acima pertence a estes binários, assinado pelo mesmo workflow | **ATIVO** a partir da próxima tag |
| Assinatura Authenticode | Que o Windows reconhece o editor, e o SmartScreen acumula reputação | **NÃO CONFIGURADO** (ver §4) |

O SBOM é gerado a partir dos `Cargo.lock` versionados, para o alvo `x86_64-pc-windows-msvc`, sem dependências só de build. O `package-lock.json` só contém o Tauri CLI, uma ferramenta de build que não vai no instalador, então não entra no SBOM.

## 2. Como conferir um download

Com o [GitHub CLI](https://cli.github.com/) instalado:

```powershell
# 1. O arquivo foi gerado por este repositório, por este workflow?
gh attestation verify .\KINDRED-Setup-<versão>.exe -R michaelrobertt/kindred

# 2. O SBOM publicado é o atestado para este arquivo?
gh attestation verify .\KINDRED-Setup-<versão>.exe -R michaelrobertt/kindred `
  --predicate-type https://cyclonedx.org/bom

# 3. O hash bate com o publicado?
Get-FileHash .\KINDRED-Setup-<versão>.exe -Algorithm SHA256
Get-Content .\SHA256SUMS.txt
```

O primeiro comando mostra o commit e o workflow de origem. Se ele falhar, **não execute o arquivo**. As releases 0.1.0 a 0.3.0 foram publicadas antes dos atestados e só podem ser conferidas pelo hash.

Para procurar vulnerabilidades conhecidas no SBOM, use uma ferramenta independente, por exemplo `osv-scanner scan --sbom KINDRED-<versão>-desktop.cdx.json` ou `grype sbom:KINDRED-<versão>-desktop.cdx.json`.

## 3. Como o workflow de release é protegido

- **Actions fixadas por commit (SHA)**, não por tag. Uma tag pode ser movida por quem controla o repositório da action; um SHA não.
- **Permissões mínimas por job.** O build só lê o código e escreve atestados; só o job de publicação pode criar a release, e ele não compila nada.
- **Sem cache de build na release**, para que nada restaurado de outro branch entre no binário publicado.
- **`persist-credentials: false`** no checkout: o token do GitHub não fica no disco durante o build.
- **Hashes conferidos de novo** no job de publicação, antes do upload.
- A tag precisa bater com a versão do `Cargo.toml`, ou o workflow para.

## 4. Assinatura de código (Authenticode)

### Situação em dezembro de 2026

| Caminho | Custo | Disponível para este projeto? |
|---|---|---|
| [SignPath Foundation](https://signpath.org/terms) | Grátis para open source | **Provável, depende de aprovação.** Exige licença OSI (MIT atende), build automatizado (já existe), MFA no GitHub, aprovação manual de cada release e uma página "Code signing policy". A regra "No hacking tools" e a automação de cliente precisam ser explicadas na inscrição. |
| Azure Artifact Signing (antigo Trusted Signing) | ~US$ 10/mês | **Não.** Em [abril de 2025](https://learn.microsoft.com/en-us/answers/questions/2243504/trusted-signing-for-other-countries) só aceitava organizações dos EUA e Canadá com 3 anos de histórico, e o cadastro de pessoas físicas estava pausado. |
| Certificado OV/EV comprado | US$ 100–400/ano | Sim, mas desde junho de 2023 a chave fica em token físico ou HSM na nuvem, então assinar no CI depende do serviço do emissor. |

**Recomendação:** pedir a SignPath Foundation. Enquanto isso, os atestados acima já dão uma prova de origem que qualquer pessoa confere, coisa que a assinatura Authenticode sozinha não dá.

### Como ligar

O workflow já tem os dois caminhos e fica sem assinatura enquanto nenhum estiver configurado.

**SignPath (CI):** em *Settings → Secrets and variables → Actions* do repositório, crie:

- variáveis `SIGNPATH_ORGANIZATION_ID`, `SIGNPATH_PROJECT_SLUG`, `SIGNPATH_SIGNING_POLICY_SLUG`;
- secret `SIGNPATH_API_TOKEN`.

No projeto da SignPath, a *artifact configuration* deve assinar `KINDRED-Setup-*.exe` e, dentro de `KINDRED-*-portable.zip`, `riftvault-desktop.exe` e `riftvault.exe`. O workflow troca os arquivos pelos assinados, refaz o `SHA256SUMS.txt`, exige assinatura válida com carimbo de tempo e só então gera os atestados. Limite conhecido: o `.exe` do app que vai **dentro** do instalador NSIS continua sem assinatura nesse caminho; o instalador e o ZIP ficam assinados.

**Certificado próprio (local ou CI):**

```powershell
# Certificado no repositório do Windows (token físico ou cliente de HSM):
$env:KINDRED_SIGN_CERT_THUMBPRINT = "<SHA-1 de 40 caracteres>"
# ou um .pfx (em geral só certificados de teste são exportáveis hoje):
$env:KINDRED_SIGN_PFX_PATH = "C:\caminho\cert.pfx"; $env:KINDRED_SIGN_PFX_PASSWORD = "..."

.\scripts\build-release.ps1 -Sign -WithSbom
.\scripts\verify-release.ps1 -DistPath .\dist -RequireInstaller -RequireSignature
```

Com `-Sign`, o Tauri assina o `riftvault-desktop.exe`, o desinstalador e o instalador por meio de `scripts/sign-file.ps1`, e o script assina o `riftvault.exe`. Tudo usa SHA-256 com carimbo de tempo RFC 3161, para a assinatura continuar válida depois que o certificado vencer. Qualquer falha interrompe o build. No CI, os secrets `KINDRED_SIGN_PFX_BASE64` e `KINDRED_SIGN_PFX_PASSWORD` fazem o mesmo.

**Ainda não testado de ponta a ponta:** nenhum certificado estava disponível quando este caminho foi escrito. O primeiro build assinado deve ser conferido com `verify-release.ps1 -RequireSignature` e com *Propriedades → Assinaturas digitais* no Windows.

## 5. Política de assinatura de código

Esta seção existe para atender aos requisitos da SignPath Foundation e passa a valer quando a assinatura for ativada.

- **Projeto:** KINDRED, licença MIT, código em `github.com/michaelrobertt/kindred`.
- **Autor, revisor e aprovador:** nappy (`michaelrobertt`). Toda release assinada é aprovada manualmente.
- **O que é assinado:** apenas binários gerados pelo workflow `release.yml` deste repositório a partir de uma tag `v*`. Builds locais nunca são enviados para assinatura pela SignPath.
- **Privacidade:** o KINDRED não envia dados da conta para servidor nenhum. A única chamada de rede própria é a checagem de versão no GitHub Releases, feita quando você abre **Sobre** ou clica em **Verificar agora**. Ver [PRIVACY.md](../PRIVACY.md).
- **Atribuição (quando ativo):** "Free code signing provided by [SignPath.io](https://about.signpath.io/), certificate by [SignPath Foundation](https://signpath.org/)."
