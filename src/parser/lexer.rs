use crate::parser::ast::{Word, WordPart};

#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    Word(Word),
    Pipe,          // |
    And,           // &&
    Or,            // ||
    Semi,          // ;
    Amp,           // &
    Newline,       // \n
    Lt,            // <
    Gt,            // >
    Dgt,           // >>
    ErrGt,         // 2>
    ErrDgt,        // 2>>
    ErrToOut,      // 2>&1
    BothGt,        // &>
    HereStr,       // <<<
    LParen,        // (
    RParen,        // )
    LBrace,        // {
    RBrace,        // }
}

/// Tokenizes a shell command line into tokens preserving quoting context, escapes,
/// `$VAR` / `${VAR}`, and `$(...)` command substitutions.
pub fn tokenize(input: &str) -> Result<Vec<Token>, String> {
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;
    let mut tokens = Vec::new();

    while i < chars.len() {
        let c = chars[i];

        // Skip horizontal whitespace
        if c == ' ' || c == '\t' || c == '\r' {
            i += 1;
            continue;
        }

        // Comments (only at start of a token)
        if c == '#' {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }

        // Newline
        if c == '\n' {
            tokens.push(Token::Newline);
            i += 1;
            continue;
        }

        // Line continuation backslash+newline
        if c == '\\' && i + 1 < chars.len() && chars[i + 1] == '\n' {
            i += 2;
            continue;
        }

        // Operators
        if c == '|' {
            if peek(&chars, i + 1) == Some('|') {
                tokens.push(Token::Or);
                i += 2;
            } else {
                tokens.push(Token::Pipe);
                i += 1;
            }
            continue;
        }
        if c == '&' {
            if peek(&chars, i + 1) == Some('&') {
                tokens.push(Token::And);
                i += 2;
            } else if peek(&chars, i + 1) == Some('>') {
                tokens.push(Token::BothGt);
                i += 2;
            } else {
                tokens.push(Token::Amp);
                i += 1;
            }
            continue;
        }
        if c == ';' {
            tokens.push(Token::Semi);
            i += 1;
            continue;
        }
        if c == '(' {
            tokens.push(Token::LParen);
            i += 1;
            continue;
        }
        if c == ')' {
            tokens.push(Token::RParen);
            i += 1;
            continue;
        }
        if c == '<' {
            if peek(&chars, i + 1) == Some('<') && peek(&chars, i + 2) == Some('<') {
                tokens.push(Token::HereStr);
                i += 3;
            } else {
                tokens.push(Token::Lt);
                i += 1;
            }
            continue;
        }
        if c == '>' {
            if peek(&chars, i + 1) == Some('>') {
                tokens.push(Token::Dgt);
                i += 2;
            } else {
                tokens.push(Token::Gt);
                i += 1;
            }
            continue;
        }

        // 2>&1, 2>>, 2>
        if c == '2' && peek(&chars, i + 1) == Some('>') {
            if peek(&chars, i + 2) == Some('&') && peek(&chars, i + 3) == Some('1') {
                tokens.push(Token::ErrToOut);
                i += 4;
                continue;
            } else if peek(&chars, i + 2) == Some('>') {
                tokens.push(Token::ErrDgt);
                i += 3;
                continue;
            } else {
                tokens.push(Token::ErrGt);
                i += 2;
                continue;
            }
        }

        // Standalone `{` / `}` (when followed by separator)
        if c == '{' && is_sep_or_end(&chars, i + 1) {
            tokens.push(Token::LBrace);
            i += 1;
            continue;
        }
        if c == '}' && is_sep_or_end(&chars, i + 1) {
            tokens.push(Token::RBrace);
            i += 1;
            continue;
        }

        // Parse a word
        let word = lex_word(&chars, &mut i)?;
        tokens.push(Token::Word(word));
    }

    Ok(tokens)
}

fn peek(chars: &[char], idx: usize) -> Option<char> {
    chars.get(idx).copied()
}

fn is_sep_or_end(chars: &[char], idx: usize) -> bool {
    match peek(chars, idx) {
        None => true,
        Some(' ' | '\t' | '\r' | '\n' | ';' | '|' | '&' | ')' | '(') => true,
        _ => false,
    }
}

fn is_word_break(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\r' | '\n' | '|' | '&' | ';' | '<' | '>' | '(' | ')')
}

fn push_lit(parts: &mut Vec<WordPart>, ch: char) {
    if let Some(WordPart::Literal(s)) = parts.last_mut() {
        s.push(ch);
    } else {
        parts.push(WordPart::Literal(ch.to_string()));
    }
}

fn push_lit_str(parts: &mut Vec<WordPart>, text: &str) {
    if text.is_empty() {
        return;
    }
    if let Some(WordPart::Literal(s)) = parts.last_mut() {
        s.push_str(text);
    } else {
        parts.push(WordPart::Literal(text.to_string()));
    }
}

fn lex_word(chars: &[char], i: &mut usize) -> Result<Word, String> {
    let mut parts = Vec::new();

    while *i < chars.len() {
        let c = chars[*i];
        if is_word_break(c) {
            break;
        }
        match c {
            '\'' => {
                *i += 1;
                let mut buf = String::new();
                let mut closed = false;
                while *i < chars.len() {
                    if chars[*i] == '\'' {
                        *i += 1;
                        closed = true;
                        break;
                    }
                    buf.push(chars[*i]);
                    *i += 1;
                }
                if !closed {
                    return Err("syntax error: unexpected EOF while looking for matching `'`".to_string());
                }
                parts.push(WordPart::SingleQuoted(buf));
            }
            '"' => {
                *i += 1;
                let inner = lex_double_quoted(chars, i)?;
                parts.push(WordPart::DoubleQuoted(inner));
            }
            '\\' => {
                *i += 1;
                if *i >= chars.len() {
                    // Trailing backslash: keep literal
                    push_lit(&mut parts, '\\');
                    break;
                }
                let next = chars[*i];
                if next == '\n' {
                    *i += 1;
                } else if matches!(next, ' ' | '\t' | '"' | '\'' | '\\' | '$' | '`' | '*' | '?' | '[' | ']' | '|' | '&' | ';' | '<' | '>' | '(' | ')' | '#') {
                    // Escape shell metacharacters. Keep SingleQuoted so globbing ignores escaped `*`, `?`, `[`.
                    if matches!(next, '*' | '?' | '[') {
                        parts.push(WordPart::SingleQuoted(next.to_string()));
                    } else {
                        push_lit(&mut parts, next);
                    }
                    *i += 1;
                } else {
                    // On Windows, unescaped backslashes in paths like `C:\Users\me` are common;
                    // preserve the backslash if followed by a regular path char (except standard escapes).
                    push_lit(&mut parts, '\\');
                    push_lit(&mut parts, next);
                    *i += 1;
                }
            }
            '$' => {
                let part = lex_dollar(chars, i)?;
                parts.push(part);
            }
            '`' => {
                let cmd = lex_backtick(chars, i)?;
                parts.push(WordPart::CommandSubst(cmd));
            }
            _ => {
                push_lit(&mut parts, c);
                *i += 1;
            }
        }
    }

    Ok(Word { parts })
}

fn lex_double_quoted(chars: &[char], i: &mut usize) -> Result<Vec<WordPart>, String> {
    let mut parts = Vec::new();
    let mut closed = false;

    while *i < chars.len() {
        let c = chars[*i];
        match c {
            '"' => {
                *i += 1;
                closed = true;
                break;
            }
            '\\' => {
                *i += 1;
                if *i >= chars.len() {
                    push_lit(&mut parts, '\\');
                    break;
                }
                let next = chars[*i];
                match next {
                    '"' | '\\' | '$' | '`' => {
                        push_lit(&mut parts, next);
                        *i += 1;
                    }
                    '\n' => {
                        *i += 1;
                    }
                    _ => {
                        // Keep backslash for Windows paths inside double quotes ("C:\Users\foo")
                        push_lit(&mut parts, '\\');
                        push_lit(&mut parts, next);
                        *i += 1;
                    }
                }
            }
            '$' => {
                let part = lex_dollar(chars, i)?;
                parts.push(part);
            }
            '`' => {
                let cmd = lex_backtick(chars, i)?;
                parts.push(WordPart::CommandSubst(cmd));
            }
            _ => {
                push_lit(&mut parts, c);
                *i += 1;
            }
        }
    }

    if !closed {
        return Err("syntax error: unexpected EOF while looking for matching `\"`".to_string());
    }
    Ok(parts)
}

fn lex_dollar(chars: &[char], i: &mut usize) -> Result<WordPart, String> {
    *i += 1; // skip '$'
    let Some(next) = peek(chars, *i) else {
        return Ok(WordPart::Literal("$".to_string()));
    };

    // $(...)
    if next == '(' {
        *i += 1;
        let cmd = lex_paren_subst(chars, i)?;
        return Ok(WordPart::CommandSubst(cmd));
    }

    // ${VAR}
    if next == '{' {
        *i += 1;
        let mut name = String::new();
        let mut closed = false;
        while *i < chars.len() {
            if chars[*i] == '}' {
                *i += 1;
                closed = true;
                break;
            }
            name.push(chars[*i]);
            *i += 1;
        }
        if !closed || name.is_empty() {
            return Err("syntax error: bad substitution".to_string());
        }
        return Ok(WordPart::Variable(name));
    }

    // Special single-char vars: $?, $$, $#, $@, $*, $0-$9
    if matches!(next, '?' | '$' | '#' | '@' | '*' | '0'..='9') {
        *i += 1;
        return Ok(WordPart::Variable(next.to_string()));
    }

    // Regular $VAR
    if next.is_ascii_alphabetic() || next == '_' {
        let mut name = String::new();
        while *i < chars.len() && (chars[*i].is_ascii_alphanumeric() || chars[*i] == '_') {
            name.push(chars[*i]);
            *i += 1;
        }
        return Ok(WordPart::Variable(name));
    }

    // Literal '$' otherwise
    Ok(WordPart::Literal("$".to_string()))
}

fn lex_paren_subst(chars: &[char], i: &mut usize) -> Result<String, String> {
    let mut depth = 1usize;
    let mut buf = String::new();
    let mut in_single = false;
    let mut in_double = false;

    while *i < chars.len() {
        let c = chars[*i];
        if in_single {
            buf.push(c);
            if c == '\'' {
                in_single = false;
            }
            *i += 1;
            continue;
        }
        if in_double {
            buf.push(c);
            if c == '\\' && *i + 1 < chars.len() {
                *i += 1;
                buf.push(chars[*i]);
            } else if c == '"' {
                in_double = false;
            }
            *i += 1;
            continue;
        }
        match c {
            '\'' => {
                in_single = true;
                buf.push(c);
            }
            '"' => {
                in_double = true;
                buf.push(c);
            }
            '(' => {
                depth += 1;
                buf.push(c);
            }
            ')' => {
                depth -= 1;
                if depth == 0 {
                    *i += 1;
                    return Ok(buf);
                }
                buf.push(c);
            }
            '\\' if *i + 1 < chars.len() => {
                buf.push(c);
                *i += 1;
                buf.push(chars[*i]);
            }
            _ => buf.push(c),
        }
        *i += 1;
    }

    Err("syntax error: unexpected EOF while looking for matching `)`".to_string())
}

fn lex_backtick(chars: &[char], i: &mut usize) -> Result<String, String> {
    *i += 1; // skip opening `
    let mut buf = String::new();
    while *i < chars.len() {
        let c = chars[*i];
        if c == '`' {
            *i += 1;
            return Ok(buf);
        }
        if c == '\\' && *i + 1 < chars.len() {
            *i += 1;
            buf.push(chars[*i]);
            *i += 1;
            continue;
        }
        buf.push(c);
        *i += 1;
    }
    Err("syntax error: unexpected EOF while looking for matching `` ` ``".to_string())
}

#[allow(dead_code)]
fn _unused_lit_str() {
    let mut v = Vec::new();
    push_lit_str(&mut v, "");
}
