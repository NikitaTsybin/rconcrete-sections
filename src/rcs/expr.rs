//! Small, bounded arithmetic grammar. Numbers are f64. Angles in expressions are radians.
use crate::Result;
#[derive(Debug)]
pub(super) enum Expr {
    Number(f64),
    Slot(usize),
    Unary(fn(f64) -> f64, Box<Expr>),
    Binary(fn(f64, f64) -> f64, Box<(Expr, Expr)>),
}
impl Expr {
    pub fn eval(&self, vars: &[f64]) -> Result<f64> {
        let v = match self {
            Self::Number(x) => *x,
            Self::Slot(i) => vars[*i],
            Self::Unary(f, a) => f(a.eval(vars)?),
            Self::Binary(f, p) => f(p.0.eval(vars)?, p.1.eval(vars)?),
        };
        if v.is_finite() {
            Ok(v)
        } else {
            Err("Недопустимый результат выражения".into())
        }
    }
}
pub(super) fn ident(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
}
struct Parser<'s> {
    rest: &'s str,
    names: &'s [String],
    budget: u16,
}
pub(super) fn parse(text: &str, names: &[String]) -> Result<Expr> {
    let mut p = Parser {
        rest: text,
        names,
        budget: 128,
    };
    let expr = p.expression(0, 0)?;
    if !p.rest.trim().is_empty() {
        return Err(format!("Лишний текст в выражении {}", p.rest));
    }
    Ok(expr)
}
type Op = fn(f64, f64) -> f64;
const OPS: &[(&str, u8, Op)] = &[
    ("||", 1, |a, b| (a != 0. || b != 0.) as u8 as f64),
    ("&&", 2, |a, b| (a != 0. && b != 0.) as u8 as f64),
    (">=", 3, |a, b| (a >= b) as u8 as f64),
    ("<=", 3, |a, b| (a <= b) as u8 as f64),
    ("==", 3, |a, b| (a == b) as u8 as f64),
    ("!=", 3, |a, b| (a != b) as u8 as f64),
    (">", 3, |a, b| (a > b) as u8 as f64),
    ("<", 3, |a, b| (a < b) as u8 as f64),
    ("+", 4, |a, b| a + b),
    ("-", 4, |a, b| a - b),
    ("*", 5, |a, b| a * b),
    ("/", 5, |a, b| a / b),
    ("^", 7, f64::powf),
];
impl Parser<'_> {
    fn take(&mut self, token: &str) -> bool {
        self.rest = self.rest.trim_start();
        if let Some(rest) = self.rest.strip_prefix(token) {
            self.rest = rest;
            true
        } else {
            false
        }
    }
    fn close(&mut self) -> Result<()> {
        if self.take(")") {
            Ok(())
        } else {
            Err("Ожидалась )".into())
        }
    }
    fn expression(&mut self, min: u8, depth: u8) -> Result<Expr> {
        if self.budget == 0 || depth > 32 {
            return Err("Слишком сложное выражение".into());
        }
        self.budget -= 1;
        let mut lhs = if self.take("(") {
            let a = self.expression(0, depth + 1)?;
            self.close()?;
            a
        } else if self.take("-") {
            Expr::Unary(|x| -x, Box::new(self.expression(6, depth + 1)?))
        } else if self.take("+") {
            self.expression(6, depth + 1)?
        } else if self
            .rest
            .starts_with(|c: char| c.is_ascii_digit() || c == '.')
        {
            let mut n = 0;
            for (i, c) in self.rest.bytes().enumerate() {
                if !(c.is_ascii_digit()
                    || matches!(c, b'.' | b'e' | b'E')
                    || (i > 0
                        && matches!(c, b'+' | b'-')
                        && matches!(self.rest.as_bytes()[i - 1], b'e' | b'E')))
                {
                    break;
                }
                n += 1;
            }
            let v = self.rest[..n].parse().map_err(|_| "Неверное число")?;
            self.rest = &self.rest[n..];
            Expr::Number(v)
        } else {
            let n = self
                .rest
                .bytes()
                .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.'))
                .count();
            let id = &self.rest[..n];
            self.rest = &self.rest[n..];
            if self.take("(") {
                let a = self.expression(0, depth + 1)?;
                let f = if self.take(",") {
                    let b = self.expression(0, depth + 1)?;
                    let op: Op = match id {
                        "min" => f64::min,
                        "max" => f64::max,
                        "atan2" => f64::atan2,
                        _ => return Err(format!("Нет функции {id} от двух аргументов")),
                    };
                    Expr::Binary(op, Box::new((a, b)))
                } else {
                    let op: fn(f64) -> f64 = match id {
                        "sin" => f64::sin,
                        "cos" => f64::cos,
                        "tan" => f64::tan,
                        "sqrt" => f64::sqrt,
                        "abs" => f64::abs,
                        _ => return Err(format!("Нет функции {id} от одного аргумента")),
                    };
                    Expr::Unary(op, Box::new(a))
                };
                self.close()?;
                f
            } else if id == "pi" {
                Expr::Number(std::f64::consts::PI)
            } else {
                Expr::Slot(
                    self.names
                        .iter()
                        .position(|k| k == id)
                        .ok_or_else(|| format!("Неизвестный параметр «{id}»"))?,
                )
            }
        };
        loop {
            self.rest = self.rest.trim_start();
            let Some(&(op, priority, f)) = OPS.iter().find(|(s, _, _)| self.rest.starts_with(*s))
            else {
                break;
            };
            if priority < min {
                break;
            }
            self.rest = &self.rest[op.len()..];
            let rhs = self.expression(priority + u8::from(op != "^"), depth + 1)?;
            lhs = Expr::Binary(f, Box::new((lhs, rhs)));
        }
        Ok(lhs)
    }
}
