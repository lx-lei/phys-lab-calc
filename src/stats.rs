//! 基础统计量与最小二乘线性拟合。

/// 算术平均。空切片返回 `None`。
pub fn mean(xs: &[f64]) -> Option<f64> {
    if xs.is_empty() {
        return None;
    }
    Some(xs.iter().sum::<f64>() / xs.len() as f64)
}

/// 样本标准差（除以 `n - 1`，即贝塞尔修正）。
///
/// 少于 2 个数据点时无定义，返回 `None`。
pub fn std_dev_sample(xs: &[f64]) -> Option<f64> {
    let n = xs.len();
    if n < 2 {
        return None;
    }
    let m = mean(xs)?;
    let ss: f64 = xs.iter().map(|x| (x - m) * (x - m)).sum();
    Some((ss / (n - 1) as f64).sqrt())
}

/// 最小二乘直线拟合 `y = intercept + slope * x` 的结果。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LinearFit {
    pub slope: f64,
    pub intercept: f64,
    /// 决定系数 R²，越接近 1 说明线性度越好。
    pub r_squared: f64,
    /// 斜率的标准误。数据点只有 2 个时自由度为 0，无定义，为 `None`。
    pub slope_std_err: Option<f64>,
    pub n: usize,
}

/// 对 `(xs, ys)` 做最小二乘直线拟合。
///
/// # 返回 `None` 的情况
///
/// - 两组数据长度不等或为空
/// - 少于 2 个点
/// - `xs` 全部相同（`x` 无方差，直线无法确定）
pub fn linear_fit(xs: &[f64], ys: &[f64]) -> Option<LinearFit> {
    if xs.len() != ys.len() || xs.len() < 2 {
        return None;
    }
    let mx = mean(xs)?;
    let my = mean(ys)?;

    let mut sxx = 0.0;
    let mut sxy = 0.0;
    let mut syy = 0.0;
    for (&x, &y) in xs.iter().zip(ys) {
        let dx = x - mx;
        let dy = y - my;
        sxx += dx * dx;
        sxy += dx * dy;
        syy += dy * dy;
    }
    if sxx == 0.0 {
        return None;
    }

    let slope = sxy / sxx;
    let intercept = my - slope * mx;
    let r_squared = if syy == 0.0 {
        1.0
    } else {
        sxy * sxy / (sxx * syy)
    };

    let slope_std_err = if xs.len() > 2 {
        let sse: f64 = xs
            .iter()
            .zip(ys)
            .map(|(&x, &y)| {
                let e = y - (intercept + slope * x);
                e * e
            })
            .sum();
        Some((sse / (xs.len() - 2) as f64 / sxx).sqrt())
    } else {
        None
    };

    Some(LinearFit {
        slope,
        intercept,
        r_squared,
        slope_std_err,
        n: xs.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn mean_of_empty_is_none() {
        assert_eq!(mean(&[]), None);
    }

    #[test]
    fn mean_and_std_dev() {
        let xs = [2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0];
        assert!(close(mean(&xs).unwrap(), 5.0));
        assert!(close(std_dev_sample(&xs).unwrap(), 2.138089935299395));
    }

    #[test]
    fn std_dev_needs_two_points() {
        assert_eq!(std_dev_sample(&[1.0]), None);
    }

    #[test]
    fn perfect_line_fit() {
        let xs = [1.0, 2.0, 3.0, 4.0];
        let ys = [3.0, 5.0, 7.0, 9.0]; // y = 1 + 2x
        let fit = linear_fit(&xs, &ys).unwrap();
        assert!(close(fit.slope, 2.0));
        assert!(close(fit.intercept, 1.0));
        assert!(close(fit.r_squared, 1.0));
        assert_eq!(fit.n, 4);
    }

    #[test]
    fn fit_rejects_mismatched_lengths() {
        assert_eq!(linear_fit(&[1.0, 2.0], &[1.0]), None);
    }

    #[test]
    fn fit_rejects_constant_x() {
        assert_eq!(linear_fit(&[2.0, 2.0, 2.0], &[1.0, 2.0, 3.0]), None);
    }

    #[test]
    fn two_point_fit_has_no_slope_std_err() {
        let fit = linear_fit(&[1.0, 2.0], &[3.0, 5.0]).unwrap();
        assert!(close(fit.slope, 2.0));
        assert_eq!(fit.slope_std_err, None);
    }
}
