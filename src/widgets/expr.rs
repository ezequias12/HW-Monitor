//! Calculations that a skin makes with its data. They come from third parties:
//! whatever they say, they are read and evaluated within fixed limits.
use super::value::{Data, Key};

/// Characters of a calculation.
const MAX_TEXT: usize = 1000;
/// Parentheses, calls and signs inside of each other.
const MAX_DEPTH: usize = 32;
const MAX_NODES: usize = 256;
/// Differences that `==` ignores, such as that of `0.1 + 0.2` and `0.3`.
const TOLERANCE: f64 = 1e-9;

/// The nodes refer to others by position and always come after them, so that
/// the last one is the whole calculation.
#[derive(Clone, Debug, PartialEq)]
pub struct Expr(Vec<Node>);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Node {
    Number(f64),
    Key(Key),
    Unary(Unary, usize),
    Binary(Binary, usize, usize),
    /// Value, low and high.
    Clamp(usize, usize, usize),
    /// Condition, yes and no.
    If(usize, usize, usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Unary {
    Minus,
    Not,
    Round,
    Floor,
    Ceil,
    Abs,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Binary {
    Or,
    And,
    Equal,
    Different,
    Less,
    LessOrEqual,
    Greater,
    GreaterOrEqual,
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
    Min,
    Max,
}

/// Sign, precedence and operation. `<=` and `>=` go before the signs that they
/// begin with.
const OPERATORS: [(&str, u8, Binary); 13] = [
    ("||", 0, Binary::Or),
    ("&&", 1, Binary::And),
    ("==", 2, Binary::Equal),
    ("!=", 2, Binary::Different),
    ("<=", 3, Binary::LessOrEqual),
    (">=", 3, Binary::GreaterOrEqual),
    ("<", 3, Binary::Less),
    (">", 3, Binary::Greater),
    ("+", 4, Binary::Add),
    ("-", 4, Binary::Subtract),
    ("*", 5, Binary::Multiply),
    ("/", 5, Binary::Divide),
    ("%", 5, Binary::Remainder),
];

impl Expr {
    /// Errors are in Spanish and leave the location to the caller.
    pub fn parse(text: &str) -> Result<Self, String> {
        if text.chars().nth(MAX_TEXT).is_some() {
            return Err(invalid(format!("supera los {MAX_TEXT} caracteres")));
        }
        let mut parser = Parser {
            rest: text,
            nodes: Vec::new(),
            depth: 0,
        };
        parser.binary(0)?;
        match parser.peek() {
            Some(c) => Err(unexpected(c)),
            None => Ok(Self(parser.nodes)),
        }
    }

    /// `None` if some datum it needs is missing or the result is not finite.
    pub fn value(&self, data: &Data) -> Option<f64> {
        self.node(self.0.len() - 1, data)
    }

    pub fn keys(&self) -> impl Iterator<Item = Key> + '_ {
        self.0.iter().filter_map(|node| match node {
            Node::Key(key) => Some(*key),
            _ => None,
        })
    }

    /// The datum, when the expression is nothing else.
    pub fn key(&self) -> Option<Key> {
        match self.0[..] {
            [Node::Key(key)] => Some(key),
            _ => None,
        }
    }

    /// Each node is used once, so the limit of nodes also bounds the recursion.
    fn node(&self, at: usize, data: &Data) -> Option<f64> {
        let value = |at| self.node(at, data);
        let truth = |yes| f64::from(u8::from(yes));
        let result = match self.0[at] {
            Node::Number(number) => number,
            Node::Key(key) => key.number(data)?,
            Node::Unary(operation, x) => {
                let x = value(x)?;
                match operation {
                    Unary::Minus => -x,
                    Unary::Not => truth(x == 0.),
                    Unary::Round => x.round(),
                    Unary::Floor => x.floor(),
                    Unary::Ceil => x.ceil(),
                    Unary::Abs => x.abs(),
                }
            }
            // These two do not need the second value when the first decides.
            Node::Binary(Binary::Or, a, b) => truth(value(a)? != 0. || value(b)? != 0.),
            Node::Binary(Binary::And, a, b) => truth(value(a)? != 0. && value(b)? != 0.),
            Node::Binary(operation, a, b) => {
                let (a, b) = (value(a)?, value(b)?);
                match operation {
                    Binary::Or | Binary::And => unreachable!("handled above"),
                    Binary::Equal => truth((a - b).abs() <= TOLERANCE),
                    Binary::Different => truth((a - b).abs() > TOLERANCE),
                    Binary::Less => truth(a < b),
                    Binary::LessOrEqual => truth(a <= b),
                    Binary::Greater => truth(a > b),
                    Binary::GreaterOrEqual => truth(a >= b),
                    Binary::Add => a + b,
                    Binary::Subtract => a - b,
                    Binary::Multiply => a * b,
                    Binary::Divide => a / b,
                    Binary::Remainder => a % b,
                    Binary::Min => a.min(b),
                    Binary::Max => a.max(b),
                }
            }
            Node::Clamp(x, low, high) => {
                let (x, low, high) = (value(x)?, value(low)?, value(high)?);
                // `f64::clamp` panics with the limits the other way round.
                if low > high {
                    return None;
                }
                x.clamp(low, high)
            }
            Node::If(condition, yes, no) => value(if value(condition)? != 0. { yes } else { no })?,
        };
        // Divisions by zero end here.
        Some(result).filter(|v| v.is_finite())
    }
}

impl From<Key> for Expr {
    fn from(key: Key) -> Self {
        Self(vec![Node::Key(key)])
    }
}

fn invalid(why: impl std::fmt::Display) -> String {
    format!("cálculo inválido: {why}")
}

fn unexpected(c: char) -> String {
    invalid(format!("no se esperaba `{c}`"))
}

/// Every method that reads a value returns the position of its node.
struct Parser<'a> {
    rest: &'a str,
    nodes: Vec<Node>,
    depth: usize,
}

impl<'a> Parser<'a> {
    /// Drops the spaces and returns the next character, which stays in `rest`.
    fn peek(&mut self) -> Option<char> {
        self.rest = self.rest.trim_start();
        self.rest.chars().next()
    }

    fn skip(&mut self, sign: char) -> bool {
        let found = self.peek() == Some(sign);
        if found {
            self.rest = &self.rest[sign.len_utf8()..];
        }
        found
    }

    /// Takes the characters that belong to a word.
    fn word(&mut self, belongs: impl Fn(char) -> bool) -> &'a str {
        let end = self.rest.find(|c| !belongs(c)).unwrap_or(self.rest.len());
        let (word, rest) = self.rest.split_at(end);
        self.rest = rest;
        word
    }

    fn push(&mut self, node: Node) -> Result<usize, String> {
        if self.nodes.len() == MAX_NODES {
            return Err(invalid(format!(
                "supera los {MAX_NODES} valores y operaciones"
            )));
        }
        self.nodes.push(node);
        Ok(self.nodes.len() - 1)
    }

    /// The only way to go into something nested, which keeps the stack bounded.
    fn nested(&mut self, read: fn(&mut Self) -> Result<usize, String>) -> Result<usize, String> {
        if self.depth == MAX_DEPTH {
            return Err(invalid(format!("supera los {MAX_DEPTH} niveles")));
        }
        self.depth += 1;
        let node = read(self);
        self.depth -= 1;
        node
    }

    /// Operators of this precedence or higher.
    fn binary(&mut self, lowest: u8) -> Result<usize, String> {
        let mut left = self.operand()?;
        loop {
            self.peek();
            let operator = OPERATORS
                .iter()
                .find(|(sign, ..)| self.rest.starts_with(sign));
            let Some((sign, level, operation)) = operator.filter(|(_, level, _)| *level >= lowest)
            else {
                return Ok(left);
            };
            self.rest = &self.rest[sign.len()..];
            let right = self.binary(level + 1)?;
            left = self.push(Node::Binary(*operation, left, right))?;
        }
    }

    fn operand(&mut self) -> Result<usize, String> {
        let first = self.peek().ok_or_else(|| invalid("falta un valor"))?;
        match first {
            '-' | '!' => {
                self.skip(first);
                let x = self.nested(Self::operand)?;
                let operation = if first == '-' {
                    Unary::Minus
                } else {
                    Unary::Not
                };
                self.push(Node::Unary(operation, x))
            }
            '(' => {
                self.skip(first);
                let inside = self.nested(|p| p.binary(0))?;
                self.close()?;
                Ok(inside)
            }
            '0'..='9' => {
                let digits = self.word(|c| c.is_ascii_digit() || c == '.');
                let number = digits.parse().ok().filter(|n: &f64| n.is_finite());
                match number {
                    // Rust also admits `1.`, skins do not.
                    Some(number) if !digits.ends_with('.') => self.push(Node::Number(number)),
                    _ => Err(invalid(format!("número incorrecto `{digits}`"))),
                }
            }
            'a'..='z' | 'A'..='Z' => {
                let name = self.word(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.'));
                if self.skip('(') {
                    self.call(name)
                } else {
                    self.push(Node::Key(Key::numeric(name)?))
                }
            }
            _ => Err(unexpected(first)),
        }
    }

    /// The end of a parenthesis.
    fn close(&mut self) -> Result<(), String> {
        if self.skip(')') {
            return Ok(());
        }
        Err(match self.peek() {
            Some(c) => unexpected(c),
            None => invalid("falta cerrar un paréntesis"),
        })
    }

    /// A function, from its first argument.
    fn call(&mut self, name: &str) -> Result<usize, String> {
        let takes = match name {
            "min" | "max" => "1 valor o más",
            "round" | "floor" | "ceil" | "abs" => "1 valor",
            "clamp" | "if" => "3 valores",
            _ => return Err(format!("función desconocida `{name}`")),
        };
        let mut list = Vec::new();
        if !self.skip(')') {
            list.push(self.nested(|p| p.binary(0))?);
            while self.skip(',') {
                list.push(self.nested(|p| p.binary(0))?);
            }
            self.close()?;
        }
        let node = match (name, &list[..]) {
            ("min" | "max", &[first, ref others @ ..]) => {
                let operation = if name == "min" {
                    Binary::Min
                } else {
                    Binary::Max
                };
                return others.iter().try_fold(first, |best, other| {
                    self.push(Node::Binary(operation, best, *other))
                });
            }
            ("round", &[x]) => Node::Unary(Unary::Round, x),
            ("floor", &[x]) => Node::Unary(Unary::Floor, x),
            ("ceil", &[x]) => Node::Unary(Unary::Ceil, x),
            ("abs", &[x]) => Node::Unary(Unary::Abs, x),
            ("clamp", &[x, low, high]) => Node::Clamp(x, low, high),
            ("if", &[condition, yes, no]) => Node::If(condition, yes, no),
            _ => return Err(invalid(format!("`{name}` lleva {takes}"))),
        };
        self.push(node)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        metrics::{Metric, Reading},
        settings::Settings,
        sources::Live,
        state::State,
        widgets::value::{Clock, Power},
    };
    use std::time::Instant;

    /// With the load of the processor at 60 and the other metrics missing.
    fn value(text: &str) -> Option<f64> {
        let mut state = State::new();
        state.readings[Metric::CpuLoad] = Reading::Value(60.);
        let data = Data {
            state: &state,
            settings: &Settings::default(),
            live: &Live::default(),
            clock: Clock {
                year: 2026,
                month: 12,
                day: 15,
                weekday: 2,
                hour: 14,
                minute: 30,
                second: 9,
                millisecond: 0,
            },
            power: Power::default(),
            now: Instant::now(),
        };
        Expr::parse(text)
            .unwrap_or_else(|e| panic!("{text}: {e}"))
            .value(&data)
    }

    #[track_caller]
    fn gives(cases: &[(&str, f64)]) {
        for (text, expected) in cases {
            assert_eq!(value(text), Some(*expected), "{text}");
        }
    }

    #[test]
    fn operators_respect_precedence_and_go_from_left_to_right() {
        gives(&[
            ("1 + 2 * 3", 7.),
            ("(1 + 2) * 3", 9.),
            ("10 - 4 - 3", 3.),
            ("16 / 4 / 2", 2.),
            ("-2 * -3", 6.),
            ("5--2", 7.),
            ("7 % 4", 3.),
            ("0.5+0.25", 0.75),
            ("1 + 1 < 1 * 3", 1.),
            ("1 < 2 == 1", 1.),
            ("1 || 1 && 0", 1.),
            ("(1 || 1) && 0", 0.),
            ("1 && 0 == 0", 1.),
        ]);
    }

    #[test]
    fn comparisons_and_logic_give_one_or_zero() {
        gives(&[
            ("!0", 1.),
            ("!7", 0.),
            ("!!7", 1.),
            ("2 <= 2", 1.),
            ("2 >= 3", 0.),
            ("2 < 2", 0.),
            ("3 > 2", 1.),
            ("0.1 + 0.2 == 0.3", 1.),
            ("0.1 + 0.2 != 0.3", 0.),
            ("1 == 1.001", 0.),
            ("5 && -2", 1.),
            ("0 || 0", 0.),
        ]);
    }

    #[test]
    fn functions_take_their_arguments() {
        gives(&[
            ("min(3, 1, 2)", 1.),
            ("max(3, 1, 4, 2)", 4.),
            ("max( 3 )", 3.),
            ("round(2.5)", 3.),
            ("floor(-0.5)", -1.),
            ("ceil(1.2)", 2.),
            ("abs(-4)", 4.),
            ("clamp(5, 0, 3)", 3.),
            ("clamp(-1, 0, 3)", 0.),
            ("if(cpu.load > 50, 1, 2)", 1.),
            ("if(cpu.load > 70, 1, 2)", 2.),
            ("min(1, max(2, 3)) + 1", 2.),
        ]);
        assert_eq!(value("clamp(1, 3, 0)"), None);
    }

    #[test]
    fn data_is_read_by_name() {
        gives(&[
            ("cpu.load / 2", 30.),
            ("time.hour", 14.5),
            ("floor(time.hour12)", 2.),
        ]);
    }

    #[test]
    fn missing_data_matters_only_where_it_is_needed() {
        for text in [
            "cpu.temp",
            "cpu.temp + 1",
            "cpu.temp * 0",
            "!cpu.temp",
            "max(1, cpu.temp)",
            "cpu.temp && 0",
            "1 && cpu.temp",
            "0 || cpu.temp",
            "if(cpu.temp, 1, 2)",
            "if(1, cpu.temp, 2)",
        ] {
            assert_eq!(value(text), None, "{text}");
        }
        gives(&[
            ("0 && cpu.temp", 0.),
            ("1 || cpu.temp", 1.),
            ("1 || 1 / 0", 1.),
            ("if(0, cpu.temp, 5)", 5.),
            ("if(1, 5, cpu.temp)", 5.),
        ]);
    }

    #[test]
    fn results_that_are_not_finite_are_missing() {
        let huge = "9".repeat(300);
        for text in [
            "1 / 0",
            "0 / 0",
            "1 % 0",
            "1 / (1 / 0)",
            "min(1, 1 / 0)",
            &format!("{huge} * {huge}"),
            &format!("1 / ({huge} * {huge})"),
        ] {
            assert_eq!(value(text), None, "{text}");
        }
    }

    #[test]
    fn errors_explain_what_is_wrong() {
        for (text, expected) in [
            ("", "cálculo inválido: falta un valor"),
            ("  ", "cálculo inválido: falta un valor"),
            ("1 +", "cálculo inválido: falta un valor"),
            ("(1", "cálculo inválido: falta cerrar un paréntesis"),
            ("min(1, 2", "cálculo inválido: falta cerrar un paréntesis"),
            ("1)", "cálculo inválido: no se esperaba `)`"),
            ("()", "cálculo inválido: no se esperaba `)`"),
            ("1 2", "cálculo inválido: no se esperaba `2`"),
            ("1 ** 2", "cálculo inválido: no se esperaba `*`"),
            ("1 = 2", "cálculo inválido: no se esperaba `=`"),
            ("1e5", "cálculo inválido: no se esperaba `e`"),
            (".5", "cálculo inválido: no se esperaba `.`"),
            ("1 + ñ", "cálculo inválido: no se esperaba `ñ`"),
            ("\u{1f642}", "cálculo inválido: no se esperaba `\u{1f642}`"),
            (
                "1 \u{1f642} 2",
                "cálculo inválido: no se esperaba `\u{1f642}`",
            ),
            ("1.2.3", "cálculo inválido: número incorrecto `1.2.3`"),
            ("1.", "cálculo inválido: número incorrecto `1.`"),
            ("sen(1)", "función desconocida `sen`"),
            ("round()", "cálculo inválido: `round` lleva 1 valor"),
            ("round(1, 2)", "cálculo inválido: `round` lleva 1 valor"),
            ("min()", "cálculo inválido: `min` lleva 1 valor o más"),
            ("if(1,2)", "cálculo inválido: `if` lleva 3 valores"),
            ("min(1,)", "cálculo inválido: no se esperaba `)`"),
            ("foo", "dato desconocido `foo`"),
            ("min", "dato desconocido `min`"),
            ("a b", "dato desconocido `a`"),
            ("cpu.name", "`cpu.name` no es un dato numérico"),
            ("time.weekday", "`time.weekday` no es un dato numérico"),
            ("dgpu.limit", "`dgpu.limit` no es un dato numérico"),
        ] {
            assert_eq!(Expr::parse(text), Err(expected.into()), "{text}");
        }
        let huge = "9".repeat(400);
        assert!(Expr::parse(&huge).unwrap_err().contains("número"));
    }

    #[test]
    fn endless_calculations_are_refused() {
        for text in ["(".repeat(10_000), "-".repeat(10_000), "1+".repeat(5000)] {
            assert_eq!(
                Expr::parse(&text),
                Err("cálculo inválido: supera los 1000 caracteres".into())
            );
        }
        assert!(Expr::parse(&format!("1{}", " ".repeat(999))).is_ok());
        assert!(Expr::parse(&format!("1{}", " ".repeat(1000))).is_err());

        for (open, close) in [("(", ")"), ("-", ""), ("!", ""), ("abs(", ")")] {
            let nest = |n| format!("{}1{}", open.repeat(n), close.repeat(n));
            assert!(value(&nest(32)).is_some(), "{open}");
            assert_eq!(
                Expr::parse(&nest(33)),
                Err("cálculo inválido: supera los 32 niveles".into())
            );
        }
        // What was closed no longer counts.
        assert_eq!(value(&["((1))"; 40].join("+")), Some(40.));

        // Each sum adds two nodes to the first one.
        let sum = |n| vec!["1"; n].join("+");
        assert_eq!(value(&sum(128)), Some(128.));
        assert_eq!(
            Expr::parse(&sum(129)),
            Err("cálculo inválido: supera los 256 valores y operaciones".into())
        );
    }

    #[test]
    fn keys_lists_the_data_in_order() {
        let cpu = Key::Metric(Metric::CpuLoad);
        let expr = Expr::parse("if(cpu.load > 1, net.down, 0)").unwrap();
        let keys: Vec<_> = expr.keys().collect();
        assert_eq!(keys, [cpu, Key::Metric(Metric::NetDown)]);
        assert_eq!(expr.key(), None);
        assert_eq!(Expr::parse("cpu.load"), Ok(cpu.into()));
        assert_eq!(Expr::from(cpu).key(), Some(cpu));
        assert_eq!(Expr::parse("-cpu.load").unwrap().key(), None);
    }
}
