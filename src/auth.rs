use std::collections::HashMap;
use std::fmt;
use std::time::Duration;

use anyhow::anyhow;

use oauth2::basic::BasicClient;
use oauth2::reqwest;
use oauth2::url::Url;
use oauth2::{
    AccessToken, AuthType, AuthUrl, AuthorizationCode, ClientId, CsrfToken, ExtraTokenFields,
    PkceCodeChallenge, PkceCodeVerifier, RedirectUrl, RefreshToken, Scope, StandardTokenResponse,
    TokenResponse, TokenType, TokenUrl,
};
use oauth2::{EndpointNotSet, EndpointSet};

use crate::htime;

type ConfiguredClient =
    BasicClient<EndpointSet, EndpointNotSet, EndpointNotSet, EndpointNotSet, EndpointSet>;

const CLIENT_ID: &str = "ownerapi";
const AUTH_URL: &str = "https://auth.tesla.com/oauth2/v3/authorize";
const TOKEN_URL: &str = "https://auth.tesla.com/oauth2/v3/token";
const TOKEN_URL_CN: &str = "https://auth.tesla.cn/oauth2/v3/token";
const ISSUER_HOST_CN: &str = "auth.tesla.cn";
const REDIRECT_URL: &str = "tesla://auth/callback";
const SCOPES: &[&str] = &["openid", "email", "offline_access"];

/// Without a timeout an unresponsive endpoint would leave the window stuck
/// mid-flow forever.
const EXCHANGE_TIMEOUT: Duration = Duration::from_secs(30);

pub fn is_redirect_url(url: &Url) -> bool {
    // Compared by component: a prefix match would also accept
    // `tesla://auth/callback-anything`.
    let Ok(expected) = Url::parse(REDIRECT_URL) else {
        return false;
    };

    url.scheme() == expected.scheme()
        && url.host_str() == expected.host_str()
        && url.path().trim_end_matches('/') == expected.path()
}

#[derive(Debug)]
pub enum Outcome {
    Authorized(Tokens),
    Canceled,
}

#[derive(Debug, Clone)]
pub struct Tokens {
    pub access: AccessToken,
    pub refresh: RefreshToken,
    pub expires_in: htime::Duration,
}

impl fmt::Display for Tokens {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            r#"
--------------------------------- ACCESS TOKEN ---------------------------------

{}

--------------------------------- REFRESH TOKEN --------------------------------

{}

----------------------------------- VALID FOR ----------------------------------

{}
"#,
            self.access.secret(),
            self.refresh.secret(),
            self.expires_in
        )
    }
}

pub struct Client {
    authorize_url: Url,
    oauth_client: ConfiguredClient,
    token_url_cn: TokenUrl,
    pkce_verifier: PkceCodeVerifier,
    csrf_token: CsrfToken,
    timeout: Duration,
}

impl Client {
    pub fn new() -> Client {
        Self::with_endpoints(TOKEN_URL, TOKEN_URL_CN, EXCHANGE_TIMEOUT)
    }

    fn with_endpoints(token_url: &str, token_url_cn: &str, timeout: Duration) -> Client {
        let oauth_client = BasicClient::new(ClientId::new(CLIENT_ID.to_string()))
            .set_auth_type(AuthType::RequestBody)
            .set_redirect_uri(RedirectUrl::new(REDIRECT_URL.to_string()).expect("valid URL"))
            .set_auth_uri(AuthUrl::new(AUTH_URL.to_string()).expect("valid URL"))
            .set_token_uri(TokenUrl::new(token_url.to_string()).expect("valid URL"));

        let token_url_cn = TokenUrl::new(token_url_cn.to_string()).expect("valid URL");

        let (pkce_challenge, pkce_verifier) = PkceCodeChallenge::new_random_sha256();

        let (authorize_url, csrf_token) = oauth_client
            .authorize_url(CsrfToken::new_random)
            .add_scopes(SCOPES.iter().map(|scope| Scope::new(scope.to_string())))
            .set_pkce_challenge(pkce_challenge)
            .url();

        Client {
            authorize_url,
            oauth_client,
            token_url_cn,
            pkce_verifier,
            csrf_token,
            timeout,
        }
    }

    pub fn authorize_url(&self) -> &Url {
        &self.authorize_url
    }

    /// Exchanges the authorization code carried by the callback URL for a set
    /// of tokens.
    ///
    /// Consumes the client: both the PKCE verifier and the authorization code
    /// are single-use.
    pub fn authenticate(self, callback_url: &Url) -> anyhow::Result<Outcome> {
        let query: HashMap<_, _> = callback_url.query_pairs().collect();

        if query
            .get("error")
            .is_some_and(|error| error == "login_cancelled")
        {
            return Ok(Outcome::Canceled);
        }

        let (Some(code), Some(state), Some(issuer)) =
            (query.get("code"), query.get("state"), query.get("issuer"))
        else {
            return Err(anyhow!(
                "Callback URL is missing required query parameters (code, state or issuer)"
            ));
        };

        if state != self.csrf_token.secret() {
            return Err(anyhow!("CSRF state does not match!"));
        }

        let issuer = Url::parse(issuer).map_err(|e| anyhow!("Invalid issuer URL: {e}"))?;

        // Accounts registered in China are issued tokens by a separate endpoint.
        let oauth_client = if issuer.host_str() == Some(ISSUER_HOST_CN) {
            self.oauth_client.set_token_uri(self.token_url_cn)
        } else {
            self.oauth_client
        };

        let http_client = reqwest::blocking::ClientBuilder::new()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(self.timeout)
            .build()?;

        let sso_token: SsoToken = oauth_client
            .exchange_code(AuthorizationCode::new(code.to_string()))
            .set_pkce_verifier(self.pkce_verifier)
            .request(&http_client)?
            .try_into()?;

        Ok(Outcome::Authorized(Tokens {
            access: sso_token.access_token,
            refresh: sso_token.refresh_token,
            expires_in: sso_token.expires_in.into(),
        }))
    }
}

struct SsoToken {
    access_token: AccessToken,
    refresh_token: RefreshToken,
    expires_in: Duration,
}

impl<EF, TT> TryFrom<StandardTokenResponse<EF, TT>> for SsoToken
where
    EF: ExtraTokenFields,
    TT: TokenType,
{
    type Error = anyhow::Error;

    fn try_from(sso: StandardTokenResponse<EF, TT>) -> Result<Self, Self::Error> {
        let access_token = sso.access_token().clone();

        let refresh_token = sso
            .refresh_token()
            .cloned()
            .ok_or_else(|| anyhow!("refresh_token field missing"))?;

        let expires_in = sso
            .expires_in()
            .ok_or_else(|| anyhow!("expires_in field missing"))?;

        Ok(Self {
            access_token,
            refresh_token,
            expires_in,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::mpsc;
    use std::thread;

    use super::*;

    const GLOBAL: &str = "https://auth.tesla.com/oauth2/v3";
    const CHINA: &str = "https://auth.tesla.cn/oauth2/v3";
    const TOKENS: &str = r#"{"access_token":"the-access-token","refresh_token":"the-refresh-token","id_token":"x","expires_in":28800,"token_type":"Bearer"}"#;

    /// A token endpoint that answers every request the same way and hands over
    /// the requests it got. `None` keeps the caller waiting.
    struct Endpoint {
        url: String,
        requests: mpsc::Receiver<String>,
    }

    impl Endpoint {
        fn new(response: Option<String>) -> Endpoint {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let url = format!("http://{}/token", listener.local_addr().unwrap());
            let (sender, requests) = mpsc::channel();

            thread::spawn(move || {
                let mut waiting = Vec::new();
                for stream in listener.incoming() {
                    let mut stream = stream.unwrap();
                    let request = read_request(&mut stream);
                    if sender.send(request).is_err() {
                        return;
                    }
                    match &response {
                        Some(response) => stream.write_all(response.as_bytes()).unwrap(),
                        None => waiting.push(stream),
                    }
                }
            });

            Endpoint { url, requests }
        }

        fn json(status: &str, body: &str) -> Endpoint {
            Endpoint::new(Some(format!(
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\n\
                 Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )))
        }

        /// The form fields of the only request received.
        fn form(&self) -> HashMap<String, String> {
            let request = self.requests.try_recv().expect("a request");
            assert!(self.requests.try_recv().is_err(), "more than one request");
            let (_, body) = request.split_once("\r\n\r\n").unwrap();
            oauth2::url::form_urlencoded::parse(body.as_bytes())
                .into_owned()
                .collect()
        }

        fn is_unused(&self) -> bool {
            self.requests.try_recv().is_err()
        }
    }

    fn read_request(stream: &mut impl Read) -> String {
        let mut request = Vec::new();
        let mut buffer = [0; 4096];

        loop {
            let read = stream.read(&mut buffer).unwrap();
            request.extend_from_slice(&buffer[..read]);

            let text = String::from_utf8_lossy(&request);
            let complete = text.split_once("\r\n\r\n").is_some_and(|(head, body)| {
                let length = head
                    .lines()
                    .filter_map(|line| line.split_once(':'))
                    .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
                    .map_or(0, |(_, value)| value.trim().parse().unwrap());
                body.len() >= length
            });

            if complete || read == 0 {
                return text.into_owned();
            }
        }
    }

    fn client(global: &Endpoint, china: &Endpoint) -> Client {
        Client::with_endpoints(&global.url, &china.url, Duration::from_secs(10))
    }

    /// The callback Tesla would send for this client's login.
    fn callback(client: &Client, issuer: &str) -> Url {
        Url::parse_with_params(
            REDIRECT_URL,
            [
                ("code", "the-code"),
                ("state", client.csrf_token.secret()),
                ("issuer", issuer),
            ],
        )
        .unwrap()
    }

    fn login(global: &Endpoint, china: &Endpoint, issuer: &str) -> anyhow::Result<Outcome> {
        let client = client(global, china);
        let url = callback(&client, issuer);
        client.authenticate(&url)
    }

    #[test]
    fn exchanges_the_code_for_tokens() {
        let (global, china) = (Endpoint::json("200 OK", TOKENS), Endpoint::new(None));
        let client = client(&global, &china);
        let url = callback(&client, GLOBAL);
        let challenge = PkceCodeChallenge::from_code_verifier_sha256(&client.pkce_verifier);

        // The verifier that is sent must be the one the login was started with.
        assert!(
            client
                .authorize_url()
                .query_pairs()
                .any(|(name, value)| name == "code_challenge" && value == challenge.as_str())
        );
        let verifier = client.pkce_verifier.secret().clone();

        let Outcome::Authorized(tokens) = client.authenticate(&url).unwrap() else {
            panic!("not authorized");
        };
        assert_eq!(tokens.access.secret(), "the-access-token");
        assert_eq!(tokens.refresh.secret(), "the-refresh-token");
        assert_eq!(tokens.expires_in.to_string(), "8 hours");

        let form = global.form();
        assert_eq!(form["grant_type"], "authorization_code");
        assert_eq!(form["client_id"], CLIENT_ID);
        assert_eq!(form["code"], "the-code");
        assert_eq!(form["redirect_uri"], REDIRECT_URL);
        assert_eq!(form["code_verifier"], verifier);
        assert!(china.is_unused());
    }

    #[test]
    fn uses_the_chinese_endpoint_for_chinese_accounts_only() {
        let (global, china) = (Endpoint::new(None), Endpoint::json("200 OK", TOKENS));
        assert!(login(&global, &china, CHINA).is_ok());
        assert_eq!(china.form()["code"], "the-code");
        assert!(global.is_unused());

        // An issuer from the callback never decides where the code is sent.
        let (global, china) = (Endpoint::json("200 OK", TOKENS), Endpoint::new(None));
        assert!(login(&global, &china, "https://auth.tesla.cn.example.com/").is_ok());
        assert_eq!(global.form()["code"], "the-code");
        assert!(china.is_unused());
    }

    #[test]
    fn reports_failed_exchanges() {
        for (status, body) in [
            ("400 Bad Request", r#"{"error":"invalid_grant"}"#),
            ("503 Service Unavailable", "<html>down</html>"),
            ("200 OK", "not json"),
            (
                "200 OK",
                r#"{"access_token":"a","expires_in":1,"token_type":"Bearer"}"#,
            ),
            (
                "200 OK",
                r#"{"access_token":"a","refresh_token":"b","token_type":"Bearer"}"#,
            ),
        ] {
            let (global, china) = (Endpoint::json(status, body), Endpoint::new(None));
            assert!(login(&global, &china, GLOBAL).is_err(), "{status} {body}");
        }
    }

    #[test]
    fn does_not_follow_redirects() {
        let elsewhere = Endpoint::json("200 OK", TOKENS);
        let global = Endpoint::new(Some(format!(
            "HTTP/1.1 307 Temporary Redirect\r\nLocation: {}\r\n\
             Content-Length: 0\r\nConnection: close\r\n\r\n",
            elsewhere.url
        )));
        assert!(login(&global, &Endpoint::new(None), GLOBAL).is_err());
        assert!(elsewhere.is_unused());
    }

    #[test]
    fn gives_up_on_an_unresponsive_endpoint() {
        let silent = Endpoint::new(None);
        let client = Client::with_endpoints(&silent.url, &silent.url, Duration::from_millis(200));
        let url = callback(&client, GLOBAL);
        assert!(client.authenticate(&url).is_err());
        assert!(!silent.is_unused());
    }

    /// Since June 2026 Tesla's Owner API is reported to reject access tokens that
    /// were issued over HTTP/1.1. The first message of the TLS handshake lists
    /// what the client offers, in plain text.
    #[test]
    fn offers_http_2_and_tls_1_3() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("https://{}/token", listener.local_addr().unwrap());
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut header = [0; 5];
            stream.read_exact(&mut header).unwrap();
            let mut hello = vec![0; u16::from_be_bytes([header[3], header[4]]).into()];
            stream.read_exact(&mut hello).unwrap();
            hello
        });

        let client = Client::with_endpoints(&url, &url, Duration::from_secs(10));
        let callback = callback(&client, GLOBAL);
        assert!(client.authenticate(&callback).is_err());

        let hello = server.join().unwrap();
        let offers = |bytes: &[u8]| hello.windows(bytes.len()).any(|window| window == bytes);
        assert!(offers(b"\x02h2"), "HTTP/2");
        // The supported_versions extension, whose list starts with TLS 1.3.
        assert!(
            hello
                .windows(7)
                .any(|w| w[..2] == [0x00, 0x2b] && w[5..] == [0x03, 0x04]),
            "TLS 1.3"
        );
    }

    #[test]
    fn recognises_a_canceled_login() {
        let url = Url::parse(&format!("{REDIRECT_URL}?error=login_cancelled")).unwrap();
        assert!(matches!(
            Client::new().authenticate(&url),
            Ok(Outcome::Canceled)
        ));
    }

    #[test]
    fn rejects_an_incomplete_callback() {
        let url = Url::parse(&format!("{REDIRECT_URL}?code=a")).unwrap();
        assert!(Client::new().authenticate(&url).is_err());
    }

    #[test]
    fn recognises_only_the_registered_callback() {
        let is_redirect = |uri: &str| is_redirect_url(&Url::parse(uri).unwrap());

        assert!(is_redirect("tesla://auth/callback?code=a&state=b&issuer=c"));
        assert!(is_redirect("tesla://auth/callback/?code=a"));

        assert!(!is_redirect("tesla://auth/callback-other?code=a"));
        assert!(!is_redirect("tesla://auth.example.com/callback?code=a"));
        assert!(!is_redirect("https://auth.tesla.com/callback?code=a"));
    }

    #[test]
    fn rejects_a_callback_with_a_foreign_state() {
        let client = Client::new();
        let url = Url::parse(&format!(
            "{REDIRECT_URL}?code=a&state=forged&issuer=https%3A%2F%2Fauth.tesla.com%2Foauth2%2Fv3"
        ))
        .unwrap();
        let error = client.authenticate(&url).unwrap_err();
        assert!(error.to_string().contains("CSRF state"));
    }
}
