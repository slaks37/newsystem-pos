//! Lightweight Bahasa Indonesia (default) and English translations for New System POS.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Id,
    En,
}

impl Lang {
    pub fn code(self) -> &'static str {
        match self {
            Self::Id => "id",
            Self::En => "en",
        }
    }

    pub fn from_code(s: &str) -> Self {
        if s == "en" {
            Self::En
        } else {
            Self::Id
        }
    }

    pub fn t(self, id_text: &'static str, en_text: &'static str) -> &'static str {
        match self {
            Self::Id => id_text,
            Self::En => en_text,
        }
    }
}
