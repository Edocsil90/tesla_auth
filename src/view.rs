//! Standalone result pages.
//!
//! These replace the document in the webview once the SSO flow is done, so
//! nothing here has to coexist with — or work around — Tesla's own markup.

use crate::auth::Tokens;
use crate::i18n::Texts;

/// The result pages load nothing from anywhere, so nothing on them may reach
/// the network: a second line of defence behind [`escape`].
const CONTENT_SECURITY_POLICY: &str = "default-src 'none'; style-src 'unsafe-inline'; \
     script-src 'unsafe-inline'; base-uri 'none'; form-action 'none'";

const STYLESHEET: &str = "\
:root {
  color-scheme: light dark;
  --bg: #f3f4f6;
  --card: #ffffff;
  --fg: #111827;
  --muted: #6b7280;
  --border: #d1d5db;
  --danger: #b91c1c;
  --success: #15803d;
}
@media (prefers-color-scheme: dark) {
  :root {
    --bg: #0b0d10;
    --card: #16191e;
    --fg: #e5e7eb;
    --muted: #9ca3af;
    --border: #374151;
    --danger: #f87171;
    --success: #4ade80;
  }
}
*, *::before, *::after { box-sizing: border-box; }
body {
  margin: 0;
  min-height: 100vh;
  display: flex;
  padding: 24px;
  background: var(--bg);
  color: var(--fg);
  font: 16px/1.5 -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif;
}
main {
  /* `margin: auto` rather than `align-items: center`, which clips the top of
     the card once the content outgrows the viewport. */
  margin: auto;
  width: min(900px, 100%);
  display: flex;
  flex-direction: column;
  gap: 16px;
  padding: 28px;
  border-radius: 16px;
  background: var(--card);
  box-shadow: 0 16px 48px rgba(0, 0, 0, 0.12);
}
h1 { margin: 0; text-align: center; font-size: 30px; line-height: 1.2; }
h2 { margin: 0; font-size: 15px; font-weight: 600; letter-spacing: 0.04em; text-transform: uppercase; color: var(--muted); }
p { margin: 0; text-align: center; }
p.muted { color: var(--muted); }
p.danger { color: var(--danger); }
p.success { color: var(--success); font-size: 14px; }
.label { display: flex; align-items: center; justify-content: space-between; gap: 12px; }
button {
  padding: 6px 14px;
  color: inherit;
  background: var(--bg);
  border: 1px solid var(--border);
  border-radius: 999px;
  font-size: 13px;
  font-weight: 600;
  cursor: pointer;
}
button:hover { border-color: var(--muted); }
textarea {
  width: 100%;
  height: 12em;
  resize: vertical;
  padding: 12px;
  color: inherit;
  background: var(--bg);
  border: 1px solid var(--border);
  border-radius: 12px;
  font: 13px/1.4 ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
}
textarea.masked { height: 4em; overflow: hidden; resize: none; -webkit-text-security: disc; }
.buttons { display: flex; gap: 8px; }
";

/// Shown while the authorization code is being exchanged.
pub fn progress(texts: &Texts) -> String {
    page(
        texts,
        &format!(
            "<h1>{}</h1><p class=\"muted\">{}</p>",
            texts.generating, texts.exchanging
        ),
    )
}

/// Copies a token without the user having to select it by hand. `execCommand`
/// rather than the async clipboard API, which needs a secure context the
/// `load_html` page does not have on every platform.
///
/// Copying a masked field may yield the dots instead of the text, so the mask is
/// off while copying. Nothing is painted in between. If copying fails the token
/// stays visible, for the user to copy it by hand.
///
/// Expects the button texts in `TEXT`.
const SCRIPT: &str = "\
function setMasked(id, masked) {
  document.getElementById(id).classList.toggle('masked', masked);
  document.getElementById(id + '-toggle').textContent = masked ? TEXT.show : TEXT.hide;
}
function toggleToken(id) {
  setMasked(id, !document.getElementById(id).classList.contains('masked'));
}
function selectToken(field) {
  if (!field.classList.contains('masked')) field.select();
}
function copyToken(id, button) {
  var field = document.getElementById(id);
  var masked = field.classList.contains('masked');
  setMasked(id, false);
  field.focus();
  field.select();
  var copied = false;
  try { copied = document.execCommand('copy'); } catch (e) {}
  if (copied) {
    field.setSelectionRange(0, 0);
    setMasked(id, masked);
  }
  button.textContent = copied ? TEXT.copied : TEXT.pressCtrlC;
  setTimeout(function () { button.textContent = TEXT.copy; }, 2000);
}
";

pub fn tokens(texts: &Texts, tokens: &Tokens) -> String {
    let Texts {
        show,
        hide,
        copy,
        copied,
        press_ctrl_c,
        ..
    } = texts;

    page(
        texts,
        &format!(
            "<h1>{title}</h1>\
             {access}\
             {refresh}\
             <p class=\"success\">{valid_for} {expires_in}</p>\
             <p class=\"muted\">{warning}</p>\
             <script>var TEXT = {{ show: '{show}', hide: '{hide}', copy: '{copy}', \
             copied: '{copied}', pressCtrlC: '{press_ctrl_c}' }};\n{SCRIPT}</script>",
            title = texts.tokens,
            access = token_field(texts, "access", "Access Token", tokens.access.secret()),
            refresh = token_field(texts, "refresh", "Refresh Token", tokens.refresh.secret()),
            valid_for = texts.valid_for,
            expires_in = escape(&tokens.expires_in.in_words(&texts.duration)),
            warning = texts.warning,
        ),
    )
}

/// Hidden until asked for, so that a shared screen or a screenshot does not give
/// the token away. The labels are not translated: the apps that ask for a token
/// use the same names.
fn token_field(texts: &Texts, id: &str, label: &str, token: &str) -> String {
    format!(
        "<div class=\"label\"><h2>{label}</h2><div class=\"buttons\">\
         <button type=\"button\" id=\"{id}-toggle\" onclick=\"toggleToken('{id}')\">{show}</button>\
         <button type=\"button\" onclick=\"copyToken('{id}', this)\">{copy}</button></div></div>\
         <textarea id=\"{id}\" class=\"masked\" aria-label=\"{label}\" readonly \
         onclick=\"selectToken(this)\">{token}</textarea>",
        show = texts.show,
        copy = texts.copy,
        token = escape(token),
    )
}

pub fn error(texts: &Texts, error: &anyhow::Error) -> String {
    page(
        texts,
        &format!(
            "<h1>{}</h1><p class=\"danger\">{}</p><p class=\"muted\">{}</p>",
            texts.error,
            escape(&error.to_string()),
            texts.try_again,
        ),
    )
}

fn page(texts: &Texts, body: &str) -> String {
    format!(
        "<!DOCTYPE html>\
         <html lang=\"{lang}\">\
         <head>\
         <meta charset=\"utf-8\">\
         <meta http-equiv=\"Content-Security-Policy\" content=\"{CONTENT_SECURITY_POLICY}\">\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
         <title>Tesla Auth</title>\
         <style>{STYLESHEET}</style>\
         </head>\
         <body><main>{body}</main></body>\
         </html>",
        lang = texts.code,
    )
}

/// Error messages can echo back attacker-controlled query parameters, so every
/// interpolated value goes through here.
fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());

    for c in text.chars() {
        match c {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            _ => escaped.push(c),
        }
    }

    escaped
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n;

    /// The texts go into the pages as they are.
    #[test]
    fn texts_need_no_escaping() {
        for texts in [&i18n::ENGLISH, &i18n::PORTUGUESE] {
            for text in [
                texts.generating,
                texts.exchanging,
                texts.tokens,
                texts.show,
                texts.hide,
                texts.copy,
                texts.copied,
                texts.press_ctrl_c,
                texts.valid_for,
                texts.warning,
                texts.error,
                texts.try_again,
            ] {
                assert_eq!(escape(text), text);
                assert!(!text.contains('\\'), "{text}");
            }
        }
    }

    #[test]
    fn escapes_html_metacharacters() {
        assert_eq!(escape("a&b"), "a&amp;b");
        assert_eq!(
            escape("</textarea><script>alert('x')</script>"),
            "&lt;/textarea&gt;&lt;script&gt;alert(&#39;x&#39;)&lt;/script&gt;"
        );
        assert_eq!(escape("plain text"), "plain text");
    }
}
