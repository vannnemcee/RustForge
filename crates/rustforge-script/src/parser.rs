//! Recursive-descent parser for ForgeScript (`.rf`).

use crate::ast::{
    BinaryOp, ExportDecl, Expr, FnDecl, ScriptError, ScriptProgram, ScriptResult, ScriptValue,
    Stmt, UnaryOp,
};
use crate::lexer::{Token, TokenKind, tokenize};

/// Parses ForgeScript source text into a validated [`ScriptProgram`] AST.
///
/// # Errors
///
/// Returns [`ScriptError::Lex`] or [`ScriptError::Parse`] with a 1-based line number.
pub fn parse_script(source: &str) -> ScriptResult<ScriptProgram> {
    let tokens = tokenize(source)?;
    let mut parser = Parser { tokens, pos: 0 };
    parser.parse_program()
}

/// Parses a pre-tokenized stream and returns the exact offending token `(line, col, len)` on error.
///
/// # Errors
///
/// Returns `(ScriptError, col, len)` when parsing fails.
pub fn parse_tokens_with_span(tokens: Vec<Token>) -> Result<ScriptProgram, (ScriptError, usize, usize)> {
    let mut parser = Parser { tokens, pos: 0 };
    match parser.parse_program() {
        Ok(program) => Ok(program),
        Err(err) => {
            let tok = parser.peek();
            Err((err, tok.col, tok.len.max(1)))
        }
    }
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> &Token {
        self.tokens
            .get(self.pos)
            .unwrap_or_else(|| self.tokens.last().expect("EOF token"))
    }

    fn peek_next(&self) -> Option<&Token> {
        self.tokens.get(self.pos + 1)
    }

    fn advance(&mut self) -> Token {
        let tok = self.peek().clone();
        if self.pos + 1 < self.tokens.len() {
            self.pos += 1;
        }
        tok
    }

    fn check(&self, expected: &TokenKind) -> bool {
        &self.peek().kind == expected
    }

    fn match_kind(&mut self, expected: &TokenKind) -> bool {
        if self.check(expected) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn consume_optional_semicolon(&mut self) {
        while self.match_kind(&TokenKind::Semicolon) {}
    }

    fn expect(&mut self, expected: &TokenKind, label: &str) -> ScriptResult<Token> {
        if self.check(expected) {
            Ok(self.advance())
        } else {
            let tok = self.peek();
            Err(ScriptError::Parse {
                line: tok.line,
                message: format!("expected {label}, found {:?}", tok.kind),
            })
        }
    }

    fn expect_ident(&mut self, label: &str) -> ScriptResult<(String, usize)> {
        let tok = self.peek().clone();
        if let TokenKind::Ident(name) = tok.kind {
            self.advance();
            Ok((name, tok.line))
        } else {
            Err(ScriptError::Parse {
                line: tok.line,
                message: format!("expected {label}, found {:?}", tok.kind),
            })
        }
    }

    fn parse_program(&mut self) -> ScriptResult<ScriptProgram> {
        let mut program = ScriptProgram::default();
        while !self.check(&TokenKind::Eof) {
            self.consume_optional_semicolon();
            if self.check(&TokenKind::Eof) {
                break;
            }
            match self.peek().kind {
                TokenKind::Export => {
                    program.exports.push(self.parse_export()?);
                }
                TokenKind::Fn => {
                    program.functions.push(self.parse_fn()?);
                }
                _ => {
                    let tok = self.peek();
                    return Err(ScriptError::Parse {
                        line: tok.line,
                        message: "expected top-level `export var ...` or `fn name(...) { ... }`"
                            .to_owned(),
                    });
                }
            }
        }
        Ok(program)
    }

    fn parse_export(&mut self) -> ScriptResult<ExportDecl> {
        let export_tok = self.advance();
        if !self.match_kind(&TokenKind::Var) && !self.match_kind(&TokenKind::Let) {
            return Err(ScriptError::Parse {
                line: self.peek().line,
                message: "expected `var` or `let` after `export`".to_owned(),
            });
        }
        let (name, _) = self.expect_ident("exported variable name")?;
        self.expect(&TokenKind::Eq, "`=`")?;

        let default_value = match self.peek().kind.clone() {
            TokenKind::Minus => {
                self.advance();
                if let TokenKind::Number(n) = self.peek().kind {
                    self.advance();
                    ScriptValue::Number(-n)
                } else {
                    return Err(ScriptError::Parse {
                        line: self.peek().line,
                        message: "expected number after `-` in export default".to_owned(),
                    });
                }
            }
            TokenKind::Number(n) => {
                self.advance();
                ScriptValue::Number(n)
            }
            TokenKind::True => {
                self.advance();
                ScriptValue::Bool(true)
            }
            TokenKind::False => {
                self.advance();
                ScriptValue::Bool(false)
            }
            TokenKind::Str(s) => {
                self.advance();
                ScriptValue::Str(s)
            }
            _ => {
                return Err(ScriptError::Parse {
                    line: self.peek().line,
                    message: "export default must be a number, bool, or string literal".to_owned(),
                });
            }
        };
        self.consume_optional_semicolon();

        Ok(ExportDecl {
            name,
            default_value,
            line: export_tok.line,
        })
    }

    fn parse_fn(&mut self) -> ScriptResult<FnDecl> {
        let fn_tok = self.advance();
        let (name, _) = self.expect_ident("function name")?;
        self.expect(&TokenKind::LParen, "`(`")?;
        let mut params = Vec::new();
        if !self.check(&TokenKind::RParen) {
            loop {
                let (param, _) = self.expect_ident("parameter name")?;
                params.push(param);
                if !self.match_kind(&TokenKind::Comma) {
                    break;
                }
            }
        }
        self.expect(&TokenKind::RParen, "`)`")?;
        let body = self.parse_block()?;
        Ok(FnDecl {
            name,
            params,
            body,
            line: fn_tok.line,
        })
    }

    fn parse_block(&mut self) -> ScriptResult<Vec<Stmt>> {
        self.expect(&TokenKind::LBrace, "`{`")?;
        let mut stmts = Vec::new();
        while !self.check(&TokenKind::RBrace) && !self.check(&TokenKind::Eof) {
            self.consume_optional_semicolon();
            if self.check(&TokenKind::RBrace) || self.check(&TokenKind::Eof) {
                break;
            }
            stmts.push(self.parse_stmt()?);
        }
        self.expect(&TokenKind::RBrace, "`}`")?;
        Ok(stmts)
    }

    fn parse_stmt(&mut self) -> ScriptResult<Stmt> {
        match self.peek().kind.clone() {
            TokenKind::Let | TokenKind::Var => {
                let kw = self.advance();
                let (name, _) = self.expect_ident("variable name")?;
                self.expect(&TokenKind::Eq, "`=`")?;
                let value = self.parse_expr()?;
                self.consume_optional_semicolon();
                Ok(Stmt::Let {
                    name,
                    value,
                    line: kw.line,
                })
            }
            TokenKind::If => {
                let kw = self.advance();
                let condition = self.parse_expr()?;
                let then_branch = self.parse_block()?;
                let else_branch = if self.match_kind(&TokenKind::Else) {
                    if self.check(&TokenKind::If) {
                        vec![self.parse_stmt()?]
                    } else {
                        self.parse_block()?
                    }
                } else {
                    Vec::new()
                };
                Ok(Stmt::If {
                    condition,
                    then_branch,
                    else_branch,
                    line: kw.line,
                })
            }
            TokenKind::While => {
                let kw = self.advance();
                let condition = self.parse_expr()?;
                let body = self.parse_block()?;
                Ok(Stmt::While {
                    condition,
                    body,
                    line: kw.line,
                })
            }
            TokenKind::Return => {
                let kw = self.advance();
                let value = if self.check(&TokenKind::RBrace)
                    || self.check(&TokenKind::Semicolon)
                    || self.check(&TokenKind::Eof)
                {
                    None
                } else {
                    Some(self.parse_expr()?)
                };
                self.consume_optional_semicolon();
                Ok(Stmt::Return {
                    value,
                    line: kw.line,
                })
            }
            TokenKind::SelfKw => {
                let save_pos = self.pos;
                let kw = self.advance();
                if self.match_kind(&TokenKind::Dot) {
                    let (prop, _) = self.expect_ident("self property name")?;
                    if self.match_kind(&TokenKind::Eq) {
                        let value = self.parse_expr()?;
                        self.consume_optional_semicolon();
                        return Ok(Stmt::SetSelfProp {
                            prop,
                            value,
                            line: kw.line,
                        });
                    }
                }
                self.pos = save_pos;
                let expr = self.parse_expr()?;
                let line = expr.line();
                self.consume_optional_semicolon();
                Ok(Stmt::Expr { expr, line })
            }
            TokenKind::Ident(name)
                if self.peek_next().is_some_and(|t| t.kind == TokenKind::Eq) =>
            {
                let tok = self.advance();
                self.advance(); // `=`
                let value = self.parse_expr()?;
                self.consume_optional_semicolon();
                Ok(Stmt::Assign {
                    name,
                    value,
                    line: tok.line,
                })
            }
            _ => {
                let expr = self.parse_expr()?;
                let line = expr.line();
                self.consume_optional_semicolon();
                Ok(Stmt::Expr { expr, line })
            }
        }
    }

    fn parse_expr(&mut self) -> ScriptResult<Expr> {
        self.parse_or()
    }

    fn parse_or(&mut self) -> ScriptResult<Expr> {
        let mut expr = self.parse_and()?;
        while self.check(&TokenKind::OrOr) {
            let tok = self.advance();
            let right = self.parse_and()?;
            expr = Expr::Binary {
                op: BinaryOp::Or,
                left: Box::new(expr),
                right: Box::new(right),
                line: tok.line,
            };
        }
        Ok(expr)
    }

    fn parse_and(&mut self) -> ScriptResult<Expr> {
        let mut expr = self.parse_equality()?;
        while self.check(&TokenKind::AndAnd) {
            let tok = self.advance();
            let right = self.parse_equality()?;
            expr = Expr::Binary {
                op: BinaryOp::And,
                left: Box::new(expr),
                right: Box::new(right),
                line: tok.line,
            };
        }
        Ok(expr)
    }

    fn parse_equality(&mut self) -> ScriptResult<Expr> {
        let mut expr = self.parse_comparison()?;
        loop {
            let op = match self.peek().kind {
                TokenKind::EqEq => BinaryOp::Eq,
                TokenKind::BangEq => BinaryOp::Neq,
                _ => break,
            };
            let tok = self.advance();
            let right = self.parse_comparison()?;
            expr = Expr::Binary {
                op,
                left: Box::new(expr),
                right: Box::new(right),
                line: tok.line,
            };
        }
        Ok(expr)
    }

    fn parse_comparison(&mut self) -> ScriptResult<Expr> {
        let mut expr = self.parse_term()?;
        loop {
            let op = match self.peek().kind {
                TokenKind::Lt => BinaryOp::Lt,
                TokenKind::Lte => BinaryOp::Lte,
                TokenKind::Gt => BinaryOp::Gt,
                TokenKind::Gte => BinaryOp::Gte,
                _ => break,
            };
            let tok = self.advance();
            let right = self.parse_term()?;
            expr = Expr::Binary {
                op,
                left: Box::new(expr),
                right: Box::new(right),
                line: tok.line,
            };
        }
        Ok(expr)
    }

    fn parse_term(&mut self) -> ScriptResult<Expr> {
        let mut expr = self.parse_factor()?;
        loop {
            let op = match self.peek().kind {
                TokenKind::Plus => BinaryOp::Add,
                TokenKind::Minus => BinaryOp::Sub,
                _ => break,
            };
            let tok = self.advance();
            let right = self.parse_factor()?;
            expr = Expr::Binary {
                op,
                left: Box::new(expr),
                right: Box::new(right),
                line: tok.line,
            };
        }
        Ok(expr)
    }

    fn parse_factor(&mut self) -> ScriptResult<Expr> {
        let mut expr = self.parse_unary()?;
        loop {
            let op = match self.peek().kind {
                TokenKind::Star => BinaryOp::Mul,
                TokenKind::Slash => BinaryOp::Div,
                TokenKind::Percent => BinaryOp::Mod,
                _ => break,
            };
            let tok = self.advance();
            let right = self.parse_unary()?;
            expr = Expr::Binary {
                op,
                left: Box::new(expr),
                right: Box::new(right),
                line: tok.line,
            };
        }
        Ok(expr)
    }

    fn parse_unary(&mut self) -> ScriptResult<Expr> {
        match self.peek().kind {
            TokenKind::Minus => {
                let tok = self.advance();
                let expr = self.parse_unary()?;
                Ok(Expr::Unary {
                    op: UnaryOp::Neg,
                    expr: Box::new(expr),
                    line: tok.line,
                })
            }
            TokenKind::Bang => {
                let tok = self.advance();
                let expr = self.parse_unary()?;
                Ok(Expr::Unary {
                    op: UnaryOp::Not,
                    expr: Box::new(expr),
                    line: tok.line,
                })
            }
            _ => self.parse_primary(),
        }
    }

    fn parse_primary(&mut self) -> ScriptResult<Expr> {
        let tok = self.peek().clone();
        match tok.kind {
            TokenKind::Number(n) => {
                self.advance();
                Ok(Expr::Literal {
                    value: ScriptValue::Number(n),
                    line: tok.line,
                })
            }
            TokenKind::True => {
                self.advance();
                Ok(Expr::Literal {
                    value: ScriptValue::Bool(true),
                    line: tok.line,
                })
            }
            TokenKind::False => {
                self.advance();
                Ok(Expr::Literal {
                    value: ScriptValue::Bool(false),
                    line: tok.line,
                })
            }
            TokenKind::Null => {
                self.advance();
                Ok(Expr::Literal {
                    value: ScriptValue::Null,
                    line: tok.line,
                })
            }
            TokenKind::Str(s) => {
                self.advance();
                Ok(Expr::Literal {
                    value: ScriptValue::Str(s),
                    line: tok.line,
                })
            }
            TokenKind::SelfKw => {
                self.advance();
                self.expect(&TokenKind::Dot, "`.` after `self`")?;
                let (prop, prop_line) = self.expect_ident("property name after `self.`")?;
                Ok(Expr::GetSelfProp {
                    prop,
                    line: prop_line,
                })
            }
            TokenKind::Ident(name) => {
                self.advance();
                if self.match_kind(&TokenKind::LParen) {
                    let mut args = Vec::new();
                    if !self.check(&TokenKind::RParen) {
                        loop {
                            args.push(self.parse_expr()?);
                            if !self.match_kind(&TokenKind::Comma) {
                                break;
                            }
                        }
                    }
                    self.expect(&TokenKind::RParen, "`)`")?;
                    Ok(Expr::Call {
                        callee: name,
                        args,
                        line: tok.line,
                    })
                } else {
                    Ok(Expr::Ident {
                        name,
                        line: tok.line,
                    })
                }
            }
            TokenKind::LParen => {
                self.advance();
                let expr = self.parse_expr()?;
                self.expect(&TokenKind::RParen, "`)`")?;
                Ok(expr)
            }
            other => Err(ScriptError::Parse {
                line: tok.line,
                message: format!("unexpected token {other:?} in expression"),
            }),
        }
    }
}
