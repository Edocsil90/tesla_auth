# Security policy

## Reporting a vulnerability

Please do not open a public issue for a security problem. Report it privately
instead: [report a vulnerability](https://github.com/Edocsil90/tesla_auth/security/advisories/new).

Include the version (`tesla_auth --version`), your operating system and the
steps to reproduce the problem. **Never include real tokens**, authorization
codes or your Tesla password.

If the problem also exists in the original project,
[adriankumpf/tesla_auth](https://github.com/adriankumpf/tesla_auth), please say so.

## Supported versions

Only the [latest release](https://github.com/Edocsil90/tesla_auth/releases/latest)
gets security fixes.

Versions 0.16.0 to 0.16.2 write the tokens, encoded as base64, to the `--debug`
output on Windows. Update to 0.16.3 or later.

## If your tokens were exposed

Treat both tokens like a password. Delete the text or file that contains them,
then change your Tesla password and generate new tokens.

---

## Em português

Não abra uma issue pública para falhas de segurança.
[Reporte a falha em privado](https://github.com/Edocsil90/tesla_auth/security/advisories/new),
em português ou em inglês, e nunca inclua tokens verdadeiros. Só a versão mais
recente recebe correções.
