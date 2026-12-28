# Changelog

## [Unreleased]

- Linux: update the GTK libraries, fixing RUSTSEC-2024-0429 in `glib` (the affected code was not used) and dropping the unmaintained `proc-macro-error`; replace the yanked `field-offset` 0.3.7
- Update `tao`, `wry` and `muda`

## [0.17.0] - 2026-12-27

- Show the domain of the current page in the window title, with a warning when it is not Tesla's
- Hide the tokens until **Show** is clicked; **Copy** works without showing them
- Request the tokens over HTTP/2: since June 2026 Tesla's Owner API is reported to reject access tokens issued over HTTP/1.1 with `403 forbidden`
- Portuguese interface, used when the system is in Portuguese; `--lang en` or `--lang pt` chooses the language
- Windows: private sessions no longer leave a `tesla_auth.exe.WebView2` folder next to the executable; their browser files go to a temporary folder that is deleted on exit. A folder left by an earlier version can be deleted

## [0.16.4] - 2026-12-27

- Security: block downloads started by the pages of the login flow, which were saved without asking (from upstream)
- Security: deny the pages of the login flow access to the camera and microphone, which macOS granted without asking (from upstream)

## [0.16.3] - 2026-12-24

- Security: keep page contents out of the `--debug` output; on Windows it contained the result page, tokens included, encoded as base64
- Security: web pages can no longer read the clipboard without asking; pasting and the Copy buttons work as before
- Security: update dependencies, fixing RUSTSEC-2026-0538, -0592, -0594, -0649, -0650, -0659 and -0717
- Without `--print`, tokens are never written to the terminal, not even when the window is closed during the token exchange
- Match the callback URL exactly and add a Content-Security-Policy to the result pages
- Releases contain all platforms again and carry signed build provenance; published files are no longer replaced

## [0.16.2] - 2026-11-12

- Windows: no more empty console window when the app is started by double-click; run from a terminal it still prints to that terminal (`--help`, `--version`, `--print`)

## [0.16.1] - 2026-11-12

- Add an app icon: embedded in the Windows executable (Explorer, taskbar) and set as the window icon on every platform

## [0.16.0] - 2026-11-12

- Security: update `rustls` (0.23.46), `rustls-webpki` (0.103.17), `webpki-roots` (1.0.12), `quinn-proto` (0.11.19) and `tokio` (1.54.1), fixing RUSTSEC-2026-0285, -0338 to -0342, -0346, -0348, -0349, -0381, -0382 and -0386
- Start every run in a private (incognito) browser session so Tesla's session cookies are not kept on disk; `--keep-session` restores the old behaviour
- Stop printing the tokens to the terminal by default; `--print` turns it back on (the fallback when the window is closed mid-exchange is kept)
- Block navigations to schemes the login flow never needs (`http:`, `file:`, `javascript:`, custom app schemes)
- Add Copy buttons to the token page and a reminder to treat the refresh token like a password
- CI: add a RustSec security audit job

## [0.15.0] - 2026-08-10

- Disable WebKitGTK's DMA-BUF renderer by default on Linux, which fixes blank windows and immediate crashes on affected drivers (`WEBKIT_DISABLE_DMABUF_RENDERER=0` restores it)
- Stop cancelling navigations whose URL cannot be parsed, which could take down an embedded captcha as the handler also sees subframe navigations
- Add a `--version` flag
- Document troubleshooting steps and the minimum distribution versions

## [0.14.0] - 2026-08-10

- Show the tokens on a standalone result page, plus a progress page while the token exchange is in flight
- Keep the authorization code and CSRF state out of the `--debug` logs
- Only enable the dev tools with `--debug`
- Fix `--clear-browsing-data` racing the initial navigation
- Time out the token exchange after 30s
- Print the tokens to stdout if the window is closed during the token exchange
- Fix the build on FreeBSD and the other BSDs (thanks @feld)
- Update dependencies

## [0.13.0] - 2026-04-30

- Fix Tesla token fetching via the updated callback URL
- Fix token result rendering after Tesla's callback page changes

## [0.12.0] - 2026-02-25

- Build binary for `aarch64-unknown-linux-gnu`
- Replace JS template interpolation with DOM APIs
- Prevent panics in various error scenarios
- Update dependencies

## [0.11.0] - 2025-11-09

- Fixed crash after generating tokens
- Update dependencies

## [0.10.0] - 2024-12-30

- Upgrade wry to 0.47
- Build binary for `aarch64-apple-darwin`

## [0.9.0] - 2023-11-25

- Require `libxdo` on Linux
- Upgrade `wry` to 0.35

## [0.8.0] - 2023-05-23

- Do not clear browsing data at startup by default as it can cause issues on macOS. See `tesla_auth --help`

## [0.7.0] - 2023-05-05

- Clear browsing data at startup (can be disabled with the `-k` flag. See `tesla_auth --help`)

## [0.6.3] - 2023-03-15

- Allow opening the dev tools in release mode

## [0.6.2] - 2023-02-20

- Sync `Cargo.lock` file

## [0.6.1] - 2023-02-19

- Bump `wry` to 0.27.0

## [0.6.0] - 2023-02-03

- Upgrade `wry` to 0.26.0
  - On Linux this requires webkit2gtk-4.1 as dependency from now on (see [README](https://github.com/adriankumpf/tesla_auth#platform-specific-dependencies))
- Remove unnecessary indicator package
- Update GitHub action workflows

## [0.5.4] - 2022-12-16

- Update dependencies

## [0.5.3] - 2022-09-11

- Upgrade `wry` to 0.21.1
- Update instructions for Debian 11 (#56)

## [0.5.2] - 2022-08-02

- Upgrade `wry` to 0.20

## [0.5.1] - 2022-06-14

- Update dependencies

## [0.5.0] - 2022-04-09

- Remove ability to generate Owner API tokens as Tesla does not support them anymore
- Upgrade `wry` to 0.15

## [0.4.2] - 2022-02-10

- Upgrade `wry` to 0.13

## [0.4.1] - 2022-01-01

- Close window if login was canceled

## [0.4.0] - 2021-11-01

- Add support for Chinese auth servers
- Reduce width of token fields

## [0.3.0] - 2021-11-01

- Fetch the short-lived SSO tokens by default
- Add flag (`-o`, `--owner-api-token`) for enabling SSO token exchange to long-lived Owner API tokens
- Log URL changes

## [0.2.0] - 2021-09-17

- Render tokens an callback page
- Print token expiration date
- Parse command line arguments
- Print tokens to stdout

## [0.1.1] - 2021-09-17

- Statically link VCRuntime when using the MSVC toolchain
- Update release profile

## [0.1.0] - 2021-09-17

[Unreleased]: https://github.com/adriankumpf/tesla_auth/compare/v0.15.0...HEAD
[0.15.0]: https://github.com/adriankumpf/tesla_auth/compare/v0.14.0...v0.15.0
[0.14.0]: https://github.com/adriankumpf/tesla_auth/compare/v0.13.0...v0.14.0
[0.13.0]: https://github.com/adriankumpf/tesla_auth/compare/v0.12.0...v0.13.0
[0.12.0]: https://github.com/adriankumpf/tesla_auth/compare/v0.11.0...v0.12.0
[0.11.0]: https://github.com/adriankumpf/tesla_auth/compare/v0.10.0...v0.11.0
[0.10.0]: https://github.com/adriankumpf/tesla_auth/compare/v0.9.0...v0.10.0
[0.9.0]: https://github.com/adriankumpf/tesla_auth/compare/v0.8.0...v0.9.0
[0.8.0]: https://github.com/adriankumpf/tesla_auth/compare/v0.7.0...v0.8.0
[0.7.0]: https://github.com/adriankumpf/tesla_auth/compare/v0.6.3...v0.7.0
[0.6.3]: https://github.com/adriankumpf/tesla_auth/compare/v0.6.2...v0.6.3
[0.6.2]: https://github.com/adriankumpf/tesla_auth/compare/v0.6.1...v0.6.2
[0.6.1]: https://github.com/adriankumpf/tesla_auth/compare/v0.6.0...v0.6.1
[0.6.0]: https://github.com/adriankumpf/tesla_auth/compare/v0.5.4...v0.5.0
[0.5.4]: https://github.com/adriankumpf/tesla_auth/compare/v0.5.3...v0.5.4
[0.5.3]: https://github.com/adriankumpf/tesla_auth/compare/v0.5.2...v0.5.3
[0.5.2]: https://github.com/adriankumpf/tesla_auth/compare/v0.5.1...v0.5.2
[0.5.1]: https://github.com/adriankumpf/tesla_auth/compare/v0.5.0...v0.5.1
[0.5.0]: https://github.com/adriankumpf/tesla_auth/compare/v0.4.2...v0.5.0
[0.4.2]: https://github.com/adriankumpf/tesla_auth/compare/v0.4.1...v0.4.2
[0.4.1]: https://github.com/adriankumpf/tesla_auth/compare/v0.4.0...v0.4.1
[0.4.0]: https://github.com/adriankumpf/tesla_auth/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/adriankumpf/tesla_auth/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/adriankumpf/tesla_auth/compare/v0.1.1...v0.2.0
[0.1.1]: https://github.com/adriankumpf/tesla_auth/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/adriankumpf/tesla_auth/compare/bd52d8b...v0.1.0
