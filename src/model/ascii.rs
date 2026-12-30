//! Names from Live, for a font that has only ASCII.

/// The letters of the screen are ASCII only.
pub fn ascii(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        out.push_str(match c {
            ' '..='~' => {
                out.push(c);
                continue;
            }
            // marks of their own, and what joins two signs into one
            '\u{300}'..='\u{36F}' | '\u{200B}'..='\u{200D}' | '\u{FE00}'..='\u{FE0F}' => "",
            c if c.is_whitespace() => " ",
            c if c.is_control() => "",
            'À'..='Å' | 'Ā' | 'Ă' | 'Ą' => "A",
            'à'..='å' | 'ā' | 'ă' | 'ą' => "a",
            'Æ' => "AE",
            'æ' => "ae",
            'Ç' | 'Ć' | 'Č' => "C",
            'ç' | 'ć' | 'č' => "c",
            'Ď' | 'Đ' | 'Ð' => "D",
            'ď' | 'đ' | 'ð' => "d",
            'È'..='Ë' | 'Ē' | 'Ė' | 'Ę' | 'Ě' => "E",
            'è'..='ë' | 'ē' | 'ė' | 'ę' | 'ě' => "e",
            'Ğ' => "G",
            'ğ' => "g",
            'Ì'..='Ï' | 'Ī' | 'Į' | 'İ' => "I",
            'ì'..='ï' | 'ī' | 'į' | 'ı' => "i",
            'Ł' => "L",
            'ł' => "l",
            'Ñ' | 'Ń' | 'Ň' => "N",
            'ñ' | 'ń' | 'ň' => "n",
            'Ò'..='Ö' | 'Ø' | 'Ō' | 'Ő' => "O",
            'ò'..='ö' | 'ø' | 'ō' | 'ő' => "o",
            'Œ' => "OE",
            'œ' => "oe",
            'Ř' => "R",
            'ř' => "r",
            'Ś' | 'Ş' | 'Š' | 'Ș' => "S",
            'ś' | 'ş' | 'š' | 'ș' => "s",
            'ß' => "ss",
            'Ţ' | 'Ť' | 'Ț' => "T",
            'ţ' | 'ť' | 'ț' => "t",
            'Ù'..='Ü' | 'Ū' | 'Ů' | 'Ű' => "U",
            'ù'..='ü' | 'ū' | 'ů' | 'ű' | 'µ' | 'μ' => "u",
            'Ý' | 'Ÿ' => "Y",
            'ý' | 'ÿ' => "y",
            'Ź' | 'Ż' | 'Ž' => "Z",
            'ź' | 'ż' | 'ž' => "z",
            '\u{2010}'..='\u{2015}' | '\u{2212}' => "-",
            '\u{2018}' | '\u{2019}' => "'",
            '\u{201C}' | '\u{201D}' => "\"",
            '\u{2026}' => "...",
            '♭' => "b",
            '♯' => "#",
            '°' => " deg",
            '∞' => "inf",
            '×' => "x",
            _ => "?",
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_ascii() {
        assert_eq!(ascii("Bläser"), "Blaser");
        assert_eq!(ascii("Straße"), "Strasse");
        assert_eq!(ascii("🔥 Kick"), "? Kick");
        assert_eq!(ascii("Çığ Şarkı"), "Cig Sarki");
        assert_eq!(ascii("a\u{308}\u{2764}\u{fe0f}"), "a?"); // marks of their own are left out
        assert_eq!(ascii("Mid\u{2013}Side \u{201c}x\u{201d}\u{2026}\t"), "Mid-Side \"x\"... ");
        assert!(ascii(&"ä".repeat(200)).bytes().all(|b| (32..127).contains(&b)));
    }
}
