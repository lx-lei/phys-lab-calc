//! 角度的解析与格式化。
//!
//! 输入侧必须宽容：实际使用中"分"的写法至少有六种
//! （`′` U+2032、`'` ASCII、`’`、`＇` 全角、`"`、`分`），
//! 只认一种会让中文输入法敲出来的内容直接解析失败。
//!
//! 输出侧统一成报告的写法：`7°31′`、`15°09.5′`、`23°06′`。

use thiserror::Error;

/// 角度解析失败的原因。
#[derive(Debug, Error, PartialEq)]
pub enum AngleError {
    #[error("角度为空")]
    Empty,
    #[error("无法从 {0:?} 中解析出角度")]
    NoNumber(String),
    #[error("角度中不能出现 {0:?}（CSV 列分隔符），度分请用 ° ′ 或空格分隔")]
    CsvDelimiter(char),
    #[error("分/秒超出 [0, 60) 范围：{0}")]
    OutOfRange(f64),
    #[error("度分并存时度不能带小数：{0:?}（如需小数请写成 58°30′）")]
    FractionalDegree(String),
}

/// 会被 CSV 当成列分隔符的字符，角度里一律不许出现。
const CSV_DELIMITERS: [char; 4] = [',', '，', ';', '；'];

/// 解析角度输入，返回**十进制度**。
///
/// 接受的写法：
///
/// | 输入 | 结果 |
/// |---|---|
/// | `58°53′` / `58°53'` / `58度53分` | 58.8833° |
/// | `58 53` / `58:53` | 58.8833° |
/// | `15°09.5′` | 15.1583°（分可以带小数） |
/// | `58°53′20″` | 58.8889° |
/// | `58.8833` | 58.8833°（单个数字视为十进制度） |
///
/// 明确拒绝 `58,53`——逗号是 CSV 分隔符，不能用来分隔度分。
///
/// # Errors
///
/// 输入为空、找不到数字、分或秒 ≥ 60、度分并存时度带小数、
/// 或出现逗号/分号这类 CSV 列分隔符时返回错误。
pub fn parse_angle_deg(raw: &str) -> Result<f64, AngleError> {
    let s = raw.trim();
    if s.is_empty() {
        return Err(AngleError::Empty);
    }

    // 逗号/分号是 CSV 的列分隔符。即使被引号包住，"58,53" 也极易在
    // Excel 里被拆成两列，静默接受会让"看起来输对了、算出来是错的"。
    // 必须在切分数字之前就拦下。
    if let Some(bad) = s.chars().find(|c| CSV_DELIMITERS.contains(c)) {
        return Err(AngleError::CsvDelimiter(bad));
    }

    // 把各种度/分/秒符号统一换成空格，剩下的交给数字切分。
    let normalized: String = s
        .chars()
        .map(|c| match c {
            '°' | 'º' | '度' => ' ',
            '′' | '\'' | '\u{2019}' | '\u{FF07}' | '分' => ' ',
            '″' | '"' | '\u{201D}' | '\u{FF02}' | '秒' => ' ',
            ':' | '：' | '/' => ' ',
            _ => c,
        })
        .collect();

    let nums: Vec<f64> = normalized
        .split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-' || c == '+'))
        .filter(|t| !t.is_empty())
        .map(|t| {
            t.parse::<f64>()
                .map_err(|_| AngleError::NoNumber(raw.to_string()))
        })
        .collect::<Result<_, _>>()?;

    match nums.as_slice() {
        [] => Err(AngleError::NoNumber(raw.to_string())),
        // 只有一个数字：十进制度
        [d] => Ok(*d),
        [d, m, rest @ ..] => {
            if d.fract() != 0.0 {
                return Err(AngleError::FractionalDegree(raw.to_string()));
            }
            let mut total = *d;
            for (i, v) in std::iter::once(m).chain(rest).enumerate() {
                if !(0.0..60.0).contains(v) {
                    return Err(AngleError::OutOfRange(*v));
                }
                total += v / 60f64.powi(i as i32 + 1);
            }
            Ok(total)
        }
    }
}

/// 把十进制度格式化成 `7°31′` / `15°09.5′` / `23°06′`。
///
/// 分保留到 0.1′，补两位，去掉多余的 0。
pub fn format_dms(deg: f64) -> String {
    // 以 0.1′ 为单位取整，避免 59.95′ 被格式化成 "60′"
    let tenths = (deg * 600.0).round();
    let d = (tenths / 600.0).floor();
    let m = (tenths - d * 600.0) / 10.0;

    let m_txt = if m.fract() == 0.0 {
        format!("{m:02.0}")
    } else {
        format!("{m:04.1}")
    };
    format!("{d:.0}°{m_txt}′")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn parses_standard_dms() {
        assert!(close(
            parse_angle_deg("58°53′").unwrap(),
            58.0 + 53.0 / 60.0
        ));
        assert!(close(
            parse_angle_deg("238°54′").unwrap(),
            238.0 + 54.0 / 60.0
        ));
    }

    #[test]
    fn accepts_every_minute_symbol_variant() {
        let expect = 58.0 + 53.0 / 60.0;
        for s in [
            "58°53′",
            "58°53'",
            "58°53’",
            "58°53＇",
            "58°53\"",
            "58度53分",
        ] {
            assert!(close(parse_angle_deg(s).unwrap(), expect), "失败输入：{s}");
        }
    }

    #[test]
    fn accepts_whitespace_and_colon_separators() {
        let expect = 58.0 + 53.0 / 60.0;
        for s in ["58 53", "58:53", "58：53", "58° 53′"] {
            assert!(close(parse_angle_deg(s).unwrap(), expect), "失败输入：{s}");
        }
    }

    #[test]
    fn accepts_fractional_minutes() {
        // 报告里 θ 出现过 15°09.5′ 这类半分钟值
        assert!(close(
            parse_angle_deg("15°09.5′").unwrap(),
            15.0 + 9.5 / 60.0
        ));
    }

    #[test]
    fn accepts_seconds() {
        assert!(close(
            parse_angle_deg("58°53′20″").unwrap(),
            58.0 + 53.0 / 60.0 + 20.0 / 3600.0
        ));
    }

    #[test]
    fn single_number_is_decimal_degrees() {
        assert!(close(parse_angle_deg("58.8833").unwrap(), 58.8833));
        assert!(close(parse_angle_deg("0.1312").unwrap(), 0.1312));
        assert!(close(parse_angle_deg("58°").unwrap(), 58.0));
    }

    #[test]
    fn tolerates_surrounding_whitespace() {
        assert!(close(
            parse_angle_deg("  58°53′  ").unwrap(),
            58.0 + 53.0 / 60.0
        ));
    }

    #[test]
    fn rejects_empty() {
        assert_eq!(parse_angle_deg("   "), Err(AngleError::Empty));
    }

    #[test]
    fn rejects_input_without_digits() {
        assert!(matches!(
            parse_angle_deg("abc"),
            Err(AngleError::NoNumber(_))
        ));
    }

    #[test]
    fn rejects_minutes_out_of_range() {
        assert_eq!(parse_angle_deg("58°60′"), Err(AngleError::OutOfRange(60.0)));
        assert_eq!(parse_angle_deg("58°75′"), Err(AngleError::OutOfRange(75.0)));
    }

    #[test]
    fn rejects_fractional_degree_with_minutes() {
        // 静默算成 58.5 + 53/60 是危险的误读，必须报错
        assert!(matches!(
            parse_angle_deg("58.5°53′"),
            Err(AngleError::FractionalDegree(_))
        ));
    }

    #[test]
    fn comma_is_not_a_degree_minute_separator() {
        // "58,53" 会和 CSV 列分隔符冲突，必须被明确拒绝而不是静默解析
        for s in ["58,53", "58，53", "58;53", "58；53"] {
            assert!(
                matches!(parse_angle_deg(s), Err(AngleError::CsvDelimiter(_))),
                "失败输入：{s}"
            );
        }
    }

    #[test]
    fn formats_like_the_report() {
        assert_eq!(format_dms(7.0 + 31.0 / 60.0), "7°31′");
        assert_eq!(format_dms(15.0 + 9.5 / 60.0), "15°09.5′");
        assert_eq!(format_dms(23.0 + 6.0 / 60.0), "23°06′");
        assert_eq!(format_dms(9.0 + 24.5 / 60.0), "9°24.5′");
        assert_eq!(format_dms(10.0 + 1.0 / 60.0), "10°01′");
    }

    #[test]
    fn format_never_emits_sixty_minutes() {
        // 1.9999° 取整到 0.1′ 后是 120.0′，必须进位成 2°00′ 而不是 "1°60′"
        assert_eq!(format_dms(1.9999), "2°00′");
    }

    #[test]
    fn round_trips_through_format_and_parse() {
        for deg in [
            7.5166666667,
            15.1583333333,
            23.1,
            29.4333333333,
            31.4083333333,
        ] {
            let text = format_dms(deg);
            let back = parse_angle_deg(&text).unwrap();
            // 0.1′ 的量化误差上限是 0.05′ = 8.3e-4 度
            assert!((back - deg).abs() < 1e-3, "{text} 往返误差过大");
        }
    }
}
