/// A piece of a shell word before expansion.
/// Keeping quote context allows precise variable expansion and unquoted-only globbing.
#[derive(Debug, Clone, PartialEq)]
pub enum WordPart {
    Literal(String),
    SingleQuoted(String),
    DoubleQuoted(Vec<WordPart>),
    Variable(String),       // $VAR or ${VAR} or $?, $1, etc.
    CommandSubst(String),   // $(...) raw inner command text
}

/// A word composed of one or more parts (e.g., `foo"$BAR"*.txt`).
#[derive(Debug, Clone, PartialEq)]
pub struct Word {
    pub parts: Vec<WordPart>,
}

impl Word {
    pub fn simple(s: impl Into<String>) -> Self {
        Self {
            parts: vec![WordPart::Literal(s.into())],
        }
    }

    pub fn raw_text(&self) -> String {
        let mut s = String::new();
        for p in &self.parts {
            match p {
                WordPart::Literal(t) | WordPart::SingleQuoted(t) => s.push_str(t),
                WordPart::DoubleQuoted(inner) => {
                    let w = Word { parts: inner.clone() };
                    s.push_str(&w.raw_text());
                }
                WordPart::Variable(v) => {
                    s.push('$');
                    s.push_str(v);
                }
                WordPart::CommandSubst(cmd) => {
                    s.push_str("$(");
                    s.push_str(cmd);
                    s.push(')');
                }
            }
        }
        s
    }

    pub fn is_literal_keyword(&self, kw: &str) -> bool {
        self.parts.len() == 1
            && matches!(&self.parts[0], WordPart::Literal(s) if s == kw)
    }

    pub fn as_assignment(&self) -> Option<(String, Word)> {
        let first = match self.parts.first()? {
            WordPart::Literal(s) => s,
            _ => return None,
        };
        let eq_pos = first.find('=')?;
        let name = &first[..eq_pos];
        if !is_valid_var_name(name) {
            return None;
        }
        let mut rest_parts = Vec::new();
        let after_eq = &first[eq_pos + 1..];
        if !after_eq.is_empty() {
            rest_parts.push(WordPart::Literal(after_eq.to_string()));
        }
        rest_parts.extend(self.parts[1..].iter().cloned());
        Some((name.to_string(), Word { parts: rest_parts }))
    }
}

pub fn is_valid_var_name(s: &str) -> bool {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first.is_ascii_alphabetic() || first == '_') {
        return false;
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

#[derive(Debug, Clone, PartialEq)]
pub enum RedirKind {
    Stdin,         // <
    StdoutWrite,   // >
    StdoutAppend,  // >>
    StderrWrite,   // 2>
    StderrAppend,  // 2>>
    StderrToOut,   // 2>&1
    BothWrite,     // &>
    HereString,    // <<<
}

#[derive(Debug, Clone, PartialEq)]
pub struct Redir {
    pub kind: RedirKind,
    pub target: Word,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SimpleCommand {
    pub assignments: Vec<(String, Word)>,
    pub args: Vec<Word>,
    pub redirs: Vec<Redir>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Simple(SimpleCommand),
    If {
        branches: Vec<(Vec<Statement>, Vec<Statement>)>, // (cond, body)
        else_body: Option<Vec<Statement>>,
        redirs: Vec<Redir>,
    },
    For {
        var: String,
        words: Vec<Word>,
        body: Vec<Statement>,
        redirs: Vec<Redir>,
    },
    While {
        cond: Vec<Statement>,
        body: Vec<Statement>,
        until: bool,
        redirs: Vec<Redir>,
    },
    FunctionDef {
        name: String,
        body: Vec<Statement>,
    },
    Subshell {
        body: Vec<Statement>,
        redirs: Vec<Redir>,
    },
    Group {
        body: Vec<Statement>,
        redirs: Vec<Redir>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Pipeline {
    pub negated: bool,
    pub commands: Vec<Command>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ListOp {
    And, // &&
    Or,  // ||
}

#[derive(Debug, Clone, PartialEq)]
pub struct Statement {
    pub first: Pipeline,
    pub rest: Vec<(ListOp, Pipeline)>,
    pub background: bool,
    pub raw: String,
}
