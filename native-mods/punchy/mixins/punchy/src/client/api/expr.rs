//! Port of `punchy.client.api.Expr`: the full Punchy expression
//! language — arithmetic, comparisons (`< <= > >= == !=`), boolean
//! logic (`&& || !`, values mode only), the extended function set
//! (`lerp`, `smoothstep`, `step`, `sign`, `mod`, `pow`, `exp`,
//! `select` on top of the base Molang set), `variable.*` / `v.*`
//! reads, item reads (`variable.main_hand.*` / `variable.off_hand.*`)
//! and `query.*` reads beyond `query.anim_time`.
//!
//! ## The seam for `animation_expression.rs` (Stage 1 model)
//!
//! Java's `AnimationExpression.compile(source)` is:
//!
//! ```text
//! program = Expr.compileKeyframe(source)          // values=false, quiet
//! if program != null && program.usesNewNames():
//!     expr = original$compile("0")                // placeholder tree
//!     expr.p32$program = program                  // evaluate() delegates
//!     return expr
//! return original$compile(source)
//! ```
//!
//! and `evaluate(t)` is `p32$program != null ? Expr.run(program, t)
//! : root.eval(t)`. The integrator wires the port the same way:
//!
//! 1. In `AnimationExpression::compile`, first call
//!    [`compile_keyframe`]. When it returns `Some(program)` with
//!    `program.uses_new_names() == true`, build the expression from
//!    the placeholder tree (the port's `compile("0")`) and store the
//!    program alongside it (the port's `p32$program` equivalent —
//!    e.g. an `Option<expr::Program>` field on `AnimationExpression`).
//! 2. In `evaluate(anim_time_seconds)`, when that field is set,
//!    return [`run`]`(&program, anim_time_seconds)`; otherwise the
//!    existing tree evaluation. `negated` keeps working unchanged
//!    (Java negates the wrapper, whose `evaluate` delegates).
//!
//! `compile_keyframe` never logs (Java's `quiet`); [`compile`] (the
//! values-mode entry the condition language uses) logs each bad
//! source once, as Java's `note`.
//!
//! ## Evaluation context (variables / queries / items)
//!
//! Java's slot reads sample global state (`Values.Slot`s fed by the
//! `Variables` / `Queries` ports, item values by `ItemValues`).
//! Those samplers are a parallel Stage 7 group, so evaluation here
//! takes them as a context:
//!
//! - [`Program::eval_with`]`(t, &EvalContext)` — explicit context.
//! - [`Program::eval`]`(t)` — the thread-local context installed by
//!   [`install_readers`]; with none installed every read is 0, which
//!   is Java's value for a slot that was never fed.
//!
//! Context keys: a `variable.<ns>.<rest>` read reaches the slot
//! reader under the colon form `"<ns>:<rest>"` (Java's
//! `Variables.slotFor` name); a `query.<name>` read under
//! `"q.<name>"` (the `Values.Slot` name `Queries` builds). Item reads
//! reach the item reader under the colon form with the hand flag.
//! Unknown `query.*` names compile to the constant 0 at parse time
//! (Java's `Queries.slot` returns null), using the known-name table
//! below; `query.effect.<ns>.<name>` is always a valid read.

use std::cell::RefCell;
use std::collections::HashSet;
use std::sync::Arc;

/// Java's `Queries.NAMES`: the `query.*` reads this Punchy knows.
pub const KNOWN_QUERIES: &[&str] = &[
    "animation_speed",
    "is_first_person",
    "health",
    "max_health",
    "health_fraction",
    "food",
    "saturation",
    "air_fraction",
    "armor",
    "frozen",
    "experience_level",
    "experience_progress",
    "ground_speed",
    "vertical_speed",
    "walk_distance",
    "yaw_speed",
    "head_x_rotation",
    "fall_distance",
    "is_on_ground",
    "is_sneaking",
    "is_sprinting",
    "is_swimming",
    "is_in_water",
    "is_in_water_or_rain",
    "is_on_fire",
    "is_riding",
    "is_gliding",
    "is_using_item",
    "use_progress",
    "use_time",
    "attack_cooldown",
    "attack_speed",
    "main_hand_durability",
    "off_hand_durability",
    "main_hand_count",
    "off_hand_count",
    "selected_slot",
    "light_level",
    "rain_level",
    "thunder_level",
    "time_of_day",
    "moon_phase",
];

/// The readers a [`Program`] samples against (see the module docs).
#[derive(Clone, Default)]
pub struct EvalContext {
    /// Slot reads by canonical slot name (`"ns:name"` for variables,
    /// `"q.name"` for queries); absent reads are 0.
    pub slot: Option<Arc<dyn Fn(&str) -> f64>>,
    /// Item reads: `(colon name, main_hand)`; absent reads are 0.
    pub item: Option<Arc<dyn Fn(&str, bool) -> f64>>,
}

impl EvalContext {
    fn slot(&self, name: &str) -> f64 {
        self.slot.as_ref().map_or(0.0, |read| read(name))
    }

    fn item(&self, name: &str, main_hand: bool) -> f64 {
        self.item.as_ref().map_or(0.0, |read| read(name, main_hand))
    }
}

thread_local! {
    static READERS: RefCell<EvalContext> = RefCell::new(EvalContext::default());
    static NOTED: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
}

/// Install the thread's slot/item readers (Java's global `Values`
/// sampling, made explicit). The integrator calls this once the
/// `Variables` / `Queries` / `ItemValues` ports are live.
pub fn install_readers(context: EvalContext) {
    READERS.with(|readers| *readers.borrow_mut() = context);
}

fn thread_context() -> EvalContext {
    READERS.with(|readers| readers.borrow().clone())
}

/// A compiled expression (Java's `Expr.Program`). Cheap to clone.
#[derive(Clone, Debug)]
pub struct Program {
    root: Arc<Node>,
    uses_new_names: bool,
}

impl Program {
    /// Java's `Program.eval(animTime)`: NaN / infinite results read 0.
    pub fn eval(&self, anim_time: f64) -> f64 {
        self.eval_with(anim_time, &thread_context())
    }

    /// [`Program::eval`] against an explicit context.
    pub fn eval_with(&self, anim_time: f64, context: &EvalContext) -> f64 {
        let value = self.root.eval(anim_time, context);
        if value.is_nan() || value.is_infinite() {
            0.0
        } else {
            value
        }
    }

    /// Java's `Compiled.eval()`: evaluation at time 0.
    pub fn eval0(&self) -> f64 {
        self.eval(0.0)
    }

    /// Java's `Program.test()`.
    pub fn test(&self) -> bool {
        self.eval(0.0) != 0.0
    }

    /// Java's `Program.test()` against an explicit context.
    pub fn test_with(&self, context: &EvalContext) -> bool {
        self.eval_with(0.0, context) != 0.0
    }

    /// Java's `Program.usesNewNames()`: the source used a new-name
    /// read (`variable.*`, `query.*` beyond `anim_time`) or one of
    /// the new functions (`lerp` … `select`).
    pub fn uses_new_names(&self) -> bool {
        self.uses_new_names
    }
}

impl Program {
    /// Java's `Expr.compile` (see the free [`compile`]).
    pub fn compile(source: &str) -> Option<Program> {
        compile(source)
    }

    /// Java's `Expr.compileKeyframe` (see the free
    /// [`compile_keyframe`]).
    pub fn compile_keyframe(source: &str) -> Option<Program> {
        compile_keyframe(source)
    }
}

/// Java's `Expr.compile`: values mode (comparisons and logic on),
/// bad sources logged once.
pub fn compile(source: &str) -> Option<Program> {
    parse(source, true, false)
}

/// Java's `Expr.compileKeyframe`: keyframe mode (arithmetic only —
/// no comparisons or logic), bad sources silent.
pub fn compile_keyframe(source: &str) -> Option<Program> {
    parse(source, false, true)
}

/// Java's `Expr.run(program, animTime)`.
pub fn run(program: &Program, anim_time: f64) -> f64 {
    program.eval(anim_time)
}

fn parse(source: &str, values: bool, quiet: bool) -> Option<Program> {
    let source = source.trim();
    if source.is_empty() {
        return None;
    }
    let mut parser = Parser {
        src: source.as_bytes(),
        pos: 0,
        values,
        uses_new: false,
    };
    match parser.parse_all() {
        Ok(Some(root)) => Some(Program {
            root,
            uses_new_names: parser.uses_new,
        }),
        Ok(None) => {
            if !quiet {
                note(source, "cannot be read");
            }
            None
        }
        Err(message) => {
            if !quiet {
                note(source, &message);
            }
            None
        }
    }
}

/// Java's `note`: warn once per distinct source, capped at 200.
fn note(text: &str, why: &str) {
    NOTED.with(|noted| {
        let mut noted = noted.borrow_mut();
        if noted.insert(text.to_string()) && noted.len() < 200 {
            log::warn!("Punchy: the expression '{text}' {why}, so it is not used");
        }
    });
}

#[derive(Debug)]
enum Node {
    AnimTime,
    Bin(char, Arc<Node>, Arc<Node>),
    /// Comparison/logic op codes, Java's `Cmp` constants 0..=7.
    Cmp(u8, Arc<Node>, Arc<Node>),
    Const(f64),
    /// Function code, Java's `Fn` constants 0..=19.
    Fn(u8, Vec<Arc<Node>>),
    ItemRead(String, bool),
    Neg(Arc<Node>),
    Not(Arc<Node>),
    SlotRead(String),
}

impl Node {
    fn eval(&self, t: f64, context: &EvalContext) -> f64 {
        match self {
            Node::AnimTime => t,
            Node::Bin(op, left, right) => {
                let d0 = left.eval(t, context);
                let d1 = right.eval(t, context);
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
            Node::Cmp(op, left, right) => {
                let d0 = left.eval(t, context);
                let truth = match op {
                    6 => d0 != 0.0 && right.eval(t, context) != 0.0,
                    7 => d0 != 0.0 || right.eval(t, context) != 0.0,
                    _ => {
                        let d1 = right.eval(t, context);
                        match op {
                            0 => d0 < d1,
                            1 => d0 <= d1,
                            2 => d0 > d1,
                            3 => d0 >= d1,
                            4 => (d0 - d1).abs() < 1.0e-9,
                            _ => (d0 - d1).abs() >= 1.0e-9,
                        }
                    }
                };
                if truth { 1.0 } else { 0.0 }
            }
            Node::Const(value) => *value,
            Node::Fn(code, args) => eval_fn(*code, args, t, context),
            Node::ItemRead(name, main_hand) => context.item(name, *main_hand),
            Node::Neg(inner) => -inner.eval(t, context),
            Node::Not(inner) => {
                if inner.eval(t, context) == 0.0 {
                    1.0
                } else {
                    0.0
                }
            }
            Node::SlotRead(name) => context.slot(name),
        }
    }
}

fn arg(args: &[Arc<Node>], i: usize, t: f64, context: &EvalContext) -> f64 {
    args.get(i).map_or(0.0, |node| node.eval(t, context))
}

#[allow(clippy::too_many_arguments)]
fn eval_fn(code: u8, args: &[Arc<Node>], t: f64, context: &EvalContext) -> f64 {
    // Java returns 0 for the one-argument functions called with none.
    if code <= 7 && args.is_empty() {
        return 0.0;
    }
    match code {
        0 => arg(args, 0, t, context).to_radians().sin(),
        1 => arg(args, 0, t, context).to_radians().cos(),
        2 => arg(args, 0, t, context).to_radians().tan(),
        3 => arg(args, 0, t, context).abs(),
        4 => arg(args, 0, t, context).max(0.0).sqrt(),
        5 => arg(args, 0, t, context).floor(),
        6 => arg(args, 0, t, context).ceil(),
        // Java's Math.rint: round half to even.
        7 => arg(args, 0, t, context).round_ties_even(),
        8 => {
            if args.is_empty() {
                0.0
            } else {
                args.iter()
                    .map(|node| node.eval(t, context))
                    .reduce(f64::min)
                    .unwrap_or(0.0)
            }
        }
        9 => {
            if args.is_empty() {
                0.0
            } else {
                args.iter()
                    .map(|node| node.eval(t, context))
                    .reduce(f64::max)
                    .unwrap_or(0.0)
            }
        }
        10 => {
            if args.len() < 3 {
                arg(args, 0, t, context)
            } else {
                let value = arg(args, 0, t, context);
                let lo = arg(args, 1, t, context);
                let hi = arg(args, 2, t, context);
                lo.max(hi.min(value))
            }
        }
        11 => {
            let a = arg(args, 0, t, context);
            let b = arg(args, 1, t, context);
            a + (b - a) * arg(args, 2, t, context)
        }
        12 => {
            let edge0 = arg(args, 0, t, context);
            let edge1 = arg(args, 1, t, context);
            let x = arg(args, 2, t, context);
            if edge1 == edge0 {
                if x < edge0 { 0.0 } else { 1.0 }
            } else {
                let u = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
                u * u * (3.0 - 2.0 * u)
            }
        }
        13 => {
            if arg(args, 1, t, context) < arg(args, 0, t, context) {
                0.0
            } else {
                1.0
            }
        }
        14 => {
            let value = arg(args, 0, t, context);
            if value > 0.0 {
                1.0
            } else if value < 0.0 {
                -1.0
            } else {
                0.0
            }
        }
        15 => {
            let a = arg(args, 0, t, context);
            let b = arg(args, 1, t, context);
            if b == 0.0 {
                0.0
            } else {
                a - b * (a / b).floor()
            }
        }
        16 => {
            let value = arg(args, 0, t, context).powf(arg(args, 1, t, context));
            if value.is_nan() || value.is_infinite() {
                0.0
            } else {
                value
            }
        }
        17 => {
            let value = arg(args, 0, t, context).exp();
            if value.is_infinite() { 0.0 } else { value }
        }
        18 => {
            if arg(args, 0, t, context) != 0.0 {
                arg(args, 1, t, context)
            } else {
                arg(args, 2, t, context)
            }
        }
        _ => {
            for node in args {
                node.eval(t, context);
            }
            0.0
        }
    }
}

/// Java's `Fn.codeOf`.
fn fn_code(name: &str) -> u8 {
    match name {
        "sin" => 0,
        "cos" => 1,
        "tan" => 2,
        "abs" => 3,
        "sqrt" => 4,
        "floor" => 5,
        "ceil" => 6,
        "round" => 7,
        "min" => 8,
        "max" => 9,
        "clamp" => 10,
        "lerp" => 11,
        "smoothstep" => 12,
        "step" => 13,
        "sign" => 14,
        "mod" => 15,
        "pow" => 16,
        "exp" => 17,
        "select" => 18,
        _ => 19,
    }
}

/// Recursive-descent parser, a line-for-line port of the Java `Parser`.
struct Parser<'a> {
    src: &'a [u8],
    pos: usize,
    values: bool,
    uses_new: bool,
}

impl Parser<'_> {
    fn parse_all(&mut self) -> Result<Option<Arc<Node>>, String> {
        let node = if self.values {
            self.parse_or()?
        } else {
            self.parse_sum()?
        };
        self.skip_ws();
        Ok(if self.pos == self.src.len() {
            Some(node)
        } else {
            None
        })
    }

    fn parse_or(&mut self) -> Result<Arc<Node>, String> {
        let mut node = self.parse_and()?;
        loop {
            self.skip_ws();
            if !self.match_pair(b'|', b'|') {
                return Ok(node);
            }
            let right = self.parse_and()?;
            node = Arc::new(Node::Cmp(7, node, right));
        }
    }

    fn parse_and(&mut self) -> Result<Arc<Node>, String> {
        let mut node = self.parse_equality()?;
        loop {
            self.skip_ws();
            if !self.match_pair(b'&', b'&') {
                return Ok(node);
            }
            let right = self.parse_equality()?;
            node = Arc::new(Node::Cmp(6, node, right));
        }
    }

    fn parse_equality(&mut self) -> Result<Arc<Node>, String> {
        let mut node = self.parse_relation()?;
        loop {
            self.skip_ws();
            if self.match_pair(b'=', b'=') {
                let right = self.parse_relation()?;
                node = Arc::new(Node::Cmp(4, node, right));
            } else if self.match_pair(b'!', b'=') {
                let right = self.parse_relation()?;
                node = Arc::new(Node::Cmp(5, node, right));
            } else {
                return Ok(node);
            }
        }
    }

    fn parse_relation(&mut self) -> Result<Arc<Node>, String> {
        let mut node = self.parse_sum()?;
        loop {
            self.skip_ws();
            if self.match_pair(b'<', b'=') {
                let right = self.parse_sum()?;
                node = Arc::new(Node::Cmp(1, node, right));
            } else if self.match_pair(b'>', b'=') {
                let right = self.parse_sum()?;
                node = Arc::new(Node::Cmp(3, node, right));
            } else if self.peek_is_single(b'<') {
                self.pos += 1;
                let right = self.parse_sum()?;
                node = Arc::new(Node::Cmp(0, node, right));
            } else if self.peek_is_single(b'>') {
                self.pos += 1;
                let right = self.parse_sum()?;
                node = Arc::new(Node::Cmp(2, node, right));
            } else {
                return Ok(node);
            }
        }
    }

    fn parse_sum(&mut self) -> Result<Arc<Node>, String> {
        let mut node = self.parse_term()?;
        loop {
            self.skip_ws();
            if self.match_char(b'+') {
                let right = self.parse_term()?;
                node = Arc::new(Node::Bin('+', node, right));
            } else if self.match_char(b'-') {
                let right = self.parse_term()?;
                node = Arc::new(Node::Bin('-', node, right));
            } else {
                return Ok(node);
            }
        }
    }

    fn parse_term(&mut self) -> Result<Arc<Node>, String> {
        let mut node = self.parse_unary()?;
        loop {
            self.skip_ws();
            if self.match_char(b'*') {
                let right = self.parse_unary()?;
                node = Arc::new(Node::Bin('*', node, right));
            } else if self.match_char(b'/') {
                let right = self.parse_unary()?;
                node = Arc::new(Node::Bin('/', node, right));
            } else {
                return Ok(node);
            }
        }
    }

    fn parse_unary(&mut self) -> Result<Arc<Node>, String> {
        self.skip_ws();
        if self.match_char(b'+') {
            self.parse_unary()
        } else if self.match_char(b'-') {
            Ok(Arc::new(Node::Neg(self.parse_unary()?)))
        } else if self.values && self.peek_is_single(b'!') {
            self.pos += 1;
            Ok(Arc::new(Node::Not(self.parse_unary()?)))
        } else {
            self.parse_primary()
        }
    }

    fn parse_primary(&mut self) -> Result<Arc<Node>, String> {
        self.skip_ws();
        if self.match_char(b'(') {
            let node = if self.values {
                self.parse_or()?
            } else {
                self.parse_sum()?
            };
            self.expect(b')')?;
            return Ok(node);
        }
        if self.peek_number_start() {
            return Ok(Arc::new(Node::Const(self.parse_number())));
        }
        let Some(identifier) = self.parse_identifier() else {
            return Err(format!("is not an expression at position {}", self.pos));
        };
        if identifier.is_empty() {
            return Err(format!("is not an expression at position {}", self.pos));
        }
        let name = normalize(&identifier);
        self.skip_ws();
        if !self.match_char(b'(') {
            return Ok(self.name(&name));
        }
        let mut args = Vec::new();
        self.skip_ws();
        if !self.peek(b')') {
            loop {
                args.push(if self.values {
                    self.parse_or()?
                } else {
                    self.parse_sum()?
                });
                self.skip_ws();
                if !self.match_char(b',') {
                    break;
                }
            }
        }
        self.expect(b')')?;
        let code = fn_code(&name);
        if (11..=18).contains(&code) {
            self.uses_new = true;
        }
        Ok(Arc::new(Node::Fn(code, args)))
    }

    /// Java's `Parser.name`: a bare identifier's node.
    fn name(&mut self, name: &str) -> Arc<Node> {
        if name == "query.anim_time" || name == "query.animtime" {
            return Arc::new(Node::AnimTime);
        }
        if name == "pi" || name == "math.pi" {
            return Arc::new(Node::Const(std::f64::consts::PI));
        }
        if name == "e" || name == "math.e" {
            return Arc::new(Node::Const(std::f64::consts::E));
        }
        if let Some(rest) = name
            .strip_prefix("variable.")
            .or_else(|| name.strip_prefix("v."))
        {
            self.uses_new = true;
            if let Some(item) = rest.strip_prefix("main_hand.") {
                return match colon(item) {
                    Some(key) => Arc::new(Node::ItemRead(key, true)),
                    None => Arc::new(Node::Const(0.0)),
                };
            }
            if let Some(item) = rest.strip_prefix("off_hand.") {
                return match colon(item) {
                    Some(key) => Arc::new(Node::ItemRead(key, false)),
                    None => Arc::new(Node::Const(0.0)),
                };
            }
            return match colon(rest) {
                Some(key) => Arc::new(Node::SlotRead(key)),
                None => Arc::new(Node::Const(0.0)),
            };
        }
        if let Some(query) = name.strip_prefix("query.") {
            self.uses_new = true;
            return match query_slot_name(query) {
                Some(slot) => Arc::new(Node::SlotRead(slot)),
                None => Arc::new(Node::Const(0.0)),
            };
        }
        Arc::new(Node::Const(0.0))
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

    fn match_char(&mut self, c: u8) -> bool {
        if self.peek(c) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn peek(&mut self, c: u8) -> bool {
        self.skip_ws();
        self.pos < self.src.len() && self.src[self.pos] == c
    }

    fn match_pair(&mut self, a: u8, b: u8) -> bool {
        if self.pos + 1 < self.src.len() && self.src[self.pos] == a && self.src[self.pos + 1] == b {
            self.pos += 2;
            true
        } else {
            false
        }
    }

    fn peek_is_single(&self, c: u8) -> bool {
        self.pos < self.src.len() && self.src[self.pos] == c
    }

    fn expect(&mut self, c: u8) -> Result<(), String> {
        if self.match_char(c) {
            Ok(())
        } else {
            Err(format!("misses '{}' at position {}", c as char, self.pos))
        }
    }
}

/// Java's `Parser.colon`: the first `.` becomes `:`, or `None` when
/// there is no interior dot.
fn colon(dotted: &str) -> Option<String> {
    let i = dotted.find('.')?;
    if i == 0 || i == dotted.len() - 1 {
        return None;
    }
    Some(format!("{}:{}", &dotted[..i], &dotted[i + 1..]))
}

/// The slot name a `query.<name>` read samples, or `None` when
/// `Queries.slot` would refuse it (unknown name): `"q.<name>"` for a
/// known query, `"q.effect.<ns>.<name>"` for an effect read.
fn query_slot_name(query: &str) -> Option<String> {
    if KNOWN_QUERIES.contains(&query) {
        return Some(format!("q.{query}"));
    }
    if let Some(effect) = query.strip_prefix("effect.") {
        // Java validates the effect id's colon form exists.
        if colon(effect).is_some() {
            return Some(format!("q.{query}"));
        }
    }
    None
}

fn normalize(id: &str) -> String {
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
