//! Winamp saved views and the library's all-words search.
use super::Item;
use unicode_normalization::UnicodeNormalization;

fn fold(text: &str) -> String {
    text.to_lowercase().nfc().collect()
}

#[derive(Debug, PartialEq)]
pub enum Query {
    Words(Vec<String>),
    Match(String, String, String),
    Not(Box<Query>),
    And(Vec<Query>),
    Or(Vec<Query>),
}

impl Query {
    pub fn search(text: &str) -> Self {
        Self::Words(text.split_whitespace().map(fold).collect())
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        let mut input = text.chars().peekable();
        let mut tokens = Vec::new();
        while let Some(c) = input.next() {
            match c {
                c if c.is_whitespace() => continue,
                '"' | '\'' => {
                    let mut word = String::from("\"");
                    loop {
                        let next = input.next().ok_or("Unterminated quote")?;
                        if next == c {
                            break;
                        }
                        word.push(next);
                    }
                    tokens.push(word);
                }
                '<' | '>' | '!' if input.next_if_eq(&'=').is_some() => tokens.push(format!("{c}=")),
                '(' | ')' | '&' | '|' | '!' | '<' | '>' | '=' => tokens.push(c.to_string()),
                _ => {
                    let mut word = c.to_string();
                    while let Some(next) =
                        input.next_if(|x| !x.is_whitespace() && !"()&|!<>=\"'".contains(*x))
                    {
                        word.push(next);
                    }
                    tokens.push(word);
                }
            }
        }
        if tokens.is_empty() {
            return Ok(Self::And(vec![]));
        }
        let mut parser = Parser(tokens.into_iter().peekable());
        let result = parser.expression(0, false)?;
        if let Some(extra) = parser.0.next() {
            return Err(format!("Unexpected {extra}"));
        }
        Ok(result)
    }

    pub fn matches(&self, item: &Item) -> bool {
        self.test(
            |field| match field {
                "ARTIST" => &item.artist,
                "TITLE" => &item.title,
                "ALBUM" => &item.album,
                "GENRE" => &item.genre,
                "YEAR" => &item.year,
                "COMMENT" => &item.comment,
                "FILENAME" => &item.url,
                _ => item.url.rsplit(['/', '\\']).next().unwrap_or_default(),
            },
            item.length,
            item.track_number,
            item.is_video,
        )
    }

    pub(crate) fn test<'a>(
        &self,
        text: impl Fn(&str) -> &'a str + Copy,
        length: f64,
        track: i64,
        video: bool,
    ) -> bool {
        let matches = |query: &Self| query.test(text, length, track, video);
        let (field, op, value) = match self {
            Self::Words(words) => {
                let fields =
                    ["ARTIST", "TITLE", "ALBUM", "GENRE", "BASENAME"].map(|key| fold(text(key)));
                return words
                    .iter()
                    .all(|word| fields.iter().any(|s| s.contains(word)));
            }
            Self::And(children) => return children.iter().all(matches),
            Self::Or(children) => return children.iter().any(matches),
            Self::Not(child) => return !matches(child),
            Self::Match(f, o, v) => (f.as_str(), o.as_str(), v.as_str()),
        };
        let (actual, number) = match field {
            "TYPE" => ((video as u8).to_string(), Some(video as u8 as f64)),
            "LENGTH" => (
                (length as i64).to_string(),
                Some(if length > 0.0 { length } else { -1.0 }),
            ),
            "TRACKNO" => (track.to_string(), Some(track as f64)),
            "YEAR" => (fold(text(field)), text(field).parse::<f64>().ok()),
            _ => (fold(text(field)), None),
        };
        match op {
            "HAS" => actual.contains(value),
            "BEGINS" => actual.starts_with(value),
            "ENDS" => actual.ends_with(value),
            "LIKE" => wildcard(&actual, value),
            _ => {
                if let Some(n) = number {
                    if let Ok(v) = value.parse::<f64>() {
                        return compare(n, v, op);
                    }
                    if matches!(op, "=" | "!=") {
                        return op == "!=";
                    }
                }
                compare(actual.as_str(), value, op)
            }
        }
    }
}

fn compare<T: PartialOrd>(a: T, b: T, op: &str) -> bool {
    match op {
        "=" => a == b,
        "!=" => a != b,
        "<" => a < b,
        ">" => a > b,
        "<=" => a <= b,
        ">=" => a >= b,
        _ => false,
    }
}

// Retry only the last star, without recursion or compiling user text as a regex.
fn wildcard(mut text: &str, mut pattern: &str) -> bool {
    let mut star = None;
    while let Some(c) = text.chars().next() {
        match pattern.chars().next() {
            Some('*') => {
                pattern = &pattern[1..];
                star = Some((text, pattern));
            }
            Some(p) if p == '?' || p == c => {
                text = &text[c.len_utf8()..];
                pattern = &pattern[p.len_utf8()..];
            }
            _ => {
                let Some((rest, suffix)) = star else {
                    return false;
                };
                let Some(first) = rest.chars().next() else {
                    return false;
                };
                text = &rest[first.len_utf8()..];
                pattern = suffix;
                star = Some((text, pattern));
            }
        }
    }
    pattern.trim_matches('*').is_empty()
}

struct Parser(std::iter::Peekable<std::vec::IntoIter<String>>);
impl Parser {
    fn take(&mut self, symbol: &str, word: &str) -> bool {
        self.0
            .next_if(|s| s == symbol || s.eq_ignore_ascii_case(word))
            .is_some()
    }
    fn expression(&mut self, depth: u8, and: bool) -> Result<Query, String> {
        let mut parts = vec![];
        loop {
            parts.push(if and {
                self.unary(depth)?
            } else {
                self.expression(depth, true)?
            });
            if !(if and {
                self.take("&", "AND")
            } else {
                self.take("|", "OR")
            }) {
                break;
            }
        }
        Ok(if parts.len() == 1 {
            parts.remove(0)
        } else if and {
            Query::And(parts)
        } else {
            Query::Or(parts)
        })
    }
    fn unary(&mut self, depth: u8) -> Result<Query, String> {
        if depth >= 64 {
            return Err("Query nesting limit exceeded".into());
        }
        if self.take("!", "NOT") {
            return Ok(Query::Not(Box::new(self.unary(depth + 1)?)));
        }
        if self.take("(", "(") {
            let inner = self.expression(depth + 1, false)?;
            if !self.take(")", ")") {
                return Err("Missing closing parenthesis".into());
            }
            return Ok(inner);
        }
        let field = self.0.next().ok_or("Missing field")?.to_ascii_uppercase();
        if !matches!(
            field.as_str(),
            "TYPE"
                | "FILENAME"
                | "LENGTH"
                | "ARTIST"
                | "ALBUM"
                | "TITLE"
                | "TRACKNO"
                | "GENRE"
                | "YEAR"
                | "COMMENT"
        ) {
            return Err(format!("Unknown field {field}"));
        }
        let op = self
            .0
            .next()
            .ok_or("Missing comparison")?
            .to_ascii_uppercase();
        if !matches!(
            op.as_str(),
            "<=" | ">=" | "!=" | "=" | "<" | ">" | "HAS" | "LIKE" | "BEGINS" | "ENDS"
        ) {
            return Err(format!("Unexpected {op}"));
        }
        let value = self
            .0
            .next()
            .filter(|s| !matches!(s.as_str(), "&" | "|" | ")" | "("))
            .ok_or("Missing value")?;
        Ok(Query::Match(
            field,
            op,
            fold(value.strip_prefix('"').unwrap_or(&value)),
        ))
    }
}
