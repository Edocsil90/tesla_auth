# tesla_auth — versão revista

Gera os tokens da API da Tesla (access token e **refresh token**) através do login oficial da Tesla, numa janela no teu computador. O refresh token é o que se cola na integração [**Tesla Fleet Custom**](https://github.com/Edocsil90/tesla_fleet_custom) do Home Assistant.

Esta versão parte do projeto original de Adrian Kumpf (licença MIT) e acrescenta:

| Alteração | Porquê |
|---|---|
| Dependências de rede atualizadas (`rustls`, `rustls-webpki`, `webpki-roots`, `quinn-proto`, `tokio`) | Corrige 12 avisos de segurança da RustSec (TLS e certificados) presentes na versão 0.15.0 |
| Sessão privada por defeito | Os cookies do login Tesla deixam de ficar guardados no disco; quem usar o PC a seguir não abre a app já autenticado. `--keep-session` repõe o comportamento antigo |
| Tokens já não são escritos no terminal | Evita que fiquem no histórico da consola ou em logs. `--print` volta a escrevê-los |
| Só navega para `https:` (e `about:`/`data:`/`blob:`) | Bloqueia `http:`, `file:`, `javascript:` e esquemas que abrem outras apps |
| Botões **Copiar** na página dos tokens | Copiar sem ter de selecionar à mão |
| Tokens escondidos até carregares em **Mostrar** | Não ficam à vista num ecrã partilhado ou numa captura. **Copiar** funciona sem os mostrar |
| Domínio no título da janela | Confirma que estás em `auth.tesla.com` antes de escreveres a palavra-passe |
| Interface em português | Usa o idioma do sistema. `--lang en` ou `--lang pt` escolhem outro |
| Nada fica no disco (Windows) | A pasta `tesla_auth.exe.WebView2` deixa de ser criada ao lado do programa. Se tiveres uma de uma versão anterior, podes apagá-la com o programa fechado |
| Auditoria de segurança automática no CI | Avisa se aparecer uma vulnerabilidade nova nas dependências |

## Como usar (Windows)

1. Em **Releases** deste repositório, descarrega `tesla_auth-x86_64-pc-windows-msvc.zip` e extrai.
2. Executa `tesla_auth.exe` com duplo clique (no Windows 10/11 o WebView2 já vem instalado).
3. Faz login na página da Tesla (com o código de verificação, se tiveres).
4. Carrega em **Copiar** ao lado de **Refresh Token**.
5. No Home Assistant: Definições → Dispositivos e serviços → Adicionar integração → **Tesla Fleet Custom** → **tesla_auth (recomendado)** → cola o refresh token.

## Cuidados

- O refresh token dá acesso à tua conta Tesla: trata-o como uma palavra-passe e não o envies a ninguém.
- Mudar a palavra-passe da conta Tesla invalida o token.
- O modo `--debug` mostra mais informação; não partilhes a saída dele.

## Avisos que ficam (não corrigíveis aqui)

- `glib 0.18.5` (RUSTSEC-2024-0429, *unsound*) e `proc-macro-error` (*unmaintained*): só existem na versão para **Linux**, vêm da pilha GTK3 usada por `tao`/`wry` e só desaparecem quando esses projetos mudarem para GTK4. Não afetam o Windows nem o macOS.
