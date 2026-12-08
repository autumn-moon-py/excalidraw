//! 文本度量与容器内文字排布。
//!
//! Excalidraw 依赖 canvas 的 measureText，Rust 侧无法直接调用，这里按字符类别
//! 做近似度量。误差只影响文字元素自身的包围盒与居中，不影响文件合法性。

pub const BOUND_TEXT_PADDING: f64 = 5.0;
pub const DEFAULT_FONT_SIZE: f64 = 20.0;
pub const DEFAULT_FONT_FAMILY: u32 = 5; // Excalifont

pub fn line_height(font_family: u32) -> f64 {
    match font_family {
        2 => 1.15,
        3 => 1.2,
        7 => 1.15,
        8 => 1.25,
        _ => 1.25,
    }
}

pub fn normalize_text(text: &str) -> String {
    text.replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace('\t', "        ")
}

fn is_wide(c: char) -> bool {
    matches!(
        c as u32,
        0x1100..=0x115F
            | 0x2E80..=0x303E
            | 0x3041..=0x33FF
            | 0x3400..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0xA000..=0xA4CF
            | 0xAC00..=0xD7A3
            | 0xF900..=0xFAFF
            | 0xFE30..=0xFE4F
            | 0xFF00..=0xFF60
            | 0xFFE0..=0xFFE6
            | 0x1F300..=0x1FAFF
            | 0x2600..=0x27BF
            | 0x20000..=0x3FFFD
    )
}

fn char_width(c: char) -> f64 {
    if is_wide(c) {
        return 1.0;
    }
    match c {
        ' ' => 0.28,
        'i' | 'l' | 'j' | 'I' | '.' | ',' | ':' | ';' | '\'' | '"' | '!' | '|' | '`' => 0.28,
        'f' | 'r' | 't' | '(' | ')' | '[' | ']' | '{' | '}' | '-' | '/' | '\\' => 0.36,
        'm' | 'w' | 'M' | 'W' | '@' | '%' | '&' => 0.85,
        '0'..='9' => 0.56,
        'A'..='Z' => 0.68,
        'a'..='z' => 0.52,
        _ => 0.55,
    }
}

fn measure_line(line: &str, font_size: f64) -> f64 {
    line.chars().map(|c| char_width(c) * font_size).sum()
}

/// 返回 (宽, 高)，与 Excalidraw 的 measureText 语义一致：空行按一个空格计算。
pub fn measure_text(text: &str, font_size: f64, font_family: u32) -> (f64, f64) {
    let normalized = normalize_text(text);
    let lines: Vec<&str> = normalized.split('\n').collect();
    let count = lines.len().max(1) as f64;
    let width = lines
        .iter()
        .map(|line| {
            let line = if line.is_empty() { " " } else { line };
            measure_line(line, font_size)
        })
        .fold(0.0_f64, f64::max);
    let height = count * font_size * line_height(font_family);
    (width.max(1.0), height.max(1.0))
}

/// 按最大宽度贪心换行。英文优先在空格处断，中文按字符断。
pub fn wrap_text(text: &str, max_width: f64, font_size: f64, _font_family: u32) -> String {
    if max_width <= font_size {
        return normalize_text(text);
    }
    let normalized = normalize_text(text);
    let mut out: Vec<String> = Vec::new();
    for original in normalized.split('\n') {
        if measure_line(original, font_size) <= max_width {
            out.push(original.to_string());
            continue;
        }
        let chars: Vec<char> = original.chars().collect();
        let mut start = 0usize;
        let mut idx = 0usize;
        let mut last_break: Option<usize> = None;
        let mut width = 0.0;
        while idx < chars.len() {
            if chars[idx] == ' ' {
                last_break = Some(idx);
            }
            width += char_width(chars[idx]) * font_size;
            if width > max_width && idx > start {
                let break_at = match last_break {
                    Some(b) if b > start => b,
                    _ => idx,
                };
                let piece: String = chars[start..break_at].iter().collect();
                out.push(piece.trim_end().to_string());
                start = if last_break.is_some() && break_at == last_break.unwrap() {
                    break_at + 1
                } else {
                    break_at
                };
                idx = start;
                last_break = None;
                width = 0.0;
                continue;
            }
            idx += 1;
        }
        if start < chars.len() {
            out.push(
                chars[start..]
                    .iter()
                    .collect::<String>()
                    .trim_end()
                    .to_string(),
            );
        }
    }
    out.join("\n")
}

/// 容器内文字允许的最大宽度，复刻 textElement.ts 的 getBoundTextMaxWidth。
pub fn bound_text_max_width(kind: &str, width: f64, font_size: f64) -> f64 {
    let value = match kind {
        "ellipse" => ((width / 2.0) * std::f64::consts::SQRT_2 - BOUND_TEXT_PADDING * 2.0).round(),
        "diamond" => (width / 2.0).round() - BOUND_TEXT_PADDING * 2.0,
        "arrow" | "line" => (width * 0.7).max(font_size * 11.0),
        _ => width - BOUND_TEXT_PADDING * 2.0,
    };
    value.max(font_size)
}

/// 容器内文字允许的最大高度，复刻 getBoundTextMaxHeight。
pub fn bound_text_max_height(kind: &str, height: f64, text_height: f64) -> f64 {
    let value = match kind {
        "ellipse" => ((height / 2.0) * std::f64::consts::SQRT_2 - BOUND_TEXT_PADDING * 2.0).round(),
        "diamond" => (height / 2.0).round() - BOUND_TEXT_PADDING * 2.0,
        "arrow" | "line" => {
            let inner = height - BOUND_TEXT_PADDING * 8.0 * 2.0;
            if inner <= 0.0 {
                text_height
            } else {
                height
            }
        }
        _ => height - BOUND_TEXT_PADDING * 2.0,
    };
    value.max(1.0)
}

/// 容器内文字起始坐标（未考虑文字自身尺寸）。
pub fn container_coords(kind: &str, x: f64, y: f64, width: f64, height: f64) -> (f64, f64) {
    let mut ox = BOUND_TEXT_PADDING;
    let mut oy = BOUND_TEXT_PADDING;
    if kind == "ellipse" {
        ox += (width / 2.0) * (1.0 - std::f64::consts::SQRT_2 / 2.0);
        oy += (height / 2.0) * (1.0 - std::f64::consts::SQRT_2 / 2.0);
    }
    if kind == "diamond" {
        ox += width / 4.0;
        oy += height / 4.0;
    }
    (x + ox, y + oy)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chinese_is_wider_than_latin() {
        let (zh, _) = measure_text("遗迹入口", 20.0, DEFAULT_FONT_FAMILY);
        let (en, _) = measure_text("entrance", 20.0, DEFAULT_FONT_FAMILY);
        assert!(zh > en);
    }

    #[test]
    fn wrap_respects_width() {
        let wrapped = wrap_text("这是一个很长的房间名称需要换行", 100.0, 20.0, 5);
        assert!(wrapped.contains('\n'));
        for line in wrapped.split('\n') {
            assert!(measure_line(line, 20.0) <= 110.0);
        }
    }

    #[test]
    fn empty_lines_count_as_one_line() {
        let (_, h1) = measure_text("", 20.0, 5);
        let (_, h2) = measure_text("文字", 20.0, 5);
        assert!((h1 - h2).abs() < 0.01);
    }
}
