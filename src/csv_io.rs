//! CSV 读写。
//!
//! 读入侧要宽容，导出侧要严格：
//!
//! - **编码**：优先 UTF-8（带不带 BOM 都行），失败则按 GB18030 解码——
//!   中文 Windows 上 Excel 另存的 CSV 默认是 GBK，直接按 UTF-8 读会乱码。
//! - **分隔符**：自动识别 `,` / `;` / Tab（中文系统导出常是分号）。
//! - **表头**：第一行如果是表头就跳过。
//! - **空行、行尾空列、多余空格**：一律容忍。
//!
//! 导出侧固定 **UTF-8 带 BOM + CRLF**：没有 BOM 的话，Windows 上双击用 Excel
//! 打开会把 `°` `′` 按 GBK 猜成乱码。角度单元格一律加双引号，
//! 并且只用 `°`/`′` 不用冒号——`58:53` 会被 Excel 识别成时间。

use crate::angle::parse_angle_deg;
use crate::grating::SpectralLine;
use std::path::Path;
use thiserror::Error;

/// CSV 读写的失败原因。
#[derive(Debug, Error)]
pub enum CsvError {
    #[error("无法读取文件 {path}：{source}")]
    Read {
        path: String,
        source: std::io::Error,
    },
    #[error("无法写入文件 {path}：{source}")]
    Write {
        path: String,
        source: std::io::Error,
    },
    #[error("CSV 解析失败：{0}")]
    Parse(String),
    #[error("第 {line} 行：{msg}")]
    Row { line: usize, msg: String },
    #[error("文件里没有数据行")]
    Empty,
}

/// 实验3 的一行原始读数。保留字符串，方便界面原样回显。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewtonRecord {
    pub k: String,
    pub left_mm: String,
    pub right_mm: String,
}

/// 实验4 的一行原始读数。角度保留用户写的度分写法。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GratingRecord {
    /// 谱线名（也可写序号或波长），由 [`resolve_line_index`] 解析。
    pub line: String,
    pub k: String,
    pub a_left: String,
    pub b_left: String,
    pub a_right: String,
    pub b_right: String,
}

const BOM: &[u8] = b"\xEF\xBB\xBF";

/// 把文件字节解码成文本：先试 UTF-8，再退回 GB18030。
fn decode(bytes: &[u8]) -> String {
    let body = bytes.strip_prefix(BOM).unwrap_or(bytes);
    match std::str::from_utf8(body) {
        Ok(s) => s.to_string(),
        Err(_) => {
            let (cow, _, _) = encoding_rs::GB18030.decode(body);
            cow.into_owned()
        }
    }
}

/// 猜分隔符：数第一行里引号之外出现最多的那个。
fn sniff_delimiter(text: &str) -> u8 {
    let first = text.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    let mut counts = [0usize; 3];
    let mut in_quotes = false;
    for c in first.chars() {
        match c {
            '"' => in_quotes = !in_quotes,
            ',' if !in_quotes => counts[0] += 1,
            ';' if !in_quotes => counts[1] += 1,
            '\t' if !in_quotes => counts[2] += 1,
            _ => {}
        }
    }
    let (idx, &best) = counts
        .iter()
        .enumerate()
        .max_by_key(|&(_, &n)| n)
        .expect("counts 非空");
    if best == 0 { b',' } else { b",;\t"[idx] }
}

/// 读出所有非空行，每行是去掉首尾空格的单元格。
fn read_cells(path: &Path) -> Result<Vec<(usize, Vec<String>)>, CsvError> {
    let bytes = std::fs::read(path).map_err(|source| CsvError::Read {
        path: path.display().to_string(),
        source,
    })?;
    let text = decode(&bytes);
    let delimiter = sniff_delimiter(&text);

    let mut reader = csv::ReaderBuilder::new()
        .delimiter(delimiter)
        .has_headers(false)
        .flexible(true)
        .trim(csv::Trim::All)
        .from_reader(text.as_bytes());

    let mut out = Vec::new();
    for (i, record) in reader.records().enumerate() {
        let record = record.map_err(|e| CsvError::Parse(format!("第 {} 行：{e}", i + 1)))?;
        let cells: Vec<String> = record.iter().map(|c| c.trim().to_string()).collect();
        if cells.iter().all(|c| c.is_empty()) {
            continue;
        }
        out.push((i + 1, cells));
    }
    if out.is_empty() {
        return Err(CsvError::Empty);
    }
    Ok(out)
}

/// 取第 `idx` 列；列数不够时给出带行号的错误。
fn cell<'a>(
    cells: &'a [String],
    idx: usize,
    line: usize,
    need: usize,
    name: &str,
) -> Result<&'a str, CsvError> {
    if cells.len() < need {
        return Err(CsvError::Row {
            line,
            msg: format!(
                "需要 {need} 列（{name}），实际只有 {} 列：{:?}",
                cells.len(),
                cells.join(" | ")
            ),
        });
    }
    Ok(cells[idx].as_str())
}

/// 列数多于预期几乎一定是"角度/数字里写了逗号"——逗号是 CSV 分隔符，
/// 那一格会被拆成两列，后面所有列整体错位。必须报错而不是照着错位的数据算。
///
/// 行尾的**空**列不算错（Excel 导出常带一串空列），只有多出来的列里有内容才拦。
fn reject_extra_columns(
    cells: &[String],
    line: usize,
    need: usize,
    name: &str,
) -> Result<(), CsvError> {
    if cells.len() > need && cells[need..].iter().any(|c| !c.trim().is_empty()) {
        return Err(CsvError::Row {
            line,
            msg: format!(
                "需要 {need} 列（{name}），实际有 {} 列——\
                 多出来的列很可能是因为某个单元格里写了逗号。\
                 逗号是 CSV 分隔符，度分请用 ° ′ 或空格分隔（如 \"58°53′\"）",
                cells.len()
            ),
        });
    }
    Ok(())
}

fn parse_u32(raw: &str, line: usize, name: &str) -> Result<u32, CsvError> {
    raw.trim().parse::<u32>().map_err(|_| CsvError::Row {
        line,
        msg: format!("{name} 应为非负整数，实际为 {raw:?}"),
    })
}

fn parse_f64(raw: &str, line: usize, name: &str) -> Result<f64, CsvError> {
    raw.trim().parse::<f64>().map_err(|_| CsvError::Row {
        line,
        msg: format!("{name} 应为数字，实际为 {raw:?}"),
    })
}

/// 读入实验3 的 CSV：`k,left_mm,right_mm`。
///
/// 第一行若不是数字（表头）会被跳过。
pub fn read_newton_csv(path: &Path) -> Result<Vec<NewtonRecord>, CsvError> {
    let rows = read_cells(path)?;
    let mut out = Vec::with_capacity(rows.len());
    for (pos, (line, cells)) in rows.iter().enumerate() {
        let k_raw = cell(cells, 0, *line, 3, "k, 左读数, 右读数")?;
        // 第一行是表头时跳过
        if pos == 0 && k_raw.trim().parse::<u32>().is_err() {
            continue;
        }
        reject_extra_columns(cells, *line, 3, "k, 左读数, 右读数")?;
        let left_raw = cell(cells, 1, *line, 3, "k, 左读数, 右读数")?;
        let right_raw = cell(cells, 2, *line, 3, "k, 左读数, 右读数")?;
        parse_u32(k_raw, *line, "环次 k")?;
        parse_f64(left_raw, *line, "左读数")?;
        parse_f64(right_raw, *line, "右读数")?;
        out.push(NewtonRecord {
            k: k_raw.to_string(),
            left_mm: left_raw.to_string(),
            right_mm: right_raw.to_string(),
        });
    }
    if out.is_empty() {
        return Err(CsvError::Empty);
    }
    Ok(out)
}

/// 读入实验4 的 CSV：`line,k,A_left,B_left,A_right,B_right`。
///
/// 角度接受度分写法（`58°53′`）、空格/冒号分隔、以及十进制度。
pub fn read_grating_csv(path: &Path) -> Result<Vec<GratingRecord>, CsvError> {
    const NAMES: &str = "谱线, k, A左, B左, A右, B右";
    let rows = read_cells(path)?;
    let mut out = Vec::with_capacity(rows.len());
    for (pos, (line, cells)) in rows.iter().enumerate() {
        let line_raw = cell(cells, 0, *line, 6, NAMES)?;
        let k_raw = cell(cells, 1, *line, 6, NAMES)?;
        // 第一行是表头时跳过（表头的 k 列不是整数）
        if pos == 0 && k_raw.trim().parse::<u32>().is_err() {
            continue;
        }
        reject_extra_columns(cells, *line, 6, NAMES)?;
        parse_u32(k_raw, *line, "级次 k")?;
        for (idx, name) in [(2, "A左"), (3, "B左"), (4, "A右"), (5, "B右")] {
            let raw = cell(cells, idx, *line, 6, NAMES)?;
            parse_angle_deg(raw).map_err(|e| CsvError::Row {
                line: *line,
                msg: format!("{name} 读数无法解析：{e}"),
            })?;
        }
        out.push(GratingRecord {
            line: line_raw.to_string(),
            k: k_raw.to_string(),
            a_left: cells[2].clone(),
            b_left: cells[3].clone(),
            a_right: cells[4].clone(),
            b_right: cells[5].clone(),
        });
    }
    if out.is_empty() {
        return Err(CsvError::Empty);
    }
    Ok(out)
}

/// 需要加引号的单元格：含分隔符、引号或换行。
fn quote_if_needed(s: &str) -> String {
    if s.contains([',', ';', '\t', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// 角度单元格一律加引号（防止 Excel 把 `58:53` 之类当成时间）。
fn quote_always(s: &str) -> String {
    format!("\"{}\"", s.replace('"', "\"\""))
}

fn write_text(path: &Path, text: &str) -> Result<(), CsvError> {
    let mut bytes = Vec::with_capacity(text.len() + BOM.len());
    bytes.extend_from_slice(BOM);
    bytes.extend_from_slice(text.as_bytes());
    std::fs::write(path, bytes).map_err(|source| CsvError::Write {
        path: path.display().to_string(),
        source,
    })
}

/// 导出实验3 的 CSV（UTF-8 BOM + CRLF）。
pub fn write_newton_csv(path: &Path, rows: &[NewtonRecord]) -> Result<(), CsvError> {
    let mut text = String::from("k,left_mm,right_mm\r\n");
    for r in rows {
        text.push_str(&quote_if_needed(&r.k));
        text.push(',');
        text.push_str(&quote_if_needed(&r.left_mm));
        text.push(',');
        text.push_str(&quote_if_needed(&r.right_mm));
        text.push_str("\r\n");
    }
    write_text(path, &text)
}

/// 导出实验4 的 CSV（UTF-8 BOM + CRLF，角度加引号）。
pub fn write_grating_csv(path: &Path, rows: &[GratingRecord]) -> Result<(), CsvError> {
    let mut text = String::from("line,k,A_left,B_left,A_right,B_right\r\n");
    for r in rows {
        text.push_str(&quote_if_needed(&r.line));
        text.push(',');
        text.push_str(&quote_if_needed(&r.k));
        text.push(',');
        text.push_str(&quote_always(&r.a_left));
        text.push(',');
        text.push_str(&quote_always(&r.b_left));
        text.push(',');
        text.push_str(&quote_always(&r.a_right));
        text.push(',');
        text.push_str(&quote_always(&r.b_right));
        text.push_str("\r\n");
    }
    write_text(path, &text)
}

/// 把 CSV 里的谱线名解析成 [`GratingParams::lines`] 的下标。
///
/// 依次尝试：序号（`0`…`n-1`）、波长（`435.9`）、名称精确匹配、名称前缀匹配。
/// `黄` 这类会同时命中两条谱线的写法会报错并列出候选，不会瞎猜。
///
/// # Errors
///
/// 谱线名为空、无法识别或有歧义时返回说明文字。
pub fn resolve_line_index(raw: &str, lines: &[SpectralLine]) -> Result<usize, String> {
    let name = raw.trim();
    if name.is_empty() {
        return Err("谱线名为空".to_string());
    }
    if lines.is_empty() {
        return Err("谱线列表为空".to_string());
    }

    if let Ok(idx) = name.parse::<usize>() {
        if idx < lines.len() {
            return Ok(idx);
        }
        return Err(format!(
            "谱线序号 {idx} 越界（当前只有 {} 条谱线：{}）",
            lines.len(),
            join_names(lines)
        ));
    }

    if let Ok(lambda) = name.parse::<f64>()
        && let Some(idx) = lines
            .iter()
            .position(|l| (l.lambda_nm - lambda).abs() < 0.05)
    {
        return Ok(idx);
    }

    let norm = normalize_line_name(name);
    if let Some(idx) = lines
        .iter()
        .position(|l| normalize_line_name(&l.name) == norm)
    {
        return Ok(idx);
    }

    let candidates: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, l)| {
            let ln = normalize_line_name(&l.name);
            is_subsequence(&norm, &ln) || is_subsequence(&ln, &norm)
        })
        .map(|(i, _)| i)
        .collect();

    match candidates.as_slice() {
        [only] => Ok(*only),
        [] => Err(format!(
            "无法识别谱线 {name:?}，可用谱线：{}",
            join_names(lines)
        )),
        _ => Err(format!(
            "谱线 {name:?} 有歧义，可能是：{}",
            candidates
                .iter()
                .map(|&i| lines[i].name.as_str())
                .collect::<Vec<_>>()
                .join(" / ")
        )),
    }
}

fn join_names(lines: &[SpectralLine]) -> String {
    lines
        .iter()
        .map(|l| l.name.as_str())
        .collect::<Vec<_>>()
        .join(" / ")
}

/// `needle` 的字符是否按顺序出现在 `haystack` 里（不要求连续）。
///
/// 用它匹配谱线名，是为了容许 `黄I` 这种省掉"光"字的写法：
/// `黄1` 是 `黄光1` 的子序列，而 `黄1` 不是它的连续子串。
fn is_subsequence(needle: &str, haystack: &str) -> bool {
    let mut hay = haystack.chars();
    for n in needle.chars() {
        if !hay.any(|h| h == n) {
            return false;
        }
    }
    true
}

/// 谱线名归一化：罗马数字与 ASCII 写法拉平，去掉空白。
///
/// 这样 `黄Ⅰ`、`黄I`、`黄1`、`黄 Ⅰ` 都能命中同一条谱线。
fn normalize_line_name(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\u{2160}' | 'I' | 'i' => {
                // "II" 连写视为 Ⅱ
                if matches!(chars.peek(), Some('I') | Some('i')) {
                    chars.next();
                    out.push('2');
                } else {
                    out.push('1');
                }
            }
            '\u{2161}' => out.push('2'),
            c if c.is_whitespace() => {}
            c => out.extend(c.to_lowercase()),
        }
    }
    out
}

/// 两份实验报告里的实测数据，用来在界面上做"载入范例"和回归校验。
pub mod sample {
    use super::{GratingRecord, NewtonRecord};

    /// 实验3 报告表格的原始读数（k = 12…3 的左、右标尺读数，mm）。
    pub fn newton_report() -> Vec<NewtonRecord> {
        [
            (12, "5.843", "11.220"),
            (11, "5.940", "11.115"),
            (10, "6.033", "11.019"),
            (9, "6.139", "10.921"),
            (8, "6.262", "10.807"),
            (7, "6.382", "10.698"),
            (6, "6.508", "10.568"),
            (5, "6.641", "10.427"),
            (4, "6.784", "10.291"),
            (3, "6.940", "10.118"),
        ]
        .iter()
        .map(|&(k, left_mm, right_mm)| NewtonRecord {
            k: k.to_string(),
            left_mm: left_mm.to_string(),
            right_mm: right_mm.to_string(),
        })
        .collect()
    }

    /// 实验4 报告表 3-1 的原始读数（4 条谱线 × 3 个级次）。
    pub fn grating_report() -> Vec<GratingRecord> {
        [
            ("紫光", 1, "58°53′", "238°54′", "43°51′", "223°52′"),
            ("紫光", 2, "66°35′", "246°36′", "36°16′", "216°17′"),
            ("紫光", 3, "74°36′", "254°37′", "28°24′", "208°25′"),
            ("绿光", 1, "60°48′", "240°49′", "41°59′", "222°00′"),
            ("绿光", 2, "70°34′", "250°35′", "32°20′", "212°21′"),
            ("绿光", 3, "80°58′", "260°59′", "22°6′", "202°7′"),
            ("黄光Ⅰ", 1, "61°20′", "241°20′", "41°26′", "221°27′"),
            ("黄光Ⅰ", 2, "71°42′", "251°43′", "31°11′", "211°12′"),
            ("黄光Ⅰ", 3, "82°49′", "262°50′", "20°15′", "200°16′"),
            ("黄光Ⅱ", 1, "61°24′", "241°25′", "41°22′", "221°23′"),
            ("黄光Ⅱ", 2, "71°48′", "251°49′", "31°8′", "211°9′"),
            ("黄光Ⅱ", 3, "82°59′", "263°00′", "20°10′", "200°11′"),
        ]
        .iter()
        .map(
            |&(line, k, a_left, b_left, a_right, b_right)| GratingRecord {
                line: line.to_string(),
                k: k.to_string(),
                a_left: a_left.to_string(),
                b_left: b_left.to_string(),
                a_right: a_right.to_string(),
                b_right: b_right.to_string(),
            },
        )
        .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grating::GratingParams;
    use std::path::PathBuf;

    fn temp_path(name: &str) -> PathBuf {
        let mut p = std::env::temp_dir();
        p.push(format!("phys-lab-calc-{name}"));
        p
    }

    #[test]
    fn newton_round_trips() {
        let path = temp_path("newton-roundtrip.csv");
        let rows = sample::newton_report();
        write_newton_csv(&path, &rows).unwrap();
        let back = read_newton_csv(&path).unwrap();
        assert_eq!(back, rows);
    }

    #[test]
    fn grating_round_trips_with_degree_signs() {
        let path = temp_path("grating-roundtrip.csv");
        let rows = sample::grating_report();
        write_grating_csv(&path, &rows).unwrap();
        let back = read_grating_csv(&path).unwrap();
        assert_eq!(back, rows);
    }

    #[test]
    fn exported_file_starts_with_bom_and_crlf() {
        let path = temp_path("bom-check.csv");
        write_newton_csv(&path, &sample::newton_report()).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert!(bytes.starts_with(BOM), "导出必须带 UTF-8 BOM");
        assert!(
            bytes.windows(2).any(|w| w == b"\r\n"),
            "导出必须用 CRLF 换行"
        );
    }

    #[test]
    fn exported_angles_are_quoted() {
        let path = temp_path("quoted-angles.csv");
        write_grating_csv(&path, &sample::grating_report()).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("\"58°53′\""), "角度单元格必须加引号");
    }

    #[test]
    fn reads_semicolon_delimited_file_with_header() {
        let path = temp_path("semicolon.csv");
        std::fs::write(
            &path,
            "k;left_mm;right_mm\n12;5.843;11.220\n11;5.940;11.115\n",
        )
        .unwrap();
        let rows = read_newton_csv(&path).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].k, "12");
        assert_eq!(rows[1].right_mm, "11.115");
    }

    #[test]
    fn reads_tab_delimited_file() {
        let path = temp_path("tab.csv");
        std::fs::write(&path, "12\t5.843\t11.220\n").unwrap();
        let rows = read_newton_csv(&path).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].left_mm, "5.843");
    }

    #[test]
    fn tolerates_bom_crlf_and_trailing_empty_columns() {
        let path = temp_path("messy.csv");
        let mut bytes = BOM.to_vec();
        bytes.extend_from_slice(b"k,left_mm,right_mm,,\r\n12,5.843,11.220,,\r\n\r\n");
        std::fs::write(&path, bytes).unwrap();
        let rows = read_newton_csv(&path).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].k, "12");
    }

    #[test]
    fn decodes_gbk_encoded_file() {
        // 中文 Windows 的 Excel 另存 CSV 默认是 GBK
        let path = temp_path("gbk.csv");
        let text =
            "line,k,A_left,B_left,A_right,B_right\r\n紫光,1,58°53′,238°54′,43°51′,223°52′\r\n";
        let (bytes, _, _) = encoding_rs::GB18030.encode(text);
        std::fs::write(&path, bytes.as_ref()).unwrap();
        let rows = read_grating_csv(&path).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].line, "紫光");
        assert_eq!(rows[0].a_left, "58°53′");
    }

    #[test]
    fn reports_row_number_for_bad_angle() {
        let path = temp_path("bad-angle.csv");
        std::fs::write(
            &path,
            "line,k,A_left,B_left,A_right,B_right\n紫光,1,58°53′,238°54′,43°51′,223°52′\n绿光,2,58°75′,238°54′,43°51′,223°52′\n",
        )
        .unwrap();
        let err = read_grating_csv(&path).unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("第 3 行"), "错误信息应带行号，实际：{msg}");
        assert!(msg.contains("A左"), "错误信息应指出列名，实际：{msg}");
    }

    #[test]
    fn rejects_row_with_comma_inside_an_angle() {
        // 角度里写逗号会把一格拆成两列，后面所有列整体错位。
        // 照着错位的数据算比报错危险得多，所以必须拦下。
        let path = temp_path("comma-in-angle.csv");
        std::fs::write(
            &path,
            "line,k,A_left,B_left,A_right,B_right\n紫光,1,58,53,238°54′,43°51′,223°52′\n",
        )
        .unwrap();
        let err = read_grating_csv(&path).unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("第 2 行"), "实际：{msg}");
        assert!(msg.contains("逗号"), "错误信息应提示逗号问题，实际：{msg}");
    }

    #[test]
    fn rejects_too_few_columns() {
        let path = temp_path("short.csv");
        std::fs::write(&path, "12,5.843\n").unwrap();
        assert!(matches!(
            read_newton_csv(&path),
            Err(CsvError::Row { line: 1, .. })
        ));
    }

    #[test]
    fn empty_file_is_an_error() {
        let path = temp_path("empty.csv");
        std::fs::write(&path, "\n\n").unwrap();
        assert!(matches!(read_newton_csv(&path), Err(CsvError::Empty)));
    }

    #[test]
    fn resolves_line_by_name_index_and_wavelength() {
        let lines = GratingParams::default().lines;
        assert_eq!(resolve_line_index("紫光", &lines), Ok(0));
        assert_eq!(resolve_line_index("紫", &lines), Ok(0));
        assert_eq!(resolve_line_index("0", &lines), Ok(0));
        assert_eq!(resolve_line_index("435.9", &lines), Ok(0));
        assert_eq!(resolve_line_index("黄光Ⅰ", &lines), Ok(2));
        assert_eq!(resolve_line_index("黄I", &lines), Ok(2));
        assert_eq!(resolve_line_index("黄1", &lines), Ok(2));
        assert_eq!(resolve_line_index("黄光Ⅱ", &lines), Ok(3));
        assert_eq!(resolve_line_index("黄II", &lines), Ok(3));
        assert_eq!(resolve_line_index("黄2", &lines), Ok(3));
    }

    #[test]
    fn ambiguous_line_name_is_rejected() {
        let lines = GratingParams::default().lines;
        let err = resolve_line_index("黄", &lines).unwrap_err();
        assert!(err.contains("歧义"), "实际：{err}");
        assert!(
            err.contains("黄光Ⅰ") && err.contains("黄光Ⅱ"),
            "实际：{err}"
        );
    }

    #[test]
    fn unknown_line_name_lists_candidates() {
        let lines = GratingParams::default().lines;
        let err = resolve_line_index("红光", &lines).unwrap_err();
        assert!(err.contains("无法识别"), "实际：{err}");
        assert!(err.contains("紫光"), "实际：{err}");
    }

    #[test]
    fn out_of_range_index_is_rejected() {
        let lines = GratingParams::default().lines;
        assert!(resolve_line_index("9", &lines).is_err());
    }
}
