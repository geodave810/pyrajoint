// PyraJoint. Copyright (C) 2026 David Bunch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Length parsing and formatting. Internal unit is millimetres.

pub const MM_PER_IN: f64 = 25.4;
pub const MM_PER_FT: f64 = 304.8;

/// Parse "6ft", "6'", "72in", "72\"", "1828mm", "1.8m", "6' 3\"", "6ft3in".
/// A bare number uses `default_unit_mm` (e.g. MM_PER_FT).
pub fn parse_length(s: &str, default_unit_mm: f64) -> Result<f64, String> {
    // "92 5/16" -> "92-5/16" (mixed number), then drop the other spaces
    let lower = s.trim().to_lowercase();
    let mut joined = String::new();
    let toks: Vec<&str> = lower.split_whitespace().collect();
    for (i, t) in toks.iter().enumerate() {
        let is_frac = t.contains('/') && t.chars().next().is_some_and(|c| c.is_ascii_digit());
        let prev_num = i > 0
            && toks[i - 1]
                .chars()
                .last()
                .is_some_and(|c| c.is_ascii_digit());
        if is_frac && prev_num {
            joined.push('-');
        }
        joined.push_str(t);
    }
    let s = joined;
    if s.is_empty() {
        return Err("empty length".into());
    }
    let mut total = 0.0;
    let mut rest = s.as_str();
    let mut any = false;
    while !rest.is_empty() {
        let n_end = rest
            .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-' || c == '/'))
            .unwrap_or(rest.len());
        if n_end == 0 {
            return Err(format!("can't read length '{s}'"));
        }
        let num = parse_number(&rest[..n_end]).ok_or(format!("bad number in '{s}'"))?;
        rest = &rest[n_end..];
        let units: [(&str, f64); 9] = [
            ("mm", 1.0),
            ("cm", 10.0),
            ("ft", MM_PER_FT),
            ("feet", MM_PER_FT),
            ("in", MM_PER_IN),
            ("m", 1000.0),
            ("'", MM_PER_FT),
            ("\"", MM_PER_IN),
            ("", default_unit_mm),
        ];
        // longest match first is handled by ordering (mm/cm before m)
        let (u, f) = units
            .iter()
            .find(|(u, _)| !u.is_empty() && rest.starts_with(u))
            .copied()
            .unwrap_or(("", if any { MM_PER_IN } else { default_unit_mm }));
        rest = &rest[u.len()..];
        total += num * f;
        any = true;
    }
    Ok(total)
}

/// Accepts "26.7", "1-1/8", "7/8".
fn parse_number(s: &str) -> Option<f64> {
    if let Some((whole, frac)) = s.split_once('-') {
        if !whole.is_empty() && frac.contains('/') {
            return Some(whole.parse::<f64>().ok()? + parse_number(frac)?);
        }
    }
    if let Some((n, d)) = s.split_once('/') {
        return Some(n.parse::<f64>().ok()? / d.parse::<f64>().ok()?);
    }
    s.parse().ok()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Units {
    Imperial,
    Metric,
}

/// Inches to the nearest 1/16, e.g. `82 7/16"`.
pub fn fmt_inches(mm: f64) -> String {
    fmt_imperial(mm).split(" (").next().unwrap().to_string()
}

/// Inches to the nearest 1/16, plus feet-inches for long values.
pub fn fmt_imperial(mm: f64) -> String {
    let inches = mm / MM_PER_IN;
    let sixteenths = (inches * 16.0).round() as i64;
    let whole = sixteenths / 16;
    let mut num = sixteenths % 16;
    let mut den = 16;
    while num != 0 && num % 2 == 0 {
        num /= 2;
        den /= 2;
    }
    let frac = if num == 0 {
        String::new()
    } else {
        format!(" {num}/{den}")
    };
    let base = format!("{whole}{frac}\"");
    if whole >= 12 {
        let ft = whole / 12;
        let rem = whole % 12;
        format!("{base} ({ft}' {rem}{frac}\")")
    } else {
        base
    }
}

pub fn fmt_len(mm: f64, u: Units) -> String {
    match u {
        Units::Metric => format!("{mm:.1} mm"),
        Units::Imperial => format!("{}  [{:.1} mm]", fmt_imperial(mm), mm),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parse() {
        assert!((parse_length("6ft", MM_PER_FT).unwrap() - 1828.8).abs() < 1e-9);
        assert!((parse_length("6", MM_PER_FT).unwrap() - 1828.8).abs() < 1e-9);
        assert!((parse_length("6'3\"", MM_PER_FT).unwrap() - 1905.0).abs() < 1e-9);
        assert!((parse_length("6ft3", MM_PER_FT).unwrap() - 1905.0).abs() < 1e-9);
        assert!((parse_length("72in", MM_PER_FT).unwrap() - 1828.8).abs() < 1e-9);
        assert!((parse_length("1.8m", MM_PER_FT).unwrap() - 1800.0).abs() < 1e-9);
        assert!((parse_length("1-1/8in", MM_PER_FT).unwrap() - 28.575).abs() < 1e-9);
        // mixed numbers as the app displays them
        assert!((parse_length("92 5/16\"", MM_PER_IN).unwrap() - 92.3125 * 25.4).abs() < 1e-9);
        assert!(
            (parse_length("7' 8 5/16\"", MM_PER_IN).unwrap() - (84.0 + 8.3125) * 25.4).abs() < 1e-9
        );
        assert!((parse_length("2344 mm", MM_PER_IN).unwrap() - 2344.0).abs() < 1e-9);
        assert!((parse_length("92.5", MM_PER_IN).unwrap() - 92.5 * 25.4).abs() < 1e-9);
    }
    #[test]
    fn fmt() {
        assert_eq!(fmt_imperial(82.4257 * 25.4), "82 7/16\" (6' 10 7/16\")");
        assert_eq!(fmt_imperial(25.4 * 0.5), "0 1/2\"");
    }
}
