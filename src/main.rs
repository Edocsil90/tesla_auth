// Double-clicking the .exe must not open an empty console window next to the
// login window. Started from a terminal, it attaches to that terminal instead
// (see `attach_parent_console`), so --help, --version and --print still work.
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::thread;

use log::LevelFilter;
use oauth2::url::Url;
use simple_logger::SimpleLogger;

use muda::{Menu, PredefinedMenuItem, Submenu};
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
use tao::platform::unix::WindowExtUnix;
#[cfg(target_os = "windows")]
use tao::platform::windows::WindowExtWindows;
use tao::{
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopClosed, EventLoopProxy},
    window::{Window, WindowBuilder},
};
use wry::{PageLoadEvent, PermissionKind, PermissionResponse, WebView, WebViewBuilder};

use i18n::{MenuTexts, Texts};

mod auth;
mod htime;
mod i18n;
#[cfg(any(windows, test))]
#[cfg_attr(not(windows), allow(dead_code))]
mod profile;
mod view;

const APP_NAME: &str = "Tesla Auth";

#[derive(Debug)]
enum UserEvent {
    /// The SSO flow reached the callback URL.
    Redirect(Url),
    Tokens(auth::Tokens),
    Failure(anyhow::Error),
    LoginCanceled,
    /// The webview now shows the page at this address.
    PageShown(String),
}

#[derive(argh::FromArgs, Debug)]
/// Tesla API tokens generator
struct Args {
    /// print debug output
    #[argh(switch, short = 'd')]
    debug: bool,

    /// clear browsing data at startup (only matters with --keep-session)
    #[argh(switch, short = 'c')]
    clear_browsing_data: bool,

    /// reuse the browser session of earlier runs; by default every run starts
    /// in a private session that is thrown away when the window closes
    #[argh(switch, short = 'k')]
    keep_session: bool,

    /// also print the tokens to the terminal; off by default so they do not
    /// end up in terminal scrollback or captured logs
    #[argh(switch, short = 'p')]
    print: bool,

    /// language of the window, en or pt; by default that of the system
    #[argh(option, short = 'l')]
    lang: Option<i18n::Language>,

    /// print the version and exit
    #[argh(switch, short = 'v')]
    version: bool,
}

fn main() -> anyhow::Result<()> {
    #[cfg(windows)]
    attach_parent_console();

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    disable_dmabuf_renderer();

    let args: Args = argh::from_env();

    if args.version {
        println!("{} {}", env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION"));
        return Ok(());
    }

    init_logger(args.debug)?;

    let texts = args.lang.unwrap_or_else(i18n::Language::of_system).texts();

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();

    let auth_client = auth::Client::new();

    let window = WindowBuilder::new()
        .with_title(APP_NAME)
        .with_window_icon(window_icon())
        .with_resizable(true)
        .build(&event_loop)?;

    // Kept alive for as long as the window: dropping it would tear down the
    // native menus it installed.
    let _menu_bar = build_menu_bar(&window, &texts.menu)?;

    // Only WebView2 writes to disk in a private session. If the folder cannot be
    // created it falls back to its default one.
    #[cfg(windows)]
    let mut private_profile = if args.keep_session {
        None
    } else {
        profile::PrivateProfile::new()
            .inspect_err(|e| log::warn!("Failed to create a private browser folder: {e}"))
            .ok()
    };
    #[cfg(windows)]
    let mut web_context = wry::WebContext::new(
        private_profile
            .as_ref()
            .map(profile::PrivateProfile::data_directory),
    );
    #[cfg(windows)]
    let builder = WebViewBuilder::new_with_web_context(&mut web_context);
    #[cfg(not(windows))]
    let builder = WebViewBuilder::new();

    let nav_proxy = event_loop.create_proxy();
    let page_proxy = event_loop.create_proxy();
    let webview = build_webview(
        builder,
        &window,
        args.debug,
        !args.keep_session,
        move |uri| handle_navigation(&nav_proxy, uri),
        move |uri| {
            let _ = page_proxy.send_event(UserEvent::PageShown(uri));
        },
    )?;

    // Must happen before the first navigation, otherwise the stale session
    // cookies we are supposed to drop are sent along with it.
    if args.clear_browsing_data {
        webview.clear_all_browsing_data()?;
    }

    webview.load_url(auth_client.authorize_url().as_str())?;

    // Dropped when the app closes, which makes the browser let go of its files.
    let mut webview = Some(webview);

    // Taken by the first callback: `authenticate` consumes the client.
    let mut auth_client = Some(auth_client);
    let event_proxy = event_loop.create_proxy();
    let print_tokens = args.print;

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        let page = match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                *control_flow = ControlFlow::Exit;
                return;
            }

            Event::UserEvent(UserEvent::Redirect(url)) => {
                if let Some(client) = auth_client.take() {
                    spawn_token_exchange(client, event_proxy.clone(), url, print_tokens);
                }
                view::progress(texts)
            }

            Event::UserEvent(UserEvent::Tokens(tokens)) => {
                if print_tokens {
                    println!("{tokens}");
                }
                view::tokens(texts, &tokens)
            }

            Event::UserEvent(UserEvent::Failure(error)) => {
                log::error!("{error}");
                view::error(texts, &error)
            }

            Event::UserEvent(UserEvent::LoginCanceled) => {
                log::warn!("Login canceled");
                *control_flow = ControlFlow::Exit;
                return;
            }

            Event::LoopDestroyed => {
                window.set_visible(false);
                webview.take();
                #[cfg(windows)]
                if let Some(profile) = private_profile.take() {
                    profile.remove();
                }
                return;
            }

            Event::UserEvent(UserEvent::PageShown(uri)) => {
                window.set_title(&window_title(texts, &uri));
                return;
            }

            _ => return,
        };

        if let Some(webview) = &webview
            && let Err(e) = webview.load_html(&page)
        {
            log::error!("Failed to render page: {e}");
        }
    });
}

/// With the GUI subsystem a run from cmd/PowerShell has no console of its own;
/// borrow the parent's so `println!` output is visible there. Fails silently
/// when started by double-click (there is no parent console), which is the
/// point.
#[cfg(windows)]
fn attach_parent_console() {
    const ATTACH_PARENT_PROCESS: u32 = u32::MAX;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn AttachConsole(process_id: u32) -> i32;
    }

    // SAFETY: AttachConsole takes a plain integer and only changes which console
    // this process uses; a failure is reported through the return value.
    unsafe {
        AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

/// Opts out of WebKitGTK's DMA-BUF renderer.
///
/// It fails to allocate buffers on a number of drivers — the NVIDIA proprietary
/// one above all — which shows up as `Failed to create GBM buffer`, a blank
/// window, or a window that vanishes as soon as it opens. A login form has
/// nothing to gain from GPU compositing, so take the safe path by default;
/// `WEBKIT_DISABLE_DMABUF_RENDERER=0` puts it back.
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn disable_dmabuf_renderer() {
    const VAR: &str = "WEBKIT_DISABLE_DMABUF_RENDERER";

    if std::env::var_os(VAR).is_none() {
        // SAFETY: called as the first statement of `main`, so the process is
        // still single-threaded. It must also stay ahead of the event loop,
        // which brings up GTK and with it threads that read the environment.
        unsafe { std::env::set_var(VAR, "1") };
    }
}

/// Title bar / taskbar icon: 64×64 RGBA generated from `assets/icon-1024.png`.
fn window_icon() -> Option<tao::window::Icon> {
    const RGBA: &[u8] = include_bytes!("../assets/icon-64.rgba");
    tao::window::Icon::from_rgba(RGBA.to_vec(), 64, 64).ok()
}

fn init_logger(debug: bool) -> anyhow::Result<()> {
    let level_filter = if debug {
        LevelFilter::Debug
    } else {
        LevelFilter::Warn
    };

    SimpleLogger::new()
        .with_level(LevelFilter::Off)
        .with_module_level("reqwest", level_filter)
        .with_module_level("tesla_auth", level_filter)
        .init()?;

    Ok(())
}

fn build_menu_bar(window: &Window, texts: &MenuTexts) -> anyhow::Result<Menu> {
    let menu_bar = Menu::new();

    #[cfg(target_os = "macos")]
    let app_menu = Submenu::with_items(
        "App",
        true,
        &[
            &PredefinedMenuItem::about(texts.about, None),
            &PredefinedMenuItem::separator(),
            &PredefinedMenuItem::hide(texts.hide),
            &PredefinedMenuItem::hide_others(texts.hide_others),
            &PredefinedMenuItem::show_all(texts.show_all),
            &PredefinedMenuItem::separator(),
            &PredefinedMenuItem::quit(texts.quit),
        ],
    )?;

    let edit_menu = Submenu::with_items(
        texts.edit,
        true,
        &[
            #[cfg(target_os = "macos")]
            &PredefinedMenuItem::undo(texts.undo),
            #[cfg(target_os = "macos")]
            &PredefinedMenuItem::redo(texts.redo),
            &PredefinedMenuItem::separator(),
            &PredefinedMenuItem::cut(texts.cut),
            &PredefinedMenuItem::copy(texts.copy),
            &PredefinedMenuItem::paste(texts.paste),
            &PredefinedMenuItem::select_all(texts.select_all),
        ],
    )?;

    // The predicates mirror muda's platform support: `fullscreen` exists on
    // macOS only, `minimize` everywhere but the GTK backend.
    #[cfg(target_os = "macos")]
    let view_menu = Submenu::with_items(
        texts.view,
        true,
        &[&PredefinedMenuItem::fullscreen(texts.fullscreen)],
    )?;

    #[cfg(any(target_os = "windows", target_os = "macos"))]
    let window_menu = Submenu::with_items(
        texts.window,
        true,
        &[&PredefinedMenuItem::minimize(texts.minimize)],
    )?;

    menu_bar.append_items(&[
        #[cfg(target_os = "macos")]
        &app_menu,
        &edit_menu,
        #[cfg(target_os = "macos")]
        &view_menu,
        #[cfg(any(target_os = "windows", target_os = "macos"))]
        &window_menu,
    ])?;

    #[cfg(target_os = "windows")]
    unsafe {
        menu_bar.init_for_hwnd(window.hwnd() as _)?;
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    menu_bar.init_for_gtk_window(window.gtk_window(), window.default_vbox())?;
    #[cfg(target_os = "macos")]
    {
        // The menu bar belongs to the application rather than to any window.
        let _ = window;
        menu_bar.init_for_nsapp();
    }

    Ok(menu_bar)
}

fn build_webview(
    builder: WebViewBuilder,
    window: &Window,
    devtools: bool,
    incognito: bool,
    navigation_handler: impl Fn(String) -> bool + 'static,
    page_shown_handler: impl Fn(String) + 'static,
) -> anyhow::Result<WebView> {
    // Incognito keeps Tesla's session cookies off the disk: nobody who later uses
    // this machine can reopen the app and land in an already signed-in session.
    let builder = builder
        .with_navigation_handler(navigation_handler)
        // `Started` means committed on every platform: the page has replaced the
        // previous one. A navigation that is merely pending is not reported, so
        // a page cannot borrow the name of one it is about to load.
        .with_on_page_load_handler(move |event, uri| {
            if matches!(event, PageLoadEvent::Started) {
                page_shown_handler(uri);
            }
        })
        // Off, because it would let every page of the login flow read the
        // clipboard without asking — a password manager may just have put a
        // password there. Ctrl+V and the Copy buttons work without it.
        .with_clipboard(false)
        // By default wry saves any file a page offers, without asking.
        .with_download_started_handler(|_, _| false)
        .with_permission_handler(permission_policy)
        .with_incognito(incognito)
        .with_devtools(devtools);

    #[cfg(any(target_os = "windows", target_os = "macos"))]
    let webview = builder.build(window)?;

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let webview = {
        use wry::WebViewBuilderExtUnix;
        let vbox = window
            .default_vbox()
            .ok_or_else(|| anyhow::anyhow!("Window has no GTK container"))?;
        builder.build_gtk(vbox)?
    };

    Ok(webview)
}

/// Logging in needs neither camera nor microphone, and without a handler wry
/// grants both on macOS without asking. Everything else keeps the platform
/// default, as captchas may depend on it.
fn permission_policy(kind: PermissionKind) -> PermissionResponse {
    match kind {
        PermissionKind::Camera | PermissionKind::Microphone => PermissionResponse::Deny,
        _ => PermissionResponse::Default,
    }
}

/// Decides whether the webview may follow a navigation.
///
/// The callback URL uses a `tesla://` scheme that nothing on the system handles,
/// so following it would at best fail and at worst hand the authorization code
/// to whichever application happens to claim the scheme. Cancel it and take over
/// the window instead.
///
/// Everything else is allowed through, a URI we cannot parse included: the
/// handler also sees subframe navigations, so cancelling one risks taking an
/// embedded captcha down with it, and a URI that fails to parse is by
/// definition not the callback.
fn handle_navigation(event_proxy: &EventLoopProxy<UserEvent>, uri: String) -> bool {
    let Ok(url) = Url::parse(&uri) else {
        log::debug!("Navigating to a URL we could not parse ...");
        return true;
    };

    if auth::is_redirect_url(&url) {
        let _ = event_proxy.send_event(UserEvent::Redirect(url));
        return false;
    }

    if !is_allowed_scheme(&url) {
        // Plain http, file:, javascript: and custom schemes have no business in
        // a login flow; following them could leak data or launch other apps.
        log::warn!("Blocked navigation to a {}: URL", url.scheme());
        return false;
    }

    log::debug!("Navigating to {} ...", loggable(&url));
    true
}

/// The part of a URL that is safe to write to the debug log.
///
/// Query and fragment carry the CSRF state. Only `https:` URLs keep their path:
/// `data:` URLs hold a whole document there, and on Windows WebView2 reports
/// `load_html` as a navigation to `data:text/html;…;base64,<page>` — which, for
/// the result page, contains the tokens.
fn loggable(url: &Url) -> String {
    match url.host_str() {
        Some(host) if url.scheme() == "https" => format!("https://{host}{}", url.path()),
        _ => format!("{}:<redacted>", url.scheme()),
    }
}

/// The window has no address bar, so the title says whose page is asking for the
/// password. The warning comes before the domain: a long title is cut off at the
/// end, and `auth.tesla.com.example.org` must not end up looking like Tesla's.
fn window_title(texts: &Texts, uri: &str) -> String {
    let url = Url::parse(uri).ok();

    match url.as_ref().and_then(Url::host_str) {
        Some(host) if is_tesla_host(host) => format!("{host} — {APP_NAME}"),
        Some(host) => format!("⚠ {}: {host} — {APP_NAME}", texts.not_tesla),
        // Our own pages.
        None => APP_NAME.to_string(),
    }
}

fn is_tesla_host(host: &str) -> bool {
    ["tesla.com", "tesla.cn"].iter().any(|domain| {
        host.strip_suffix(domain)
            .is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
    })
}

/// Schemes the login flow (Tesla's pages and the embedded captchas) needs.
fn is_allowed_scheme(url: &Url) -> bool {
    matches!(url.scheme(), "https" | "about" | "data" | "blob")
}

/// Exchanges the authorization code on a background thread; the request blocks
/// and would otherwise freeze the event loop.
fn spawn_token_exchange(
    client: auth::Client,
    event_proxy: EventLoopProxy<UserEvent>,
    callback_url: Url,
    print_tokens: bool,
) {
    thread::spawn(move || {
        let event = match client.authenticate(&callback_url) {
            Ok(auth::Outcome::Authorized(tokens)) => UserEvent::Tokens(tokens),
            Ok(auth::Outcome::Canceled) => UserEvent::LoginCanceled,
            Err(error) => UserEvent::Failure(error),
        };

        // The window may have been closed while the exchange was in flight. Only
        // --print allows tokens on the terminal; without it they are dropped, and
        // running the login again gets new ones.
        if let Err(EventLoopClosed(event)) = event_proxy.send_event(event) {
            match event {
                UserEvent::Tokens(tokens) if print_tokens => println!("{tokens}"),
                UserEvent::Tokens(_) => {
                    log::warn!("Window closed before the tokens could be shown; please run again")
                }
                UserEvent::Failure(error) => log::error!("{error}"),
                _ => (),
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn denies_only_camera_and_microphone() {
        for kind in [PermissionKind::Camera, PermissionKind::Microphone] {
            assert_eq!(permission_policy(kind), PermissionResponse::Deny);
        }
        assert_eq!(
            permission_policy(PermissionKind::Autoplay),
            PermissionResponse::Default
        );
    }

    #[test]
    fn title_names_the_page_that_is_shown() {
        assert_eq!(
            window_title(
                &i18n::ENGLISH,
                "https://auth.tesla.com/oauth2/v3/authorize?state=abc"
            ),
            "auth.tesla.com — Tesla Auth"
        );
        assert_eq!(
            window_title(&i18n::ENGLISH, "https://auth.tesla.cn/oauth2/v3/authorize"),
            "auth.tesla.cn — Tesla Auth"
        );
        assert_eq!(window_title(&i18n::ENGLISH, "about:blank"), "Tesla Auth");
        assert_eq!(
            window_title(&i18n::ENGLISH, "data:text/html;base64,c2VjcmV0"),
            "Tesla Auth"
        );
        assert_eq!(window_title(&i18n::ENGLISH, ""), "Tesla Auth");
    }

    #[test]
    fn title_flags_lookalikes() {
        for uri in [
            "https://example.com/",
            "https://auth.tesla.com.example.com/",
            "https://auth-tesla.com/",
            "https://faketesla.com/",
            "https://auth.tesla.com@example.com/",
            // Cyrillic "е"
            "https://auth.t\u{435}sla.com/",
        ] {
            assert!(
                window_title(&i18n::ENGLISH, uri).starts_with("⚠ Not a Tesla page: "),
                "{uri}"
            );
        }
    }

    #[test]
    fn title_follows_the_language() {
        assert_eq!(
            window_title(&i18n::PORTUGUESE, "https://example.com/"),
            "⚠ Esta página não é da Tesla: example.com — Tesla Auth"
        );
    }

    #[test]
    fn debug_log_never_contains_document_contents() {
        let log = |uri: &str| loggable(&Url::parse(uri).unwrap());

        // What WebView2 reports for `load_html` on Windows.
        let page = "data:text/html;charset=utf-8;base64,PHRleHRhcmVhPnNlY3JldDwvdGV4dGFyZWE+";
        assert_eq!(log(page), "data:<redacted>");
        assert_eq!(log("about:blank"), "about:<redacted>");
        assert_eq!(log("blob:https://auth.tesla.com/1234"), "blob:<redacted>");

        assert_eq!(
            log("https://user:pw@auth.tesla.com/oauth2/v3/authorize?state=abc#frag"),
            "https://auth.tesla.com/oauth2/v3/authorize"
        );
    }

    #[test]
    fn allows_only_the_schemes_the_login_flow_needs() {
        let allowed = |uri: &str| is_allowed_scheme(&Url::parse(uri).unwrap());

        assert!(allowed("https://auth.tesla.com/oauth2/v3/authorize"));
        assert!(allowed("about:blank"));
        assert!(allowed("data:text/html,hello"));
        assert!(allowed("blob:https://auth.tesla.com/1234"));

        assert!(!allowed("http://auth.tesla.com/"));
        assert!(!allowed("file:///etc/passwd"));
        assert!(!allowed("javascript:alert(1)"));
        assert!(!allowed("ms-settings:privacy"));
    }
}
