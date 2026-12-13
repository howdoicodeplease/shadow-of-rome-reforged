//! Prints expressions back as C, for comments and candidate reports.

use crate::ast::{Expr, Unit};

pub fn expr(u: &Unit, e: &Expr) -> String {
    match e {
        Expr::Int(v, _) => {
            if *v > 255 {
                format!("{v:#x}")
            } else {
                v.to_string()
            }
        }
        Expr::Float(_, s, d) => format!("{s}{}", if *d { "" } else { "f" }),
        Expr::Str(s) => format!("{:?}", String::from_utf8_lossy(s)),
        Expr::Ident(n) => n.clone(),
        Expr::This => "this".into(),
        Expr::Unary(op, a) => format!("{op}{}", expr(u, a)),
        Expr::Postfix(op, a) => format!("{}{op}", expr(u, a)),
        Expr::Binary(op, a, b) => format!("({} {op} {})", expr(u, a), expr(u, b)),
        Expr::Assign(op, a, b) => {
            let op = if *op == "=" {
                "=".to_string()
            } else {
                format!("{op}=")
            };
            format!("{} {op} {}", expr(u, a), expr(u, b))
        }
        Expr::Cond(c, a, b) => format!("({} ? {} : {})", expr(u, c), expr(u, a), expr(u, b)),
        Expr::Cast(t, a) => format!("({}){}", u.ty_name(t), expr(u, a)),
        Expr::SizeofTy(t) => format!("sizeof({})", u.ty_name(t)),
        Expr::SizeofExpr(a) => format!("sizeof {}", expr(u, a)),
        Expr::Call(f, args) => format!(
            "{}({})",
            expr(u, f),
            args.iter()
                .map(|a| expr(u, a))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Expr::Index(a, i) => format!("{}[{}]", expr(u, a), expr(u, i)),
        Expr::Member(a, n, arrow) => {
            if matches!(**a, Expr::This) && *arrow {
                n.clone()
            } else {
                format!("{}{}{n}", expr(u, a), if *arrow { "->" } else { "." })
            }
        }
        Expr::Comma(a, b) => format!("({}, {})", expr(u, a), expr(u, b)),
        Expr::Scoped(c, n) => format!("{c}::{n}"),
        Expr::New(p, t) => format!("new ({}) {t:?}", expr(u, p)),
    }
}
