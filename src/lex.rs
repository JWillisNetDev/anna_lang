use std::iter::Peekable;

macro_rules! lex_symbol_arm {
    // Match simple variants (`;`, `,`, `{`, etc)
    ($lexer:expr, $variant:ident) => {
        Ok(Token::$variant)
    };

    // Match on tuple syntax (`+=`, `==`, `&&`, etc)
    ($lexer:expr, ($($follow:literal => $matched:ident,)* $fallback:ident)) => {{
        $(
            if $lexer.iter.peek() == Some(&$follow) {
                $lexer.col += 1;
                $lexer.iter.next();

                Ok(Token::$matched)
            } else
        )*
        {
            Ok(Token::$fallback)
        }
    }};
}

macro_rules! lex_symbols {
    ($lexer:expr, $($symbol:literal => $arm:tt),+ $(,)?) => {{
        $lexer.col += 1;
        match $lexer.iter.next().unwrap() {
            $(
                $symbol => lex_symbol_arm!($lexer, $arm),
            )+
            ch => Err(LexerError {
                msg: format!("Unexpected character: {}", ch),
                line: $lexer.line,
                col: $lexer.col,
            }),
        }
    }};
}

static KEYWORDS: phf::Map<&'static str, Token> = phf::phf_map! {
    "let" => Token::Let,
    "if" => Token::If,
    "else" => Token::Else,
    "fn" => Token::Fn,
    "return" => Token::Return,
};

#[derive(Debug, PartialEq, Clone)]
pub enum Token {
    Let,
    If,
    Else,
    Fn,
    Return,
    Identifier(String),
    Assign,
    AddAssign,
    DecAssign,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Dash,
    Decrement,
    Plus,
    Increment,
    Star,
    Slash,
    Percent,
    And,
    AndAnd,
    Or,
    OrOr,
    Not,
    Comma,
    Literal(String),
    Semicolon,
    LBrace,
    RBrace,
    LParen,
    RParen,
}

#[derive(Debug, PartialEq, Clone)]
pub struct LexerError {
    pub msg: String,
    pub line: usize,
    pub col: usize,
}

pub type LexerResult = Result<Token, LexerError>;

#[derive(Debug, Clone)]
pub struct Lexer<Iter: Iterator<Item = char>> {
    iter: Peekable<Iter>,
    line: usize,
    col: usize,
}

impl<Iter: Iterator<Item = char>> Lexer<Iter> {
    pub fn new(iter: impl IntoIterator<Item = char, IntoIter = Iter>) -> Self {
        Self {
            iter: iter.into_iter().peekable(),
            line: 1,
            col: 0,
        }
    }

    pub fn line(&self) -> usize {
        self.line
    }

    pub fn col(&self) -> usize {
        self.col
    }

    pub fn next_token(&mut self) -> Option<LexerResult> {
        self.eat_whitespace();

        if let Some(&peek) = self.iter.peek() {
            match peek {
                'a'..='z' | 'A'..='Z' => Some(Ok(self.lex_identifier_or_keyword())),
                '0'..='9' => Some(Ok(self.lex_numeric_literal())),
                _ => Some(self.try_lex_symbol()),
            }
        } else {
            None
        }
    }

    fn lex_identifier_or_keyword(&mut self) -> Token {
        let ident = self.read_until(|ch| !ch.is_alphanumeric());
        if let Some(keyword) = KEYWORDS.get(&ident[..]) {
            keyword.clone()
        } else {
            Token::Identifier(ident)
        }
    }

    fn lex_numeric_literal(&mut self) -> Token {
        let lit = self.read_until(|ch| !ch.is_numeric());
        Token::Literal(lit)
    }

    fn try_lex_symbol(&mut self) -> LexerResult {
        if self.iter.peek().is_some() {
            lex_symbols!(self,
                ';' => Semicolon,
                '=' => ('=' => Eq, Assign),
                '+' => ('=' => AddAssign, '+' => Increment, Plus),
                '-' => ('=' => DecAssign, '-' => Decrement, Dash),
                '!' => ('=' => Ne, Not),
                '<' => ('=' => Le, Lt),
                '>' => ('=' => Ge, Gt),
                '&' => ('&' => AndAnd, And),
                '|' => ('|' => OrOr, Or),
                '{' => LBrace,
                '}' => RBrace,
                '(' => LParen,
                ')' => RParen,
                ',' => Comma,
                '*' => Star,
                '/' => Slash,
                '%' => Percent,
            )
        } else {
            Err(LexerError {
                msg: "Unexpected end of input".to_string(),
                line: self.line,
                col: self.col,
            })
        }
    }

    fn read_until(&mut self, predicate: impl Fn(char) -> bool) -> String {
        let mut res = String::new();
        while let Some(&ch) = self.iter.peek()
            && !predicate(ch)
        {
            if ch == '\n' {
                self.line += 1;
                self.col = 0;
            } else {
                self.col += 1;
            }
            res.push(ch);
            self.iter.next();
        }
        res
    }

    fn eat_whitespace(&mut self) {
        while let Some(&ch) = self.iter.peek()
            && ch.is_whitespace()
        {
            if ch == '\n' {
                self.line += 1;
                self.col = 0;
            } else {
                self.col += 1;
            }
            self.iter.next();
        }
    }
}

impl<Iter: Iterator<Item = char>> Iterator for Lexer<Iter> {
    type Item = Result<Token, LexerError>;

    fn next(&mut self) -> Option<Self::Item> {
        self.next_token()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_lexes_compound_symbols() {
        let lexer = Lexer::new("== += -= != <= >= && || ++ --".chars());
        let tokens: Vec<LexerResult> = lexer.collect();
        assert_eq!(
            tokens,
            vec![
                Ok(Token::Eq),
                Ok(Token::AddAssign),
                Ok(Token::DecAssign),
                Ok(Token::Ne),
                Ok(Token::Le),
                Ok(Token::Ge),
                Ok(Token::AndAnd),
                Ok(Token::OrOr),
                Ok(Token::Increment),
                Ok(Token::Decrement),
            ]
        );
    }

    #[test]
    fn unexpected_character_reports_line_and_column() {
        let lexer = Lexer::new("let x = 5;\n  @".chars());
        let errors: Vec<LexerError> = lexer.filter_map(|result| result.err()).collect();

        assert_eq!(
            errors,
            vec![LexerError {
                msg: "Unexpected character: @".to_string(),
                line: 2,
                col: 3,
            }]
        );
    }

    #[test]
    fn it_lexes_let_statement() {
        let input = r#"let x = 5;"#;
        let lexer = Lexer::new(input.chars());
        let tokens: Vec<LexerResult> = lexer.collect();
        assert_eq!(
            tokens,
            vec![
                Ok(Token::Let),
                Ok(Token::Identifier("x".to_string())),
                Ok(Token::Assign),
                Ok(Token::Literal("5".to_string())),
                Ok(Token::Semicolon),
            ]
        );
    }

    #[test]
    fn it_lexes_multiple_statements() {
        let input = r#"let x = 5; let y = 10;"#;
        let lexer = Lexer::new(input.chars());
        let tokens: Vec<LexerResult> = lexer.collect();
        assert_eq!(
            tokens,
            vec![
                Ok(Token::Let),
                Ok(Token::Identifier("x".to_string())),
                Ok(Token::Assign),
                Ok(Token::Literal("5".to_string())),
                Ok(Token::Semicolon),
                Ok(Token::Let),
                Ok(Token::Identifier("y".to_string())),
                Ok(Token::Assign),
                Ok(Token::Literal("10".to_string())),
                Ok(Token::Semicolon),
            ]
        );
    }

    #[test]
    fn it_lexes_if_block() {
        let input = r#"if x == 5 { let y = 10; }"#;
        let lexer = Lexer::new(input.chars());
        let tokens: Vec<LexerResult> = lexer.collect();
        assert_eq!(
            tokens,
            vec![
                Ok(Token::If),
                Ok(Token::Identifier("x".to_string())),
                Ok(Token::Eq),
                Ok(Token::Literal("5".to_string())),
                Ok(Token::LBrace),
                Ok(Token::Let),
                Ok(Token::Identifier("y".to_string())),
                Ok(Token::Assign),
                Ok(Token::Literal("10".to_string())),
                Ok(Token::Semicolon),
                Ok(Token::RBrace),
            ]
        );
    }

    #[test]
    fn it_lexes_else_block() {
        let input = r#"if x == 5 { let y = 10; } else { let z = 20; }"#;
        let lexer = Lexer::new(input.chars());
        let tokens: Vec<LexerResult> = lexer.collect();
        assert_eq!(
            tokens,
            vec![
                Ok(Token::If),
                Ok(Token::Identifier("x".to_string())),
                Ok(Token::Eq),
                Ok(Token::Literal("5".to_string())),
                Ok(Token::LBrace),
                Ok(Token::Let),
                Ok(Token::Identifier("y".to_string())),
                Ok(Token::Assign),
                Ok(Token::Literal("10".to_string())),
                Ok(Token::Semicolon),
                Ok(Token::RBrace),
                Ok(Token::Else),
                Ok(Token::LBrace),
                Ok(Token::Let),
                Ok(Token::Identifier("z".to_string())),
                Ok(Token::Assign),
                Ok(Token::Literal("20".to_string())),
                Ok(Token::Semicolon),
                Ok(Token::RBrace),
            ]
        );
    }

    #[test]
    fn it_lexes_function_definition() {
        let input = r#"fn add(x, y) { x + y; }"#;
        let lexer = Lexer::new(input.chars());
        let tokens: Vec<LexerResult> = lexer.collect();
        assert_eq!(
            tokens,
            vec![
                Ok(Token::Fn),
                Ok(Token::Identifier("add".to_string())),
                Ok(Token::LParen),
                Ok(Token::Identifier("x".to_string())),
                Ok(Token::Comma),
                Ok(Token::Identifier("y".to_string())),
                Ok(Token::RParen),
                Ok(Token::LBrace),
                Ok(Token::Identifier("x".to_string())),
                Ok(Token::Plus),
                Ok(Token::Identifier("y".to_string())),
                Ok(Token::Semicolon),
                Ok(Token::RBrace),
            ]
        );
    }

    #[test]
    fn it_lexes_function_call() {
        let input = r#"add(5, 10);"#;
        let lexer = Lexer::new(input.chars());
        let tokens: Vec<LexerResult> = lexer.collect();
        assert_eq!(
            tokens,
            vec![
                Ok(Token::Identifier("add".to_string())),
                Ok(Token::LParen),
                Ok(Token::Literal("5".to_string())),
                Ok(Token::Comma),
                Ok(Token::Literal("10".to_string())),
                Ok(Token::RParen),
                Ok(Token::Semicolon),
            ]
        );
    }

    #[test]
    fn it_lexes_return_statement() {
        let input = r#"return 5;"#;
        let lexer = Lexer::new(input.chars());
        let tokens: Vec<LexerResult> = lexer.collect();
        assert_eq!(
            tokens,
            vec![
                Ok(Token::Return),
                Ok(Token::Literal("5".to_string())),
                Ok(Token::Semicolon),
            ]
        );
    }

    #[test]
    fn it_lexes_all_symbols() {
        let input = r#"= += -= == != < <= > >= + - * / % && || ! ++ --"#;
        let lexer = Lexer::new(input.chars());
        let tokens: Vec<LexerResult> = lexer.collect();
        assert_eq!(
            tokens,
            vec![
                Ok(Token::Assign),
                Ok(Token::AddAssign),
                Ok(Token::DecAssign),
                Ok(Token::Eq),
                Ok(Token::Ne),
                Ok(Token::Lt),
                Ok(Token::Le),
                Ok(Token::Gt),
                Ok(Token::Ge),
                Ok(Token::Plus),
                Ok(Token::Dash),
                Ok(Token::Star),
                Ok(Token::Slash),
                Ok(Token::Percent),
                Ok(Token::AndAnd),
                Ok(Token::OrOr),
                Ok(Token::Not),
                Ok(Token::Increment),
                Ok(Token::Decrement),
            ]
        );
    }
}
