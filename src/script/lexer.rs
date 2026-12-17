use std::rc::Rc;

#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    Num(f64),
    Str(Rc<str>),
    Ident(Rc<str>),
    Let,
    Fn,
    On,
    If,
    Elif,
    Else,
    While,
    For,
    In,
    Break,
    Continue,
    Return,
    Wait,
    WaitUntil,
    And,
    Or,
    Not,
    True,
    False,
    Nil,
    LParen,
    RParen,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Comma,
    Dot,
    DotDot,
    Colon,
    Semi,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Assign,
    PlusEq,
    MinusEq,
    StarEq,
    SlashEq,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Eof,
}

#[derive(Clone, Debug)]
pub struct Token {
    pub tok: Tok,
    pub line: u32,
}

pub type LexError = (u32, String);

const MAX_TOKENS: usize = 1 << 20;

fn keyword(s: &str) -> Option<Tok> {
    Some(match s {
        "let" => Tok::Let,
        "fn" => Tok::Fn,
        "on" => Tok::On,
        "if" => Tok::If,
        "elif" => Tok::Elif,
        "else" => Tok::Else,
        "while" => Tok::While,
        "for" => Tok::For,
        "in" => Tok::In,
        "break" => Tok::Break,
        "continue" => Tok::Continue,
        "return" => Tok::Return,
        "wait" => Tok::Wait,
        "wait_until" => Tok::WaitUntil,
        "and" => Tok::And,
        "or" => Tok::Or,
        "not" => Tok::Not,
        "true" => Tok::True,
        "false" => Tok::False,
        "nil" => Tok::Nil,
        _ => return None,
    })
}

struct Lexer {
    chars: Vec<char>,
    pos: usize,
    line: u32,
}

impl Lexer {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }
    fn peek_at(&self, off: usize) -> Option<char> {
        self.chars.get(self.pos + off).copied()
    }
    fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pos += 1;
        if c == '\n' {
            self.line = self.line.saturating_add(1);
        }
        Some(c)
    }
    fn eat(&mut self, c: char) -> bool {
        if self.peek() == Some(c) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn skip_space(&mut self) -> Result<(), LexError> {
        loop {
            match self.peek() {
                Some(c) if c.is_whitespace() => {
                    self.bump();
                }
                Some('/') if self.peek_at(1) == Some('/') => {
                    while let Some(c) = self.peek() {
                        if c == '\n' {
                            break;
                        }
                        self.pos += 1;
                    }
                }
                Some('/') if self.peek_at(1) == Some('*') => {
                    let start = self.line;
                    self.pos += 2;
                    loop {
                        match self.bump() {
                            Some('*') if self.eat('/') => break,
                            Some(_) => {}
                            None => return Err((start, "unterminated block comment".into())),
                        }
                    }
                }
                _ => return Ok(()),
            }
        }
    }

    fn number(&mut self) -> Result<Tok, LexError> {
        let line = self.line;
        let mut text = String::new();
        if self.peek() == Some('0') && matches!(self.peek_at(1), Some('x' | 'X')) {
            self.pos += 2;
            while let Some(c) = self.peek() {
                if c.is_ascii_hexdigit() {
                    text.push(c);
                } else if c != '_' {
                    break;
                }
                self.pos += 1;
            }
            return u64::from_str_radix(&text, 16).map(|n| Tok::Num(n as f64)).map_err(|_| (line, "invalid hex number".into()));
        }
        let mut seen_dot = false;
        let mut seen_exp = false;
        while let Some(c) = self.peek() {
            if c == '_' {
                self.pos += 1;
                continue;
            }
            if c.is_ascii_digit() {
                text.push(c);
            } else if c == '.' && !seen_dot && !seen_exp && self.peek_at(1).is_some_and(|d| d.is_ascii_digit()) {
                seen_dot = true;
                text.push(c);
            } else if matches!(c, 'e' | 'E') && !seen_exp {
                let next = self.peek_at(1);
                let after = self.peek_at(2);
                let ok = next.is_some_and(|d| d.is_ascii_digit()) || (matches!(next, Some('+' | '-')) && after.is_some_and(|d| d.is_ascii_digit()));
                if !ok {
                    break;
                }
                seen_exp = true;
                text.push(c);
                if let Some(sign @ ('+' | '-')) = next {
                    text.push(sign);
                    self.pos += 1;
                }
            } else {
                break;
            }
            self.pos += 1;
        }
        text.parse::<f64>().map(Tok::Num).map_err(|_| (line, format!("invalid number '{text}'")))
    }

    fn string(&mut self) -> Result<Tok, LexError> {
        let line = self.line;
        self.pos += 1;
        let mut s = String::new();
        loop {
            let Some(c) = self.bump() else {
                return Err((line, "unterminated string".into()));
            };
            match c {
                '"' => break,
                '\\' => {
                    let Some(e) = self.bump() else {
                        return Err((line, "unterminated string".into()));
                    };
                    match e {
                        'n' => s.push('\n'),
                        't' => s.push('\t'),
                        'r' => s.push('\r'),
                        '0' => s.push('\0'),
                        '\\' => s.push('\\'),
                        '"' => s.push('"'),
                        '{' => s.push('{'),
                        'u' => {
                            if !self.eat('{') {
                                return Err((self.line, "expected '{' after \\u".into()));
                            }
                            let mut hex = String::new();
                            while let Some(h) = self.peek() {
                                if h == '}' {
                                    break;
                                }
                                hex.push(h);
                                self.pos += 1;
                                if hex.len() > 6 {
                                    break;
                                }
                            }
                            if !self.eat('}') {
                                return Err((self.line, "unterminated \\u{...} escape".into()));
                            }
                            let ch = u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32);
                            let Some(ch) = ch else {
                                return Err((self.line, format!("invalid unicode escape '{hex}'")));
                            };
                            s.push(ch);
                        }
                        other => return Err((self.line, format!("unknown escape '\\{other}'"))),
                    }
                }
                c => s.push(c),
            }
        }
        Ok(Tok::Str(Rc::from(s)))
    }

    fn next(&mut self) -> Result<Token, LexError> {
        self.skip_space()?;
        let line = self.line;
        let Some(c) = self.peek() else {
            return Ok(Token { tok: Tok::Eof, line });
        };
        if c.is_ascii_digit() {
            return Ok(Token { tok: self.number()?, line });
        }
        if c == '"' {
            return Ok(Token { tok: self.string()?, line });
        }
        if c.is_alphabetic() || c == '_' {
            let mut s = String::new();
            while let Some(c) = self.peek() {
                if c.is_alphanumeric() || c == '_' {
                    s.push(c);
                    self.pos += 1;
                } else {
                    break;
                }
            }
            let tok = keyword(&s).unwrap_or_else(|| Tok::Ident(Rc::from(s)));
            return Ok(Token { tok, line });
        }
        self.pos += 1;
        let tok = match c {
            '(' => Tok::LParen,
            ')' => Tok::RParen,
            '{' => Tok::LBrace,
            '}' => Tok::RBrace,
            '[' => Tok::LBracket,
            ']' => Tok::RBracket,
            ',' => Tok::Comma,
            ':' => Tok::Colon,
            ';' => Tok::Semi,
            '%' => Tok::Percent,
            '.' if self.eat('.') => Tok::DotDot,
            '.' => Tok::Dot,
            '+' if self.eat('=') => Tok::PlusEq,
            '+' => Tok::Plus,
            '-' if self.eat('=') => Tok::MinusEq,
            '-' => Tok::Minus,
            '*' if self.eat('=') => Tok::StarEq,
            '*' => Tok::Star,
            '/' if self.eat('=') => Tok::SlashEq,
            '/' => Tok::Slash,
            '=' if self.eat('=') => Tok::Eq,
            '=' => Tok::Assign,
            '!' if self.eat('=') => Tok::Ne,
            '<' if self.eat('=') => Tok::Le,
            '<' => Tok::Lt,
            '>' if self.eat('=') => Tok::Ge,
            '>' => Tok::Gt,
            other => return Err((line, format!("unexpected character '{}'", other.escape_debug()))),
        };
        Ok(Token { tok, line })
    }
}

pub fn lex(src: &str) -> Result<Vec<Token>, LexError> {
    let mut lx = Lexer { chars: src.chars().collect(), pos: 0, line: 1 };
    let mut out = Vec::new();
    loop {
        let t = lx.next()?;
        let end = t.tok == Tok::Eof;
        out.push(t);
        if end {
            return Ok(out);
        }
        if out.len() > MAX_TOKENS {
            return Err((lx.line, "source file too large".into()));
        }
    }
}
