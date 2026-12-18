use winux::parser::ast::{Command, ListOp, RedirKind, WordPart};
use winux::parser::lexer::{tokenize, Token};
use winux::parser::parse;

#[test]
fn tokenize_quotes_and_escapes() {
    let toks = tokenize(r#"echo 'hello $USER' "hi $USER" a\ b"#).unwrap();
    assert_eq!(toks.len(), 4);
    match &toks[1] {
        Token::Word(w) => assert_eq!(w.parts, vec![WordPart::SingleQuoted("hello $USER".into())]),
        _ => panic!("expected single-quoted word"),
    }
    match &toks[2] {
        Token::Word(w) => assert!(matches!(&w.parts[0], WordPart::DoubleQuoted(_))),
        _ => panic!("expected double-quoted word"),
    }
    match &toks[3] {
        Token::Word(w) => assert_eq!(w.raw_text(), "a b"),
        _ => panic!("expected escaped space word"),
    }
}

#[test]
fn tokenize_operators() {
    let toks = tokenize("cmd1 | cmd2 > out.txt 2>&1 && cmd3 || cmd4; cmd5 &").unwrap();
    assert!(toks.contains(&Token::Pipe));
    assert!(toks.contains(&Token::Gt));
    assert!(toks.contains(&Token::ErrToOut));
    assert!(toks.contains(&Token::And));
    assert!(toks.contains(&Token::Or));
    assert!(toks.contains(&Token::Semi));
    assert!(toks.contains(&Token::Amp));
}

#[test]
fn tokenize_var_and_command_subst() {
    let toks = tokenize("echo $HOME ${USER} $(pwd)").unwrap();
    match &toks[1] {
        Token::Word(w) => assert_eq!(w.parts, vec![WordPart::Variable("HOME".into())]),
        _ => panic!("expected $HOME"),
    }
    match &toks[2] {
        Token::Word(w) => assert_eq!(w.parts, vec![WordPart::Variable("USER".into())]),
        _ => panic!("expected ${{USER}}"),
    }
    match &toks[3] {
        Token::Word(w) => assert_eq!(w.parts, vec![WordPart::CommandSubst("pwd".into())]),
        _ => panic!("expected $(pwd)"),
    }
}

#[test]
fn tokenize_unclosed_quote_errors() {
    assert!(tokenize("echo 'unclosed").is_err());
    assert!(tokenize("echo \"unclosed").is_err());
    assert!(tokenize("echo $(pwd").is_err());
}

#[test]
fn parse_pipeline_and_list() {
    let stmts = parse("cat a.txt | grep foo > out.txt && echo ok || echo fail").unwrap();
    assert_eq!(stmts.len(), 1);
    assert_eq!(stmts[0].first.commands.len(), 2);
    assert_eq!(stmts[0].rest.len(), 2);
    assert_eq!(stmts[0].rest[0].0, ListOp::And);
    assert_eq!(stmts[0].rest[1].0, ListOp::Or);

    match &stmts[0].first.commands[1] {
        Command::Simple(sc) => {
            assert_eq!(sc.redirs.len(), 1);
            assert_eq!(sc.redirs[0].kind, RedirKind::StdoutWrite);
        }
        _ => panic!("expected simple command"),
    }
}

#[test]
fn parse_control_flow() {
    let stmts = parse("if [ -f a ]; then echo yes; else echo no; fi").unwrap();
    assert!(matches!(stmts[0].first.commands[0], Command::If { .. }));

    let stmts = parse("for x in 1 2 3; do echo $x; done").unwrap();
    assert!(matches!(stmts[0].first.commands[0], Command::For { .. }));

    let stmts = parse("while true; do break; done").unwrap();
    assert!(matches!(stmts[0].first.commands[0], Command::While { .. }));

    let stmts = parse("greet() { echo hi $1; }").unwrap();
    assert!(matches!(stmts[0].first.commands[0], Command::FunctionDef { .. }));
}

#[test]
fn parse_windows_paths_preserved() {
    let toks = tokenize(r#"cat C:\Users\me\file.txt"#).unwrap();
    match &toks[1] {
        Token::Word(w) => assert_eq!(w.raw_text(), r"C:\Users\me\file.txt"),
        _ => panic!("expected path word"),
    }
}
