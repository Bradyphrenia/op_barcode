//! Kleine Hilfen, die Python-Zeichenkettenverhalten nachbilden
//! (Slicing nach Zeichen mit Abschneiden an den Grenzen, `splitlines`).

/// Anzahl der Zeichen (wie `len()` in Python).
pub fn len(s: &str) -> usize {
    s.chars().count()
}

/// `s[start:end]` wie in Python: zählt Zeichen und schneidet an den Grenzen ab.
pub fn slice(s: &str, start: usize, end: usize) -> String {
    if end <= start {
        return String::new();
    }
    s.chars().skip(start).take(end - start).collect()
}

/// `s[start:]` wie in Python.
pub fn slice_from(s: &str, start: usize) -> String {
    s.chars().skip(start).collect()
}

/// `str.splitlines()` wie in Python (ohne Zeilenenden).
pub fn splitlines(s: &str) -> Vec<&str> {
    let mut lines = Vec::new();
    let mut start = 0;
    let mut iter = s.char_indices().peekable();
    while let Some((i, c)) = iter.next() {
        let is_break = matches!(
            c,
            '\n' | '\r'
                | '\u{0b}'
                | '\u{0c}'
                | '\u{1c}'
                | '\u{1d}'
                | '\u{1e}'
                | '\u{85}'
                | '\u{2028}'
                | '\u{2029}'
        );
        if is_break {
            lines.push(&s[start..i]);
            let mut next = i + c.len_utf8();
            if c == '\r'
                && let Some(&(j, '\n')) = iter.peek()
            {
                iter.next();
                next = j + 1;
            }
            start = next;
        }
    }
    if start < s.len() {
        lines.push(&s[start..]);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slicing_clamps_like_python() {
        assert_eq!(slice("0123456789", 2, 5), "234");
        assert_eq!(slice("0123", 2, 16), "23");
        assert_eq!(slice("0123", 6, 16), "");
        assert_eq!(slice_from("0123", 9), "");
        assert_eq!(slice("äöü123", 1, 3), "öü");
    }

    #[test]
    fn splitlines_like_python() {
        assert_eq!(splitlines("a\nb\r\nc\rd"), vec!["a", "b", "c", "d"]);
        assert_eq!(splitlines("a\n"), vec!["a"]);
        assert_eq!(splitlines(""), Vec::<&str>::new());
        assert_eq!(splitlines("a\n\nb"), vec!["a", "", "b"]);
    }
}
