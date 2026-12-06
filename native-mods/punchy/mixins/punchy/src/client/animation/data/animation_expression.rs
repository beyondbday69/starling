//! Port of `punchy.client.animation.data.AnimationExpression`: a small
//! Molang-flavoured arithmetic expression over `query.anim_time`, compiled to
//! a node tree and evaluated per sample.
//!
//! The Java class first tries the Stage 7 API's `Expr.compileKeyframe` and
//! only uses this parser for expressions in the old names. Stage 7 wires
//! exactly that: `compile` first tries `expr::compile_keyframe`; when the
//! program uses new names, the placeholder tree (the parser below over
//! `"0"`) is stored beside the program and `evaluate` delegates to
//! `expr::run`. Old-name expressions keep the parser below, so behaviour
//! on the bundled animation files is identical.

use std::sync::Arc;

/// A compiled animation expression. Cheap to clone (a shared node tree).
#[derive(Clone, Debug)]
pub struct AnimationExpression {
    root: Arc<Node>,
    /// The Stage 7 `Expr` program, when `compile` took the new-name
    /// path (Java's `p32$program`); `evaluate` delegates to it.
    program: Option<crate::client::api::expr::Program>,
    /// Java negates the wrapper, whose `evaluate` delegates — so a
    /// negated new-name expression negates the program's result.
    program_negated: bool,
}

#[derive(Debug)]
enum Node {
    Binary(char, Arc<Node>, Arc<Node>),
    Constant(f64),
    Function(String, Vec<Arc<Node>>),
    Unary(char, Arc<Node>),
    Negated(Arc<Node>),
    AnimTime,
}

impl Node {
    fn eval(&self, anim_time_seconds: f64) -> f64 {
        match self {
            Node::Binary(op, left, right) => {
                let d0 = left.eval(anim_time_seconds);
                let d1 = right.eval(anim_time_seconds);
                match op {
                    '*' => d0 * d1,
                    '+' => d0 + d1,
                    '-' => d0 - d1,
                    '/' => {
                        if d1 == 0.0 {
                            0.0
                        } else {
                            d0 / d1
                        }
                    }
                    _ => 0.0,
                }
            }
            Node::Constant(value) => *value,
            Node::Function(name, args) => {
                let list: Vec<f64> = args.iter().map(|arg| arg.eval(anim_time_seconds)).collect();
                eval_function(name, &list)
            }
            Node::Unary(op, operand) => {
                let d0 = operand.eval(anim_time_seconds);
                if *op == '-' { -d0 } else { d0 }
            }
            Node::Negated(inner) => -inner.eval(anim_time_seconds),
            Node::AnimTime => anim_time_seconds,
        }
    }
}

fn eval_function(name: &str, list: &[f64]) -> f64 {
    let first = list.first().copied();
    match name {
        "sin" => first.map_or(0.0, |v| v.to_radians().sin()),
        "cos" => first.map_or(0.0, |v| v.to_radians().cos()),
        "tan" => first.map_or(0.0, |v| v.to_radians().tan()),
        "abs" => first.map_or(0.0, f64::abs),
        "sqrt" => first.map_or(0.0, |v| v.max(0.0).sqrt()),
        "floor" => first.map_or(0.0, f64::floor),
        "ceil" => first.map_or(0.0, f64::ceil),
        // Java's Math.rint: round half to even.
        "round" => first.map_or(0.0, f64::round_ties_even),
        "min" => list.iter().copied().reduce(f64::min).unwrap_or(0.0),
        "max" => list.iter().copied().reduce(f64::max).unwrap_or(0.0),
        "clamp" => {
            if list.len() < 3 {
                first.unwrap_or(0.0)
            } else {
                list[1].max(list[2].min(list[0]))
            }
        }
        _ => 0.0,
    }
}

impl AnimationExpression {
    /// Compiles `source`; `None` for null/blank/unparseable sources, as in Java.
    /// Java first tries `Expr.compileKeyframe`: a program that uses new
    /// names wins, with the placeholder tree stored beside it.
    pub fn compile(source: &str) -> Option<AnimationExpression> {
        let source = source.trim();
        if source.is_empty() {
            return None;
        }
        if let Some(program) = crate::client::api::expr::compile_keyframe(source) {
            if program.uses_new_names() {
                let mut placeholder = Self::compile_original("0")?;
                placeholder.program = Some(program);
                return Some(placeholder);
            }
        }
        Self::compile_original(source)
    }

    /// The Java `original$compile`: the parser below, for every source.
    fn compile_original(source: &str) -> Option<AnimationExpression> {
        let mut parser = Parser {
            src: source.as_bytes(),
            pos: 0,
        };
        parser.parse().map(|root| AnimationExpression {
            root,
            program: None,
            program_negated: false,
        })
    }

    /// The expression evaluating to `-base`, or `None` for a `None` base.
    pub fn negated(base: Option<&AnimationExpression>) -> Option<AnimationExpression> {
        base.map(|base| AnimationExpression {
            root: Arc::new(Node::Negated(base.root.clone())),
            program: base.program.clone(),
            program_negated: !base.program_negated,
        })
    }

    pub fn evaluate(&self, anim_time_seconds: f64) -> f64 {
        if let Some(program) = &self.program {
            let value = crate::client::api::expr::run(program, anim_time_seconds);
            return if self.program_negated { -value } else { value };
        }
        self.root.eval(anim_time_seconds)
    }
}

/// Recursive-descent parser, a line-for-line port of the Java `Parser`.
struct Parser<'a> {
    src: &'a [u8],
    pos: usize,
}

impl Parser<'_> {
    fn parse(&mut self) -> Option<Arc<Node>> {
        let node = self.parse_expression().ok()?;
        self.skip_ws();
        if self.pos == self.src.len() {
            Some(node)
        } else {
            None
        }
    }

    fn parse_expression(&mut self) -> Result<Arc<Node>, ()> {
        let mut node = self.parse_term()?;
        loop {
            self.skip_ws();
            if self.match_char('+') {
                let right = self.parse_term()?;
                node = Arc::new(Node::Binary('+', node, right));
            } else if self.match_char('-') {
                let right = self.parse_term()?;
                node = Arc::new(Node::Binary('-', node, right));
            } else {
                return Ok(node);
            }
        }
    }

    fn parse_term(&mut self) -> Result<Arc<Node>, ()> {
        let mut node = self.parse_unary()?;
        loop {
            self.skip_ws();
            if self.match_char('*') {
                let right = self.parse_unary()?;
                node = Arc::new(Node::Binary('*', node, right));
            } else if self.match_char('/') {
                let right = self.parse_unary()?;
                node = Arc::new(Node::Binary('/', node, right));
            } else {
                return Ok(node);
            }
        }
    }

    fn parse_unary(&mut self) -> Result<Arc<Node>, ()> {
        self.skip_ws();
        if self.match_char('+') {
            Ok(Arc::new(Node::Unary('+', self.parse_unary()?)))
        } else if self.match_char('-') {
            Ok(Arc::new(Node::Unary('-', self.parse_unary()?)))
        } else {
            self.parse_primary()
        }
    }

    fn parse_primary(&mut self) -> Result<Arc<Node>, ()> {
        self.skip_ws();
        if self.match_char('(') {
            let node = self.parse_expression()?;
            self.expect(')')?;
            return Ok(node);
        }
        if self.peek_number_start() {
            return Ok(Arc::new(Node::Constant(self.parse_number())));
        }
        let Some(identifier) = self.parse_identifier() else {
            return Err(());
        };
        if identifier.is_empty() {
            return Err(());
        }
        let name = normalize_identifier(&identifier);
        self.skip_ws();
        if self.match_char('(') {
            let mut args = Vec::new();
            self.skip_ws();
            if !self.peek(')') {
                loop {
                    args.push(self.parse_expression()?);
                    self.skip_ws();
                    if !self.match_char(',') {
                        break;
                    }
                }
            }
            self.expect(')')?;
            return Ok(Arc::new(Node::Function(name, args)));
        }
        Ok(match name.as_str() {
            "query.anim_time" | "query.animtime" => Arc::new(Node::AnimTime),
            "pi" | "math.pi" => Arc::new(Node::Constant(std::f64::consts::PI)),
            "e" | "math.e" => Arc::new(Node::Constant(std::f64::consts::E)),
            _ => Arc::new(Node::Constant(0.0)),
        })
    }

    fn peek_number_start(&self) -> bool {
        if self.pos >= self.src.len() {
            return false;
        }
        let c = self.src[self.pos];
        c.is_ascii_digit() || c == b'.'
    }

    fn parse_number(&mut self) -> f64 {
        let start = self.pos;
        while self.pos < self.src.len() {
            let c = self.src[self.pos];
            if c.is_ascii_digit() || c == b'.' {
                self.pos += 1;
            } else if (c == b'e' || c == b'E') && self.pos + 1 < self.src.len() {
                self.pos += 1;
                if self.src[self.pos] == b'+' || self.src[self.pos] == b'-' {
                    self.pos += 1;
                }
            } else {
                break;
            }
        }
        std::str::from_utf8(&self.src[start..self.pos])
            .ok()
            .and_then(|text| text.parse::<f64>().ok())
            .unwrap_or(0.0)
    }

    fn parse_identifier(&mut self) -> Option<String> {
        self.skip_ws();
        if self.pos >= self.src.len() {
            return None;
        }
        let first = self.src[self.pos];
        if !first.is_ascii_alphabetic() && first != b'_' {
            return None;
        }
        let start = self.pos;
        self.pos += 1;
        while self.pos < self.src.len() {
            let c = self.src[self.pos];
            if c.is_ascii_alphanumeric() || c == b'_' || c == b'.' {
                self.pos += 1;
            } else {
                break;
            }
        }
        Some(String::from_utf8_lossy(&self.src[start..self.pos]).into_owned())
    }

    fn skip_ws(&mut self) {
        while self.pos < self.src.len() && self.src[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }

    fn match_char(&mut self, c: char) -> bool {
        if self.peek(c) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn peek(&mut self, c: char) -> bool {
        self.skip_ws();
        self.pos < self.src.len() && self.src[self.pos] == c as u8
    }

    fn expect(&mut self, c: char) -> Result<(), ()> {
        if self.match_char(c) { Ok(()) } else { Err(()) }
    }
}

fn normalize_identifier(id: &str) -> String {
    let mut s = id.trim().to_lowercase();
    if let Some(rest) = s.strip_prefix("q.") {
        s = format!("query.{rest}");
    }
    if let Some(rest) = s.strip_prefix("math.") {
        if !rest.is_empty() {
            return rest.to_string();
        }
    }
    s
}
