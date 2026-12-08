//! 实验4：用分光计测量光栅常数。
//!
//! 计算链（与实验报告表一致）：
//!
//! ```text
//! ΔθA = |A左 - A右|      若 > 180° 则取 360° - ΔθA   (越过 0°/360° 刻线)
//! ΔθB = |B左 - B右|      同上
//! θ   = (ΔθA + ΔθB) / 4                              (度分 + 弧度)
//! d   = kλ / sinθ                                     (nm)
//! d̄   = 同一谱线各次 d 的平均
//! E   = |d̄ - d0| / d0 × 100%，d0 = 1/N
//! ```
//!
//! 不确定度按 GUM 简化方案：
//!
//! - **A 类**：同一谱线各次 d 的样本标准差 `s / √n`
//! - **B 类**：游标估读误差限 `Δ仪`（默认 1′）按均匀分布。
//!   `u(读数) = Δ仪/√3`，`u(ΔθA) = √2·u(读数)`，
//!   `u(θ) = √(u(ΔθA)² + u(ΔθB)²)/4 = Δ仪/(2√3)`，
//!   再由 `u(d)/d = cotθ · u(θ)` 传播
//! - 合成 `u_c = √(u_A² + u_B²)`，扩展不确定度 `U = 2·u_c`

use crate::stats::{LinearFit, linear_fit, mean, std_dev_sample};
use std::f64::consts::PI;
use thiserror::Error;

/// 一条谱线及其已知波长。
#[derive(Debug, Clone, PartialEq)]
pub struct SpectralLine {
    pub name: String,
    /// 波长 (nm)，已知标准值。
    pub lambda_nm: f64,
}

/// 一行原始读数：某谱线某级次在左右两个方位、A/B 两窗的度盘读数。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GratingReading {
    /// 对应 [`GratingParams::lines`] 的下标。
    pub line_index: usize,
    /// 光谱级次 k（实验中取 1、2、3）。
    pub k: u32,
    /// 左方位 A 窗读数（十进制度）。
    pub a_left_deg: f64,
    /// 左方位 B 窗读数（十进制度）。
    pub b_left_deg: f64,
    /// 右方位 A 窗读数（十进制度）。
    pub a_right_deg: f64,
    /// 右方位 B 窗读数（十进制度）。
    pub b_right_deg: f64,
}

/// 实验4 的已知量与仪器参数。
#[derive(Debug, Clone, PartialEq)]
pub struct GratingParams {
    /// 谱线列表（含波长）。
    pub lines: Vec<SpectralLine>,
    /// 光栅每毫米刻线数 N，报告范例为 300 条/mm。
    pub lines_per_mm: f64,
    /// 游标单次读数的误差限（角分），界面可改，默认 1′。
    pub delta_inst_arcmin: f64,
}

impl Default for GratingParams {
    fn default() -> Self {
        Self {
            lines: vec![
                SpectralLine {
                    name: "紫光".into(),
                    lambda_nm: 435.9,
                },
                SpectralLine {
                    name: "绿光".into(),
                    lambda_nm: 546.1,
                },
                SpectralLine {
                    name: "黄光Ⅰ".into(),
                    lambda_nm: 577.1,
                },
                SpectralLine {
                    name: "黄光Ⅱ".into(),
                    lambda_nm: 579.1,
                },
            ],
            lines_per_mm: 300.0,
            delta_inst_arcmin: 1.0,
        }
    }
}

/// 计算后的单行结果。
#[derive(Debug, Clone, PartialEq)]
pub struct GratingRow {
    pub line_index: usize,
    pub k: u32,
    pub a_left_deg: f64,
    pub b_left_deg: f64,
    pub a_right_deg: f64,
    pub b_right_deg: f64,
    /// A 窗角差（已处理 360° 回绕）
    pub delta_a_deg: f64,
    /// B 窗角差（已处理 360° 回绕）
    pub delta_b_deg: f64,
    /// 衍射角（度）
    pub theta_deg: f64,
    /// 衍射角（弧度）
    pub theta_rad: f64,
    /// 光栅常数 (nm)
    pub d_nm: f64,
    /// 该次 d 的 B 类不确定度 (nm)
    pub u_b_d_nm: f64,
}

/// 单条谱线的汇总结果。
#[derive(Debug, Clone, PartialEq)]
pub struct LineSummary {
    pub line_index: usize,
    pub name: String,
    pub lambda_nm: f64,
    /// 该谱线各次 d 的平均 (nm)
    pub d_mean_nm: f64,
    /// 与标称值 d0 的相对误差 (%)，用**未舍入**的 d̄ 计算
    pub rel_err_pct: f64,
    /// 报告口径的相对误差 (%)：先把 d̄ 舍入到 10⁻³ mm 的三位小数（即 1 nm）再与 d0 比较。
    ///
    /// 报告范例绿光写 0.11%，全精度是 0.096%——差别来自这里。
    pub rel_err_pct_report: f64,
    pub u_a_nm: f64,
    pub u_b_nm: f64,
    pub u_c_nm: f64,
    /// 扩展不确定度 U = 2·u_c (nm)
    pub u_expanded_nm: f64,
    /// sinθ-k 最小二乘拟合
    pub fit: Option<LinearFit>,
    /// 由拟合斜率得到的第二种 d 估计 (nm)：斜率 = λ/d
    pub d_from_fit_nm: Option<f64>,
}

/// 实验4 的完整计算结果。
#[derive(Debug, Clone, PartialEq)]
pub struct GratingResult {
    pub rows: Vec<GratingRow>,
    pub lines: Vec<LineSummary>,
    /// 标称光栅常数 d0 = 1/N (nm)
    pub d0_nm: f64,
    /// 四条谱线 d̄ 的总平均 (nm)
    pub d_overall_mean_nm: f64,
    /// 总平均与标称值的相对误差 (%)
    pub overall_rel_err_pct: f64,
    /// 总平均与标称值的相对误差 (%)，报告口径（d̄ 先舍入到 1 nm）
    pub overall_rel_err_pct_report: f64,
    /// 各谱线 d̄ 之间的最大相对离散 (%)
    pub spread_pct: f64,
}

/// 实验4 的输入校验错误。
#[derive(Debug, Error, PartialEq)]
pub enum GratingError {
    #[error("至少需要一条谱线")]
    NoLines,
    #[error("谱线 {0} 的波长必须为正数，当前为 {1} nm")]
    BadLambda(String, f64),
    #[error("每毫米刻线数必须为正数，当前为 {0}")]
    BadLinesPerMm(f64),
    #[error("游标误差限不能为负，当前为 {0}′")]
    BadDeltaInst(f64),
    #[error("谱线下标越界：{0}")]
    BadLineIndex(usize),
    #[error("级次 k 必须大于 0（零级不含光栅常数信息），谱线 {0} 出现了 k = {1}")]
    ZeroOrder(String, u32),
    #[error("谱线 {0} 的 k = {1} 重复测量")]
    DuplicateMeasurement(String, u32),
    #[error("谱线 {0} 的衍射角 θ = {1}° 不在 (0, 90) 内，无法代入光栅方程")]
    BadTheta(String, f64),
    #[error("谱线 {0} 只有 {1} 次测量，无法估计 A 类不确定度（至少需要 2 次）")]
    TooFewMeasurements(String, usize),
}

/// 同一窗两次读数的角差；越过 0°/360° 刻线时取补角。
fn angle_diff_deg(left: f64, right: f64) -> f64 {
    let raw = (left - right).abs();
    if raw > 180.0 { 360.0 - raw } else { raw }
}

/// 报告口径的百分差：先把 d̄ 舍入到 1 nm（即 10⁻³ mm 的三位小数）再与 d0 比较。
///
/// 报告范例绿光 d̄ 写 3.337×10⁻³ mm、百分差写 0.11%，
/// 而用未舍入的 d̄ = 3.3365×10⁻³ mm 算出来是 0.096%。
pub fn rel_err_from_rounded_mean(d_mean_nm: f64, d0_nm: f64) -> f64 {
    (d_mean_nm.round() - d0_nm).abs() / d0_nm * 100.0
}

/// 执行实验4 的完整计算。
///
/// # Errors
///
/// 参数非法、谱线下标越界、级次为 0、重复测量、衍射角越界，
/// 或某条谱线测量不足 2 次时返回错误。
pub fn compute(
    readings: &[GratingReading],
    p: &GratingParams,
) -> Result<GratingResult, GratingError> {
    if p.lines.is_empty() {
        return Err(GratingError::NoLines);
    }
    for line in &p.lines {
        if !line.lambda_nm.is_finite() || line.lambda_nm <= 0.0 {
            return Err(GratingError::BadLambda(line.name.clone(), line.lambda_nm));
        }
    }
    if !p.lines_per_mm.is_finite() || p.lines_per_mm <= 0.0 {
        return Err(GratingError::BadLinesPerMm(p.lines_per_mm));
    }
    if p.delta_inst_arcmin < 0.0 {
        return Err(GratingError::BadDeltaInst(p.delta_inst_arcmin));
    }

    // 1′ = π/(180·60) rad；u(θ) = Δ仪/(2√3)
    let delta_inst_rad = p.delta_inst_arcmin * PI / (180.0 * 60.0);
    let u_theta = delta_inst_rad / (2.0 * 3f64.sqrt());

    let mut rows: Vec<GratingRow> = Vec::with_capacity(readings.len());
    for r in readings {
        let Some(line) = p.lines.get(r.line_index) else {
            return Err(GratingError::BadLineIndex(r.line_index));
        };
        if r.k == 0 {
            return Err(GratingError::ZeroOrder(line.name.clone(), r.k));
        }
        if rows
            .iter()
            .any(|x| x.line_index == r.line_index && x.k == r.k)
        {
            return Err(GratingError::DuplicateMeasurement(line.name.clone(), r.k));
        }

        let delta_a = angle_diff_deg(r.a_left_deg, r.a_right_deg);
        let delta_b = angle_diff_deg(r.b_left_deg, r.b_right_deg);
        let theta_deg = (delta_a + delta_b) / 4.0;
        if !(theta_deg > 0.0 && theta_deg < 90.0) {
            return Err(GratingError::BadTheta(line.name.clone(), theta_deg));
        }
        let theta_rad = theta_deg.to_radians();
        let sin_t = theta_rad.sin();
        let d_nm = f64::from(r.k) * line.lambda_nm / sin_t;
        // u(d)/d = cotθ · u(θ)
        let u_b_d_nm = d_nm * (theta_rad.cos() / sin_t) * u_theta;

        rows.push(GratingRow {
            line_index: r.line_index,
            k: r.k,
            a_left_deg: r.a_left_deg,
            b_left_deg: r.b_left_deg,
            a_right_deg: r.a_right_deg,
            b_right_deg: r.b_right_deg,
            delta_a_deg: delta_a,
            delta_b_deg: delta_b,
            theta_deg,
            theta_rad,
            d_nm,
            u_b_d_nm,
        });
    }

    let d0_nm = 1e6 / p.lines_per_mm;
    let mut lines = Vec::new();
    for (idx, line) in p.lines.iter().enumerate() {
        let mine: Vec<&GratingRow> = rows.iter().filter(|r| r.line_index == idx).collect();
        if mine.is_empty() {
            continue;
        }
        if mine.len() < 2 {
            return Err(GratingError::TooFewMeasurements(
                line.name.clone(),
                mine.len(),
            ));
        }

        let ds: Vec<f64> = mine.iter().map(|r| r.d_nm).collect();
        let n = ds.len() as f64;
        let d_mean_nm = mean(&ds)
            .ok_or_else(|| GratingError::TooFewMeasurements(line.name.clone(), mine.len()))?;
        let s = std_dev_sample(&ds)
            .ok_or_else(|| GratingError::TooFewMeasurements(line.name.clone(), mine.len()))?;
        let u_a_nm = s / n.sqrt();
        let u_b_nm = mine.iter().map(|r| r.u_b_d_nm.powi(2)).sum::<f64>().sqrt() / n;
        let u_c_nm = (u_a_nm * u_a_nm + u_b_nm * u_b_nm).sqrt();
        let u_expanded_nm = 2.0 * u_c_nm;

        let xs: Vec<f64> = mine.iter().map(|r| f64::from(r.k)).collect();
        let ys: Vec<f64> = mine.iter().map(|r| r.theta_rad.sin()).collect();
        let fit = linear_fit(&xs, &ys);
        // sinθ = (λ/d)·k，斜率 = λ/d
        let d_from_fit_nm = fit.map(|f| line.lambda_nm / f.slope);

        lines.push(LineSummary {
            line_index: idx,
            name: line.name.clone(),
            lambda_nm: line.lambda_nm,
            d_mean_nm,
            rel_err_pct: (d_mean_nm - d0_nm).abs() / d0_nm * 100.0,
            rel_err_pct_report: rel_err_from_rounded_mean(d_mean_nm, d0_nm),
            u_a_nm,
            u_b_nm,
            u_c_nm,
            u_expanded_nm,
            fit,
            d_from_fit_nm,
        });
    }

    if lines.is_empty() {
        return Err(GratingError::NoLines);
    }

    let means: Vec<f64> = lines.iter().map(|l| l.d_mean_nm).collect();
    let d_overall_mean_nm =
        mean(&means).ok_or_else(|| GratingError::TooFewMeasurements("全部谱线".into(), 0))?;
    let overall_rel_err_pct = (d_overall_mean_nm - d0_nm).abs() / d0_nm * 100.0;
    let overall_rel_err_pct_report = rel_err_from_rounded_mean(d_overall_mean_nm, d0_nm);

    let lo = means.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = means.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let spread_pct = (hi - lo) / d_overall_mean_nm * 100.0;

    Ok(GratingResult {
        rows,
        lines,
        d0_nm,
        d_overall_mean_nm,
        overall_rel_err_pct,
        overall_rel_err_pct_report,
        spread_pct,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, eps: f64) -> bool {
        (a - b).abs() < eps
    }

    fn params_one_line() -> GratingParams {
        GratingParams {
            lines: vec![SpectralLine {
                name: "紫光".into(),
                lambda_nm: 435.9,
            }],
            lines_per_mm: 300.0,
            delta_inst_arcmin: 1.0,
        }
    }

    #[test]
    fn angle_diff_takes_supplement_past_180() {
        // 越过 0° 刻线：|350 - 10| = 340 > 180，应取 20°
        assert!(close(angle_diff_deg(350.0, 10.0), 20.0, 1e-12));
        // 正常情况不做处理
        assert!(close(angle_diff_deg(58.0, 43.0), 15.0, 1e-12));
    }

    #[test]
    fn rejects_zero_order() {
        let p = params_one_line();
        let r = GratingReading {
            line_index: 0,
            k: 0,
            a_left_deg: 58.0,
            b_left_deg: 238.0,
            a_right_deg: 43.0,
            b_right_deg: 223.0,
        };
        assert!(matches!(
            compute(&[r], &p),
            Err(GratingError::ZeroOrder(_, 0))
        ));
    }

    #[test]
    fn rejects_out_of_range_line_index() {
        let p = params_one_line();
        let r = GratingReading {
            line_index: 3,
            k: 1,
            a_left_deg: 58.0,
            b_left_deg: 238.0,
            a_right_deg: 43.0,
            b_right_deg: 223.0,
        };
        assert_eq!(compute(&[r], &p), Err(GratingError::BadLineIndex(3)));
    }

    #[test]
    fn rejects_duplicate_measurement() {
        let p = params_one_line();
        let r = GratingReading {
            line_index: 0,
            k: 1,
            a_left_deg: 58.0,
            b_left_deg: 238.0,
            a_right_deg: 43.0,
            b_right_deg: 223.0,
        };
        assert!(matches!(
            compute(&[r, r], &p),
            Err(GratingError::DuplicateMeasurement(_, 1))
        ));
    }

    #[test]
    fn rejects_too_few_measurements() {
        let p = params_one_line();
        let r = GratingReading {
            line_index: 0,
            k: 1,
            a_left_deg: 58.0,
            b_left_deg: 238.0,
            a_right_deg: 43.0,
            b_right_deg: 223.0,
        };
        assert!(matches!(
            compute(&[r], &p),
            Err(GratingError::TooFewMeasurements(_, 1))
        ));
    }

    #[test]
    fn rejects_bad_theta() {
        let p = params_one_line();
        // 两窗读数完全相同 → θ = 0
        let r = GratingReading {
            line_index: 0,
            k: 1,
            a_left_deg: 50.0,
            b_left_deg: 230.0,
            a_right_deg: 50.0,
            b_right_deg: 230.0,
        };
        assert!(matches!(
            compute(&[r], &p),
            Err(GratingError::BadTheta(_, _))
        ));
    }

    #[test]
    fn d0_is_reciprocal_of_line_density() {
        let p = params_one_line();
        let rs = [
            GratingReading {
                line_index: 0,
                k: 1,
                a_left_deg: 58.0 + 53.0 / 60.0,
                b_left_deg: 238.0 + 54.0 / 60.0,
                a_right_deg: 43.0 + 51.0 / 60.0,
                b_right_deg: 223.0 + 52.0 / 60.0,
            },
            GratingReading {
                line_index: 0,
                k: 2,
                a_left_deg: 66.0 + 35.0 / 60.0,
                b_left_deg: 246.0 + 36.0 / 60.0,
                a_right_deg: 36.0 + 16.0 / 60.0,
                b_right_deg: 216.0 + 17.0 / 60.0,
            },
        ];
        let res = compute(&rs, &p).unwrap();
        assert!(close(res.d0_nm, 1e6 / 300.0, 1e-9));
        assert!(close(res.d0_nm, 3333.3333333, 1e-6));
    }
}
