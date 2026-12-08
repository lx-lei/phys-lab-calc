//! 实验3：用牛顿环测定透镜的曲率半径。
//!
//! 计算链（与实验报告表一致）：
//!
//! ```text
//! d        = 右读数 - 左读数                    (mm)
//! d²                                            (mm²)
//! Δd²      = dm² - dn²          (m - n = delta_k)  (mm²)
//! R        = Δd² / (4 · (m-n) · λ)              (mm → m)
//! R̄        = 各组 R 的平均
//! ε        = |R̄ - R标| / R标 × 100%
//! ```
//!
//! 不确定度按 GUM 简化方案：
//!
//! - **A 类**：各组 R 的样本标准差 `s / √n`
//! - **B 类**：读数显微镜单次读数误差限 `Δ仪` 按均匀分布，
//!   `u(d) = √2·Δ仪/√3`，`u(d²) = 2d·u(d)`，再传播到 R
//! - 合成 `u_c = √(u_A² + u_B²)`，扩展不确定度 `U = 2·u_c`
//!
//! 报告范例里 m 取 12…8、n 取 7…3，两组环互不重叠，
//! 所以各组 R 的 B 类分量相互独立，均值的 B 类不确定度按 `√Σu_i² / n` 合成。

use crate::stats::{LinearFit, linear_fit, mean, std_dev_sample};
use thiserror::Error;

/// 一个暗环的原始读数（标尺读数，单位 mm）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RingReading {
    /// 暗环级次 k。
    pub k: u32,
    /// 左侧标尺读数。
    pub left_mm: f64,
    /// 右侧标尺读数。
    pub right_mm: f64,
}

/// 实验3 的已知量与仪器参数。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NewtonParams {
    /// 单色光波长，报告范例为钠黄光 589.3 nm。
    pub lambda_nm: f64,
    /// 级次差 m - n，报告范例取 5。
    pub delta_k: u32,
    /// 透镜曲率半径标定值 R标，报告范例为 855 mm。
    pub r_ref_mm: f64,
    /// 读数显微镜单次读数的误差限，界面可改，默认 0.01 mm。
    pub delta_inst_mm: f64,
}

impl Default for NewtonParams {
    fn default() -> Self {
        Self {
            lambda_nm: 589.3,
            delta_k: 5,
            r_ref_mm: 855.0,
            delta_inst_mm: 0.01,
        }
    }
}

/// 计算后的单行结果，对应报告表格的一行。
#[derive(Debug, Clone, PartialEq)]
pub struct RingRow {
    pub k: u32,
    pub left_mm: f64,
    pub right_mm: f64,
    /// 直径 d = 右 - 左 (mm)
    pub d_mm: f64,
    /// 直径平方 (mm²)
    pub d2_mm2: f64,
    /// 配对的低阶环级次 n；无法配对时为 `None`。
    pub pair_n: Option<u32>,
    /// 相隔 delta_k 圈的直径平方之差 dm² - dn² (mm²)
    pub delta_d2: Option<f64>,
    /// 由该组算出的曲率半径 (m)
    pub r_m: Option<f64>,
    /// 该组 R 的 B 类不确定度 (m)
    pub u_b_r_m: Option<f64>,
}

/// 实验3 的完整计算结果。
#[derive(Debug, Clone, PartialEq)]
pub struct NewtonResult {
    pub rows: Vec<RingRow>,
    /// 各组 R (m)，顺序与 `rows` 中有配对的行一致。
    pub r_values_m: Vec<f64>,
    /// R̄ (m)
    pub r_mean_m: f64,
    /// 相对误差 ε (%)，用**未舍入**的 R̄ 计算
    pub rel_err_pct: f64,
    /// 报告口径的相对误差 (%)：先把 R̄ 舍入到 0.001 m（报告表格的精度）再与 R标 比较。
    ///
    /// 报告范例写 3.6%，全精度是 3.67%——差别来自这里，
    /// 界面同时给出两个值，避免"程序算的跟报告对不上"的困惑。
    pub rel_err_pct_report: f64,
    /// A 类不确定度 (m)
    pub u_a_m: f64,
    /// B 类不确定度 (m)
    pub u_b_m: f64,
    /// 合成不确定度 (m)
    pub u_c_m: f64,
    /// 扩展不确定度 U = 2·u_c (m)
    pub u_expanded_m: f64,
    /// d²-k 最小二乘拟合
    pub fit: Option<LinearFit>,
    /// 由拟合斜率得到的第二种 R 估计 (m)：斜率 = 4λR
    pub r_from_fit_m: Option<f64>,
}

/// 实验3 的输入校验错误。
#[derive(Debug, Error, PartialEq)]
pub enum NewtonError {
    #[error("级次差 m-n 必须大于 0")]
    ZeroDeltaK,
    #[error("波长必须为正数，当前为 {0} nm")]
    BadLambda(f64),
    #[error("标定值必须为正数，当前为 {0} mm")]
    BadRef(f64),
    #[error("仪器误差限不能为负，当前为 {0} mm")]
    BadDeltaInst(f64),
    #[error("环次重复：k = {0}")]
    DuplicateRing(u32),
    #[error("直径必须为正：k = {0} 时右读数 {1} 不大于左读数 {2}")]
    NonPositiveDiameter(u32, f64, f64),
    #[error("找不到任何满足 m - n = {0} 的环对，请检查环次范围是否连续覆盖了 {0} 圈")]
    NoPairs(u32),
    #[error("环对只有 {0} 组，无法估计 A 类不确定度（至少需要 2 组）")]
    TooFewPairs(usize),
}

/// 报告口径的相对误差：先把 R̄ 舍入到 0.001 m 再与 R标 比较。
///
/// 报告范例 R̄ 写 0.886 m、相对误差写 3.6%，
/// 而用未舍入的 R̄ = 0.886365 m 算出来是 3.67%。
pub fn rel_err_from_rounded_mean(r_mean_m: f64, r_ref_mm: f64) -> f64 {
    let rounded_mm = (r_mean_m * 1000.0).round();
    (rounded_mm - r_ref_mm).abs() / r_ref_mm * 100.0
}

/// 执行实验3 的完整计算。
///
/// # Errors
///
/// 参数非法、环次重复、直径非正、找不到配对或配对不足 2 组时返回错误。
pub fn compute(readings: &[RingReading], p: &NewtonParams) -> Result<NewtonResult, NewtonError> {
    if p.delta_k == 0 {
        return Err(NewtonError::ZeroDeltaK);
    }
    if !p.lambda_nm.is_finite() || p.lambda_nm <= 0.0 {
        return Err(NewtonError::BadLambda(p.lambda_nm));
    }
    if !p.r_ref_mm.is_finite() || p.r_ref_mm <= 0.0 {
        return Err(NewtonError::BadRef(p.r_ref_mm));
    }
    if p.delta_inst_mm < 0.0 {
        return Err(NewtonError::BadDeltaInst(p.delta_inst_mm));
    }

    // 波长换算成 mm，与 d² 的单位保持一致
    let lambda_mm = p.lambda_nm * 1e-6;
    // 单次读数按均匀分布，B 类分量 u(读数) = Δ仪/√3；
    // d = 右 - 左 由两次独立读数相减，故 u(d) = √2·Δ仪/√3
    let u_d = 2f64.sqrt() * p.delta_inst_mm / 3f64.sqrt();

    let mut rows: Vec<RingRow> = Vec::with_capacity(readings.len());
    for r in readings {
        if rows.iter().any(|x| x.k == r.k) {
            return Err(NewtonError::DuplicateRing(r.k));
        }
        let d = r.right_mm - r.left_mm;
        if !d.is_finite() || d <= 0.0 {
            return Err(NewtonError::NonPositiveDiameter(r.k, r.right_mm, r.left_mm));
        }
        rows.push(RingRow {
            k: r.k,
            left_mm: r.left_mm,
            right_mm: r.right_mm,
            d_mm: d,
            d2_mm2: d * d,
            pair_n: None,
            delta_d2: None,
            r_m: None,
            u_b_r_m: None,
        });
    }

    // 配对：级次 m 的环若存在级次 m - delta_k 的环，就组成一组。
    let denom = 4.0 * f64::from(p.delta_k) * lambda_mm;
    let mut r_values_m = Vec::new();
    let mut u_b_list = Vec::new();

    for i in 0..rows.len() {
        let m = rows[i].k;
        if m < p.delta_k {
            continue;
        }
        let target = m - p.delta_k;
        let Some(j) = rows.iter().position(|x| x.k == target) else {
            continue;
        };
        // 先把需要的值拷出来，避免与后面的可变借用冲突
        let d_m = rows[i].d_mm;
        let d2_m = rows[i].d2_mm2;
        let d_n = rows[j].d_mm;
        let d2_n = rows[j].d2_mm2;

        let delta_d2 = d2_m - d2_n;
        let r_mm = delta_d2 / denom;
        // u(d²) = 2d·u(d)，两组之差独立合成
        let u_d2_m = 2.0 * d_m * u_d;
        let u_d2_n = 2.0 * d_n * u_d;
        let u_delta_d2 = (u_d2_m * u_d2_m + u_d2_n * u_d2_n).sqrt();
        let u_b_r_m = u_delta_d2 / denom / 1000.0;

        let row = &mut rows[i];
        row.pair_n = Some(target);
        row.delta_d2 = Some(delta_d2);
        row.r_m = Some(r_mm / 1000.0);
        row.u_b_r_m = Some(u_b_r_m);
        r_values_m.push(r_mm / 1000.0);
        u_b_list.push(u_b_r_m);
    }

    if r_values_m.is_empty() {
        return Err(NewtonError::NoPairs(p.delta_k));
    }
    if r_values_m.len() < 2 {
        return Err(NewtonError::TooFewPairs(r_values_m.len()));
    }

    let n = r_values_m.len() as f64;
    let r_mean_m = mean(&r_values_m).ok_or(NewtonError::TooFewPairs(r_values_m.len()))?;
    let rel_err_pct = (r_mean_m * 1000.0 - p.r_ref_mm).abs() / p.r_ref_mm * 100.0;
    let rel_err_pct_report = rel_err_from_rounded_mean(r_mean_m, p.r_ref_mm);

    // A 类：s / √n
    let s = std_dev_sample(&r_values_m).ok_or(NewtonError::TooFewPairs(r_values_m.len()))?;
    let u_a_m = s / n.sqrt();
    // B 类：各组 R 的 B 类分量相互独立，均值的不确定度按 √Σu_i² / n 合成
    let u_b_m = u_b_list.iter().map(|u| u * u).sum::<f64>().sqrt() / n;
    let u_c_m = (u_a_m * u_a_m + u_b_m * u_b_m).sqrt();
    let u_expanded_m = 2.0 * u_c_m;

    // d²-k 线性拟合：d² = 4λR·k + 常数，斜率 = 4λR
    let xs: Vec<f64> = rows.iter().map(|r| f64::from(r.k)).collect();
    let ys: Vec<f64> = rows.iter().map(|r| r.d2_mm2).collect();
    let fit = linear_fit(&xs, &ys);
    let r_from_fit_m = fit.map(|f| f.slope / (4.0 * lambda_mm) / 1000.0);

    Ok(NewtonResult {
        rows,
        r_values_m,
        r_mean_m,
        rel_err_pct,
        rel_err_pct_report,
        u_a_m,
        u_b_m,
        u_c_m,
        u_expanded_m,
        fit,
        r_from_fit_m,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reading(k: u32, left: f64, right: f64) -> RingReading {
        RingReading {
            k,
            left_mm: left,
            right_mm: right,
        }
    }

    fn close(a: f64, b: f64, eps: f64) -> bool {
        (a - b).abs() < eps
    }

    #[test]
    fn rejects_zero_delta_k() {
        let p = NewtonParams {
            delta_k: 0,
            ..Default::default()
        };
        assert_eq!(
            compute(&[reading(12, 5.0, 11.0)], &p),
            Err(NewtonError::ZeroDeltaK)
        );
    }

    #[test]
    fn rejects_duplicate_rings() {
        let rs = [reading(12, 5.843, 11.220), reading(12, 5.9, 11.1)];
        assert_eq!(
            compute(&rs, &NewtonParams::default()),
            Err(NewtonError::DuplicateRing(12))
        );
    }

    #[test]
    fn rejects_non_positive_diameter() {
        let rs = [reading(12, 11.220, 5.843)];
        assert!(matches!(
            compute(&rs, &NewtonParams::default()),
            Err(NewtonError::NonPositiveDiameter(12, _, _))
        ));
    }

    #[test]
    fn reports_missing_pairs() {
        // 只有 12 和 11，凑不出 m-n=5 的配对
        let rs = [reading(12, 5.843, 11.220), reading(11, 5.940, 11.115)];
        assert_eq!(
            compute(&rs, &NewtonParams::default()),
            Err(NewtonError::NoPairs(5))
        );
    }

    #[test]
    fn reports_too_few_pairs() {
        // 只凑出 1 组，无法估计 A 类不确定度
        let rs = [reading(12, 5.843, 11.220), reading(7, 6.382, 10.698)];
        assert_eq!(
            compute(&rs, &NewtonParams::default()),
            Err(NewtonError::TooFewPairs(1))
        );
    }

    #[test]
    fn pairing_skips_rings_without_partner() {
        // k=12..3 中，12..8 能配对，7..3 只提供 d²
        let rs = [
            reading(12, 5.843, 11.220),
            reading(11, 5.940, 11.115),
            reading(10, 6.033, 11.019),
            reading(9, 6.139, 10.921),
            reading(8, 6.262, 10.807),
            reading(7, 6.382, 10.698),
            reading(6, 6.508, 10.568),
            reading(5, 6.641, 10.427),
            reading(4, 6.784, 10.291),
            reading(3, 6.940, 10.118),
        ];
        let res = compute(&rs, &NewtonParams::default()).unwrap();
        let paired: Vec<u32> = res
            .rows
            .iter()
            .filter(|r| r.pair_n.is_some())
            .map(|r| r.k)
            .collect();
        assert_eq!(paired, vec![12, 11, 10, 9, 8]);
        assert!(close(res.rows[0].d_mm, 5.377, 1e-9));
        assert!(close(res.rows[0].d2_mm2, 28.912129, 1e-6));
        assert_eq!(res.rows[0].pair_n, Some(7));
        assert!(close(res.rows[0].delta_d2.unwrap(), 10.284273, 1e-6));
        assert!(close(res.rows[0].r_m.unwrap(), 0.872583828, 1e-6));
    }

    #[test]
    fn uncertainty_is_positive_and_expanded_is_twice_combined() {
        let rs = [
            reading(12, 5.843, 11.220),
            reading(11, 5.940, 11.115),
            reading(10, 6.033, 11.019),
            reading(9, 6.139, 10.921),
            reading(8, 6.262, 10.807),
            reading(7, 6.382, 10.698),
            reading(6, 6.508, 10.568),
            reading(5, 6.641, 10.427),
            reading(4, 6.784, 10.291),
            reading(3, 6.940, 10.118),
        ];
        let res = compute(&rs, &NewtonParams::default()).unwrap();
        assert!(res.u_a_m > 0.0);
        assert!(res.u_b_m > 0.0);
        assert!(close(res.u_expanded_m, 2.0 * res.u_c_m, 1e-12));
    }

    #[test]
    fn zero_instrument_error_leaves_only_type_a() {
        let rs = [
            reading(12, 5.843, 11.220),
            reading(11, 5.940, 11.115),
            reading(7, 6.382, 10.698),
            reading(6, 6.508, 10.568),
        ];
        let p = NewtonParams {
            delta_inst_mm: 0.0,
            ..Default::default()
        };
        let res = compute(&rs, &p).unwrap();
        assert_eq!(res.u_b_m, 0.0);
        assert!(close(res.u_c_m, res.u_a_m, 1e-12));
    }
}
