//! The languages of the window. The command line stays in English.

use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    English,
    Portuguese,
}

impl Language {
    /// The system's language, or English if there is no translation for it.
    pub fn of_system() -> Self {
        sys_locale::get_locale()
            .and_then(|locale| locale.parse().ok())
            .unwrap_or(Self::English)
    }

    pub fn texts(self) -> &'static Texts {
        match self {
            Self::English => &ENGLISH,
            Self::Portuguese => &PORTUGUESE,
        }
    }
}

impl FromStr for Language {
    type Err = String;

    /// Accepts a language (`pt`) as well as a locale (`pt-PT`, `pt_BR.UTF-8`).
    fn from_str(locale: &str) -> Result<Self, Self::Err> {
        let language = locale.split(['-', '_', '.']).next().unwrap_or_default();

        match language.to_ascii_lowercase().as_str() {
            "en" => Ok(Self::English),
            "pt" => Ok(Self::Portuguese),
            _ => Err(format!("{locale} is not available; use en or pt")),
        }
    }
}

pub struct Texts {
    /// For the `lang` attribute of our pages.
    pub code: &'static str,
    pub not_tesla: &'static str,
    pub generating: &'static str,
    pub exchanging: &'static str,
    pub tokens: &'static str,
    pub show: &'static str,
    pub hide: &'static str,
    pub copy: &'static str,
    pub copied: &'static str,
    pub press_ctrl_c: &'static str,
    pub valid_for: &'static str,
    pub warning: &'static str,
    pub error: &'static str,
    pub try_again: &'static str,
    pub duration: DurationWords,
    pub menu: MenuTexts,
}

pub struct DurationWords {
    pub less_than_a_minute: &'static str,
    /// Singular and plural.
    pub day: [&'static str; 2],
    pub hour: [&'static str; 2],
    pub minute: [&'static str; 2],
}

/// `None` keeps muda's own text, which is English.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub struct MenuTexts {
    pub edit: &'static str,
    pub view: &'static str,
    pub window: &'static str,
    pub undo: Option<&'static str>,
    pub redo: Option<&'static str>,
    pub cut: Option<&'static str>,
    pub copy: Option<&'static str>,
    pub paste: Option<&'static str>,
    pub select_all: Option<&'static str>,
    pub minimize: Option<&'static str>,
    pub fullscreen: Option<&'static str>,
    pub about: Option<&'static str>,
    pub hide: Option<&'static str>,
    pub hide_others: Option<&'static str>,
    pub show_all: Option<&'static str>,
    pub quit: Option<&'static str>,
}

pub static ENGLISH: Texts = Texts {
    code: "en",
    not_tesla: "Not a Tesla page",
    generating: "Generating Tokens …",
    exchanging: "Exchanging the authorization code with Tesla.",
    tokens: "Tesla API Tokens",
    show: "Show",
    hide: "Hide",
    copy: "Copy",
    copied: "Copied ✓",
    press_ctrl_c: "Press Ctrl+C",
    valid_for: "Valid for",
    warning: "Treat the refresh token like a password: anyone holding it can use your Tesla \
              account. Changing your Tesla password revokes it.",
    error: "An error occurred",
    try_again: "Please restart tesla_auth and try again.",
    duration: DurationWords {
        less_than_a_minute: "less than a minute",
        day: ["day", "days"],
        hour: ["hour", "hours"],
        minute: ["minute", "minutes"],
    },
    menu: MenuTexts {
        edit: "&Edit",
        view: "&View",
        window: "&Window",
        undo: None,
        redo: None,
        cut: None,
        copy: None,
        paste: None,
        select_all: None,
        minimize: None,
        fullscreen: None,
        about: None,
        hide: None,
        hide_others: None,
        show_all: None,
        quit: None,
    },
};

pub static PORTUGUESE: Texts = Texts {
    code: "pt",
    not_tesla: "Esta página não é da Tesla",
    generating: "A gerar os tokens …",
    exchanging: "A trocar o código de autorização com a Tesla.",
    tokens: "Tokens da API da Tesla",
    show: "Mostrar",
    hide: "Esconder",
    copy: "Copiar",
    copied: "Copiado ✓",
    press_ctrl_c: "Prima Ctrl+C",
    valid_for: "Válido durante",
    warning: "Trate o refresh token como uma palavra-passe: quem o tiver pode usar a sua conta \
              Tesla. Mudar a palavra-passe da Tesla anula-o.",
    error: "Ocorreu um erro",
    try_again: "Feche o tesla_auth e tente novamente.",
    duration: DurationWords {
        less_than_a_minute: "menos de um minuto",
        day: ["dia", "dias"],
        hour: ["hora", "horas"],
        minute: ["minuto", "minutos"],
    },
    menu: MenuTexts {
        edit: "&Editar",
        view: "&Ver",
        window: "&Janela",
        undo: Some("Anular"),
        redo: Some("Refazer"),
        cut: Some("Cor&tar"),
        copy: Some("&Copiar"),
        paste: Some("Co&lar"),
        select_all: Some("Selecionar &tudo"),
        minimize: Some("&Minimizar"),
        fullscreen: Some("Ecrã inteiro"),
        about: Some("Acerca do Tesla Auth"),
        hide: Some("Esconder Tesla Auth"),
        hide_others: Some("Esconder outras"),
        show_all: Some("Mostrar tudo"),
        quit: Some("Sair do Tesla Auth"),
    },
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn understands_locales() {
        for locale in ["pt", "pt-PT", "pt-BR", "pt_PT.UTF-8", "PT"] {
            assert_eq!(locale.parse(), Ok(Language::Portuguese), "{locale}");
        }
        assert_eq!("en-GB".parse(), Ok(Language::English));

        for locale in ["", "C", "de-DE", "ptx"] {
            assert!(locale.parse::<Language>().is_err(), "{locale}");
        }
    }
}
