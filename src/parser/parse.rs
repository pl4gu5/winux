use crate::parser::ast::{
    Command, ListOp, Pipeline, Redir, RedirKind, SimpleCommand, Statement, Word,
};
use crate::parser::lexer::Token;

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    fn new(tokens: Vec<Token>) -> Self {
        Self { tokens, pos: 0 }
    }

    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn peek_n(&self, n: usize) -> Option<&Token> {
        self.tokens.get(self.pos + n)
    }

    fn next(&mut self) -> Option<Token> {
        if self.pos < self.tokens.len() {
            let t = self.tokens[self.pos].clone();
            self.pos += 1;
            Some(t)
        } else {
            None
        }
    }

    fn skip_newlines(&mut self) {
        while matches!(self.peek(), Some(Token::Newline)) {
            self.pos += 1;
        }
    }

    fn skip_seps(&mut self) {
        while matches!(self.peek(), Some(Token::Newline | Token::Semi)) {
            self.pos += 1;
        }
    }

    fn peek_keyword(&self, kw: &str) -> bool {
        matches!(self.peek(), Some(Token::Word(w)) if w.is_literal_keyword(kw))
    }

    fn is_end_keyword(&self) -> bool {
        matches!(
            self.peek(),
            Some(Token::RParen | Token::RBrace)
        ) || self.peek_keyword("fi")
            || self.peek_keyword("else")
            || self.peek_keyword("elif")
            || self.peek_keyword("then")
            || self.peek_keyword("done")
            || self.peek_keyword("do")
    }

    fn parse_list(&mut self, stop_on_end_kw: bool) -> Result<Vec<Statement>, String> {
        let mut stmts = Vec::new();
        loop {
            self.skip_seps();
            if self.peek().is_none() {
                break;
            }
            if stop_on_end_kw && self.is_end_keyword() {
                break;
            }
            let stmt = self.parse_statement()?;
            stmts.push(stmt);
            match self.peek() {
                Some(Token::Semi | Token::Newline) => {
                    self.pos += 1;
                }
                None => break,
                Some(_) if stop_on_end_kw && self.is_end_keyword() => break,
                Some(tok) => {
                    return Err(format!("syntax error near unexpected token `{:?}`", tok));
                }
            }
        }
        Ok(stmts)
    }

    fn parse_statement(&mut self) -> Result<Statement, String> {
        let first = self.parse_pipeline()?;
        let mut rest = Vec::new();
        while let Some(op) = match self.peek() {
            Some(Token::And) => Some(ListOp::And),
            Some(Token::Or) => Some(ListOp::Or),
            _ => None,
        } {
            self.pos += 1;
            self.skip_newlines();
            let pipe = self.parse_pipeline()?;
            rest.push((op, pipe));
        }

        let background = if matches!(self.peek(), Some(Token::Amp)) {
            self.pos += 1;
            true
        } else {
            false
        };

        let raw = format_statement_summary(&first);
        Ok(Statement {
            first,
            rest,
            background,
            raw,
        })
    }

    fn parse_pipeline(&mut self) -> Result<Pipeline, String> {
        let negated = if self.peek_keyword("!") {
            self.pos += 1;
            true
        } else {
            false
        };

        let mut commands = Vec::new();
        commands.push(self.parse_command()?);

        while matches!(self.peek(), Some(Token::Pipe)) {
            self.pos += 1;
            self.skip_newlines();
            commands.push(self.parse_command()?);
        }

        Ok(Pipeline { negated, commands })
    }

    fn parse_command(&mut self) -> Result<Command, String> {
        if self.peek_keyword("if") {
            return self.parse_if();
        }
        if self.peek_keyword("for") {
            return self.parse_for();
        }
        if self.peek_keyword("while") {
            return self.parse_while(false);
        }
        if self.peek_keyword("until") {
            return self.parse_while(true);
        }
        if self.peek_keyword("function") {
            return self.parse_function_kw();
        }
        if matches!(self.peek(), Some(Token::LParen)) {
            self.pos += 1;
            let body = self.parse_list(true)?;
            if !matches!(self.next(), Some(Token::RParen)) {
                return Err("syntax error: expected `)`".to_string());
            }
            let redirs = self.parse_trailing_redirs()?;
            return Ok(Command::Subshell { body, redirs });
        }
        if matches!(self.peek(), Some(Token::LBrace)) {
            self.pos += 1;
            let body = self.parse_list(true)?;
            if !matches!(self.next(), Some(Token::RBrace)) {
                return Err("syntax error: expected `}`".to_string());
            }
            let redirs = self.parse_trailing_redirs()?;
            return Ok(Command::Group { body, redirs });
        }

        // Check `name() { ... }` function definition syntax
        if let Some(Token::Word(w)) = self.peek() {
            if matches!(self.peek_n(1), Some(Token::LParen))
                && matches!(self.peek_n(2), Some(Token::RParen))
            {
                let name = w.raw_text();
                self.pos += 3;
                self.skip_newlines();
                let body = self.parse_function_body()?;
                return Ok(Command::FunctionDef { name, body });
            }
        }

        self.parse_simple_command()
    }

    fn parse_function_kw(&mut self) -> Result<Command, String> {
        self.pos += 1; // skip `function`
        let name = match self.next() {
            Some(Token::Word(w)) => w.raw_text(),
            _ => return Err("syntax error: expected function name".to_string()),
        };
        if matches!(self.peek(), Some(Token::LParen)) && matches!(self.peek_n(1), Some(Token::RParen)) {
            self.pos += 2;
        }
        self.skip_newlines();
        let body = self.parse_function_body()?;
        Ok(Command::FunctionDef { name, body })
    }

    fn parse_function_body(&mut self) -> Result<Vec<Statement>, String> {
        if !matches!(self.next(), Some(Token::LBrace)) {
            return Err("syntax error: expected `{` for function body".to_string());
        }
        let body = self.parse_list(true)?;
        if !matches!(self.next(), Some(Token::RBrace)) {
            return Err("syntax error: expected `}` closing function body".to_string());
        }
        Ok(body)
    }

    fn parse_if(&mut self) -> Result<Command, String> {
        self.pos += 1; // skip `if`
        let mut branches = Vec::new();

        let cond = self.parse_list(true)?;
        self.expect_keyword("then")?;
        let body = self.parse_list(true)?;
        branches.push((cond, body));

        while self.peek_keyword("elif") {
            self.pos += 1;
            let cond = self.parse_list(true)?;
            self.expect_keyword("then")?;
            let body = self.parse_list(true)?;
            branches.push((cond, body));
        }

        let else_body = if self.peek_keyword("else") {
            self.pos += 1;
            Some(self.parse_list(true)?)
        } else {
            None
        };

        self.expect_keyword("fi")?;
        let redirs = self.parse_trailing_redirs()?;
        Ok(Command::If {
            branches,
            else_body,
            redirs,
        })
    }

    fn parse_for(&mut self) -> Result<Command, String> {
        self.pos += 1; // skip `for`
        let var = match self.next() {
            Some(Token::Word(w)) => w.raw_text(),
            _ => return Err("syntax error: expected variable name after `for`".to_string()),
        };

        let mut words = Vec::new();
        self.skip_newlines();
        if self.peek_keyword("in") {
            self.pos += 1;
            while let Some(Token::Word(w)) = self.peek() {
                if w.is_literal_keyword("do") {
                    break;
                }
                words.push(w.clone());
                self.pos += 1;
            }
        } else {
            // Default `for x; do` iterates over `"$@"`
            words.push(Word {
                parts: vec![crate::parser::ast::WordPart::Variable("@".to_string())],
            });
        }

        self.skip_seps();
        self.expect_keyword("do")?;
        let body = self.parse_list(true)?;
        self.expect_keyword("done")?;
        let redirs = self.parse_trailing_redirs()?;
        Ok(Command::For {
            var,
            words,
            body,
            redirs,
        })
    }

    fn parse_while(&mut self, until: bool) -> Result<Command, String> {
        self.pos += 1; // skip `while`/`until`
        let cond = self.parse_list(true)?;
        self.expect_keyword("do")?;
        let body = self.parse_list(true)?;
        self.expect_keyword("done")?;
        let redirs = self.parse_trailing_redirs()?;
        Ok(Command::While {
            cond,
            body,
            until,
            redirs,
        })
    }

    fn expect_keyword(&mut self, kw: &str) -> Result<(), String> {
        self.skip_seps();
        if self.peek_keyword(kw) {
            self.pos += 1;
            Ok(())
        } else {
            Err(format!("syntax error: expected `{}`", kw))
        }
    }

    fn parse_redir(&mut self) -> Result<Option<Redir>, String> {
        let kind = match self.peek() {
            Some(Token::Lt) => RedirKind::Stdin,
            Some(Token::Gt) => RedirKind::StdoutWrite,
            Some(Token::Dgt) => RedirKind::StdoutAppend,
            Some(Token::ErrGt) => RedirKind::StderrWrite,
            Some(Token::ErrDgt) => RedirKind::StderrAppend,
            Some(Token::ErrToOut) => {
                self.pos += 1;
                return Ok(Some(Redir {
                    kind: RedirKind::StderrToOut,
                    target: Word::simple(""),
                }));
            }
            Some(Token::BothGt) => RedirKind::BothWrite,
            Some(Token::HereStr) => RedirKind::HereString,
            _ => return Ok(None),
        };
        self.pos += 1;
        let target = match self.next() {
            Some(Token::Word(w)) => w,
            _ => return Err("syntax error near unexpected redirection token".to_string()),
        };
        Ok(Some(Redir { kind, target }))
    }

    fn parse_trailing_redirs(&mut self) -> Result<Vec<Redir>, String> {
        let mut redirs = Vec::new();
        while let Some(r) = self.parse_redir()? {
            redirs.push(r);
        }
        Ok(redirs)
    }

    fn parse_simple_command(&mut self) -> Result<Command, String> {
        let mut assignments = Vec::new();
        let mut args = Vec::new();
        let mut redirs = Vec::new();

        loop {
            if let Some(r) = self.parse_redir()? {
                redirs.push(r);
                continue;
            }
            match self.peek() {
                Some(Token::Word(w)) => {
                    if args.is_empty() && w.is_literal_keyword("fi") {
                        return Err("syntax error near unexpected token `fi`".to_string());
                    }
                    let word = w.clone();
                    self.pos += 1;
                    if args.is_empty() {
                        if let Some((name, val)) = word.as_assignment() {
                            assignments.push((name, val));
                            continue;
                        }
                    }
                    args.push(word);
                }
                _ => break,
            }
        }

        if assignments.is_empty() && args.is_empty() && redirs.is_empty() {
            return Err("syntax error: empty command".to_string());
        }

        Ok(Command::Simple(SimpleCommand {
            assignments,
            args,
            redirs,
        }))
    }
}

fn format_statement_summary(pipe: &Pipeline) -> String {
    pipe.commands
        .iter()
        .map(|cmd| match cmd {
            Command::Simple(sc) => sc
                .args
                .iter()
                .map(|a| a.raw_text())
                .collect::<Vec<_>>()
                .join(" "),
            Command::If { .. } => "if ... fi".to_string(),
            Command::For { var, .. } => format!("for {} ... done", var),
            Command::While { until, .. } => {
                if *until {
                    "until ... done".to_string()
                } else {
                    "while ... done".to_string()
                }
            }
            Command::FunctionDef { name, .. } => format!("{}()", name),
            Command::Subshell { .. } => "(...)".to_string(),
            Command::Group { .. } => "{ ... }".to_string(),
        })
        .collect::<Vec<_>>()
        .join(" | ")
}

/// Parses a complete command line or script string into statements.
pub fn parse(input: &str) -> Result<Vec<Statement>, String> {
    let tokens = crate::parser::lexer::tokenize(input)?;
    let mut parser = Parser::new(tokens);
    parser.parse_list(false)
}
