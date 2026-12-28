use super::{
    expr::{self, Expr},
    *,
};

#[derive(Debug)]
pub(super) enum Command {
    Bind,
    Centroid,
    Require(String),
    Begin(Section),
    End(Section),
    Move,
    Line,
    Arc,
    Close,
    Rectangle,
    Circle,
    Ellipse,
    Translate,
    Rotate,
    Mirror(bool),
    Dimension(String, String),
    Radius(String),
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Section {
    Outline,
    Hole,
    Simple,
    Dimensions,
    Scope,
}

fn declare(names: &mut Vec<String>, name: &str) -> Result<()> {
    if name == "pi" || names.iter().any(|k| k == name) {
        return Err(format!("Повторное имя {name}"));
    }
    names.push(name.into());
    Ok(())
}

fn arguments(mut s: &str) -> Result<Vec<&str>> {
    let mut args = Vec::new();
    while !s.trim().is_empty() {
        let (a, t) = s
            .trim_start()
            .strip_prefix('{')
            .and_then(|v| v.split_once('}'))
            .ok_or("Ожидался аргумент в { }")?;
        if a.trim().is_empty() || a.contains('{') {
            return Err("Пустой или вложенный аргумент".into());
        }
        args.push(a.trim());
        s = t;
    }
    Ok(args)
}
impl Program {
    pub fn parse(source: &str) -> Result<Self> {
        if source.len() > 65536 {
            return Err("Слишком большой файл RCS".into());
        }
        let mut result = Program {
            parameters: vec![],
            code: vec![],
            blocks: false,
        };
        let mut names = vec!["simple".into()];
        let mut section = None;
        let mut scopes = 0;
        let mut seen_outline = false;
        let mut seen_centroid = false;
        for (index, line) in source.lines().enumerate() {
            let s = line.split('%').next().unwrap().trim();
            if s.is_empty() {
                continue;
            }
            let line_no = index + 1;
            let mut parse_line = || -> Result<()> {
                use Command::*;
                let raw = s
                    .strip_prefix('\\')
                    .ok_or("Нужна команда с обратной косой чертой")?;
                let n = raw.bytes().take_while(u8::is_ascii_alphabetic).count();
                let (name, rest) = raw.split_at(n);
                let (opt, rest) = if let Some(part) = rest.trim_start().strip_prefix('[') {
                    part.split_once(']').ok_or("Не закрыта опция")?
                } else {
                    ("", rest)
                };
                let mut args = arguments(rest)?;
                if name == "parameters"
                    && args.len() == 1
                    && result.parameters.is_empty()
                    && opt.is_empty()
                {
                    for p in args[0].split(',').map(str::trim) {
                        if !expr::ident(p) {
                            return Err(format!("Недопустимое имя {p}"));
                        }
                        declare(&mut names, p)?;
                        result.parameters.push(p.into());
                    }
                    return Ok(());
                }
                if result.parameters.is_empty() {
                    return Err("Сначала укажите параметры".into());
                }
                let shape = matches!(section, Some(Section::Outline | Section::Hole));
                if !opt.is_empty()
                    && !matches!(name, "lineto" | "moveto" | "rectangle" | "dimension")
                {
                    return Err("Недопустимая опция".into());
                }
                let mut bind = None;
                let op = match (name, args.len()) {
                    ("centroid", 1 | 2) if section.is_none() && scopes == 0 => {
                        if seen_centroid {
                            return Err("Центр тяжести уже задан".into());
                        }
                        seen_centroid = true;
                        if args.len() == 1 {
                            if args[0] != "auto" {
                                return Err(
                                    "Укажите {auto} или две координаты центра тяжести".into()
                                );
                            }
                            args.clear();
                        }
                        Centroid
                    }
                    ("set", 2) | ("point", 3) if section.is_none() => {
                        let id = args.remove(0);
                        if !expr::ident(id) {
                            return Err("Неверное имя".into());
                        }
                        bind = Some(id);
                        Bind
                    }
                    ("require", 1 | 2) if section.is_none() => Require(if args.len() == 2 {
                        args.pop().unwrap().into()
                    } else {
                        format!("Нарушено условие {}", args[0])
                    }),
                    ("begin" | "end", 1) => {
                        let kind = match args.remove(0) {
                            "outline" => Section::Outline,
                            "hole" => Section::Hole,
                            "simplified" => Section::Simple,
                            "dimensions" => Section::Dimensions,
                            "scope" => Section::Scope,
                            _ => return Err("Неизвестный блок".into()),
                        };
                        if name == "begin" {
                            if kind == Section::Scope && section.is_none() {
                                scopes += 1
                            } else if section.is_some() || kind == Section::Scope {
                                return Err("Недопустимая вложенность".into());
                            } else {
                                if kind == Section::Outline
                                    && std::mem::replace(&mut seen_outline, true)
                                {
                                    return Err("Второй внешний контур".into());
                                }
                                if kind == Section::Simple {
                                    result.blocks = true
                                }
                                section = Some(kind)
                            }
                            Begin(kind)
                        } else {
                            if kind == Section::Scope && scopes > 0 && section.is_none() {
                                scopes -= 1
                            } else if section == Some(kind) {
                                section = None
                            } else {
                                return Err("Несогласованное закрытие блока".into());
                            }
                            End(kind)
                        }
                    }
                    ("moveto" | "lineto", 1 | 2) if shape => {
                        if args.len() == 1 {
                            let id = args.remove(0);
                            let mut v = vec![
                                expr::parse(&format!("{id}.y"), &names)?,
                                expr::parse(&format!("{id}.z"), &names)?,
                            ];
                            v.push(fillet(opt, &names)?);
                            result.code.push((
                                line_no,
                                if name == "moveto" { Move } else { Line },
                                v,
                            ));
                            return Ok(());
                        }
                        if name == "moveto" {
                            Move
                        } else {
                            Line
                        }
                    }
                    ("arc", 4) if shape => Arc,
                    ("closepath", 0) if shape => Close,
                    ("rectangle", 4) if shape || section == Some(Section::Simple) => Rectangle,
                    ("circle", 3) if shape => Circle,
                    ("ellipse", 4) if shape => Ellipse,
                    ("translate", 2) if section.is_none() => Translate,
                    ("rotate", 1) if section.is_none() => Rotate,
                    ("mirror", 1) if section.is_none() => Mirror(match args.remove(0) {
                        "y" => true,
                        "z" => false,
                        _ => return Err("Ось y или z".into()),
                    }),
                    ("dimension", 5) if section == Some(Section::Dimensions) => {
                        if !matches!(opt, "above" | "below" | "left" | "right") {
                            return Err("Сторона размерной линии".into());
                        }
                        Dimension(opt.into(), args.pop().unwrap().into())
                    }
                    ("radius", 3) if section == Some(Section::Dimensions) => Radius(args[0].into()),
                    _ => {
                        return Err(format!(
                            "Команда {name}, её аргументы или место вызова некорректны"
                        ))
                    }
                };
                let mut values = args
                    .iter()
                    .map(|s| expr::parse(s, &names))
                    .collect::<Result<Vec<_>>>()?;
                if matches!(op, Rectangle | Move | Line) {
                    values.push(fillet(opt, &names)?)
                }
                if let Some(id) = bind {
                    if name == "point" {
                        declare(&mut names, &format!("{id}.y"))?;
                        declare(&mut names, &format!("{id}.z"))?
                    } else {
                        declare(&mut names, id)?
                    }
                }
                result.code.push((line_no, op, values));
                Ok(())
            };
            parse_line().map_err(|why| format!("Строка {line_no} · {why}"))?;
        }
        if section.is_some() || scopes != 0 || !seen_outline {
            return Err("Незакрытые блоки или отсутствует внешний контур".into());
        }
        Ok(result)
    }
}
fn fillet(opt: &str, names: &[String]) -> Result<Expr> {
    if opt.is_empty() {
        Ok(Expr::Number(0.))
    } else {
        expr::parse(
            opt.strip_prefix("fillet=").ok_or("Ожидалось fillet=")?,
            names,
        )
    }
}
