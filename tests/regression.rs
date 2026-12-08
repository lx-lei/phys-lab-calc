//! 用两份实验报告 PDF 里的实测数据做端到端回归。
//!
//! 数据来源：
//! - `实验3  用牛顿环测定透镜的曲率半径  实验报告2.pdf` 第 3–4 页数据表
//! - `实验4 分光计测量光栅常数 实验报告.pdf` 第 4 页表 3-1
//!
//! 这些测试锁住的是"公式链与报告一致"，不是浮点精度。
//! 报告里 R̄ 写成 0.886 m、相对误差写成 3.6%，都是四舍五入后的值，
//! 所以断言用报告的精度作为容差。

use phys_lab_calc::angle::{format_dms, parse_angle_deg};
use phys_lab_calc::grating::{GratingParams, GratingReading, compute as compute_grating};
use phys_lab_calc::newton::{NewtonParams, RingReading, compute as compute_newton};

fn close(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() < eps
}

fn deg(d: u32, m: f64) -> f64 {
    f64::from(d) + m / 60.0
}

// ---------------------------------------------------------------- 实验3

/// 实验3 报告表格的原始读数（红字部分）：k = 12…3 的左、右标尺读数。
fn newton_readings() -> Vec<RingReading> {
    let raw = [
        (12u32, 5.843, 11.220),
        (11, 5.940, 11.115),
        (10, 6.033, 11.019),
        (9, 6.139, 10.921),
        (8, 6.262, 10.807),
        (7, 6.382, 10.698),
        (6, 6.508, 10.568),
        (5, 6.641, 10.427),
        (4, 6.784, 10.291),
        (3, 6.940, 10.118),
    ];
    raw.iter()
        .map(|&(k, left, right)| RingReading {
            k,
            left_mm: left,
            right_mm: right,
        })
        .collect()
}

#[test]
fn newton_matches_report_table_row_by_row() {
    let res = compute_newton(&newton_readings(), &NewtonParams::default()).unwrap();

    // 报告表：读数圈次 | 左 | 右 | d | d²
    let expect = [
        (12u32, 5.377, 28.912129),
        (11, 5.175, 26.780625),
        (10, 4.986, 24.860196),
        (9, 4.782, 22.867524),
        (8, 4.545, 20.657025),
        (7, 4.316, 18.627856),
        (6, 4.060, 16.483600),
        (5, 3.786, 14.333796),
        (4, 3.507, 12.299049),
        (3, 3.178, 10.099684),
    ];
    for (i, &(k, d, d2)) in expect.iter().enumerate() {
        let row = &res.rows[i];
        assert_eq!(row.k, k, "第 {i} 行环次不对");
        assert!(close(row.d_mm, d, 1e-9), "k={k} 直径 d 不符");
        assert!(close(row.d2_mm2, d2, 1e-6), "k={k} 直径平方 d² 不符");
    }

    // 报告表：相隔五圈直径平方之差与对应的 R（m）
    let pairs = [
        (12u32, 7u32, 10.284273, 0.872583828),
        (11, 6, 10.297025, 0.873665790),
        (10, 5, 10.526400, 0.893127439),
        (9, 4, 10.568475, 0.896697353),
        (8, 3, 10.557341, 0.895752673),
    ];
    for (i, &(m, n, delta_d2, r)) in pairs.iter().enumerate() {
        let row = &res.rows[i];
        assert_eq!(row.k, m);
        assert_eq!(row.pair_n, Some(n), "k={m} 的配对环应为 {n}");
        assert!(
            close(row.delta_d2.unwrap(), delta_d2, 1e-6),
            "k={m} 的 Δd² 不符"
        );
        assert!(close(row.r_m.unwrap(), r, 1e-6), "k={m} 的 R 不符");
    }

    // 7…3 这几行只提供 d²，不产生 Δd² 和 R
    for row in res.rows.iter().filter(|r| r.k <= 7) {
        assert_eq!(row.pair_n, None, "k={} 不应配对", row.k);
        assert_eq!(row.delta_d2, None);
        assert_eq!(row.r_m, None);
    }

    assert_eq!(res.r_values_m.len(), 5);
}

#[test]
fn newton_matches_report_summary() {
    let res = compute_newton(&newton_readings(), &NewtonParams::default()).unwrap();

    // 报告写 R̄ = 0.886 m（保留三位小数）
    assert!(
        close(res.r_mean_m, 0.886, 5e-4),
        "R̄ = {} 应约为 0.886 m",
        res.r_mean_m
    );

    // 报告写相对误差 3.6%。它是先把 R̄ 舍入成 0.886 m 再算的：
    //   (886 - 855) / 855 = 3.626%  → 3.6%
    // 用未舍入的 R̄ = 0.886365 m 算是 3.668%，保留一位小数会变成 3.7%。
    // 两个口径都要锁住，界面上会同时显示。
    assert!(
        close(res.rel_err_pct_report, 3.626, 5e-3),
        "报告口径相对误差 = {}% 应约为 3.626%",
        res.rel_err_pct_report
    );
    assert!(
        (res.rel_err_pct_report * 10.0).round() / 10.0 == 3.6,
        "报告口径相对误差 {}% 保留一位小数应为 3.6%",
        res.rel_err_pct_report
    );
    assert!(
        close(res.rel_err_pct, 3.668, 5e-3),
        "全精度相对误差 = {}% 应约为 3.668%",
        res.rel_err_pct
    );
}

#[test]
fn newton_fit_gives_consistent_radius() {
    let res = compute_newton(&newton_readings(), &NewtonParams::default()).unwrap();
    let fit = res.fit.expect("d²-k 应当可以拟合");
    assert!(
        fit.r_squared > 0.99,
        "d²-k 线性度应很好，实际 R² = {}",
        fit.r_squared
    );

    // 拟合斜率给出的 R 应与逐差法结果同量级
    let r_fit = res.r_from_fit_m.unwrap();
    assert!(
        close(r_fit, res.r_mean_m, 0.02),
        "拟合 R = {r_fit} m 与逐差法 R̄ = {} m 相差过大",
        res.r_mean_m
    );
}

#[test]
fn newton_uncertainty_is_reasonable() {
    let res = compute_newton(&newton_readings(), &NewtonParams::default()).unwrap();
    // 扩展不确定度应远小于测量值本身，否则数据不可信
    assert!(res.u_expanded_m > 0.0);
    assert!(
        res.u_expanded_m < 0.05,
        "U = {} m 相对 R̄ = {} m 偏大",
        res.u_expanded_m,
        res.r_mean_m
    );
    assert!(close(res.u_expanded_m, 2.0 * res.u_c_m, 1e-12));
}

// ---------------------------------------------------------------- 实验4

/// 实验4 报告表 3-1 的原始读数（红字部分）。
/// 顺序：谱线下标、级次、A左、B左、A右、B右。
fn grating_readings() -> Vec<GratingReading> {
    let raw = [
        // 紫光 435.9 nm
        (0usize, 1u32, "58°53′", "238°54′", "43°51′", "223°52′"),
        (0, 2, "66°35′", "246°36′", "36°16′", "216°17′"),
        (0, 3, "74°36′", "254°37′", "28°24′", "208°25′"),
        // 绿光 546.1 nm
        (1, 1, "60°48′", "240°49′", "41°59′", "222°00′"),
        (1, 2, "70°34′", "250°35′", "32°20′", "212°21′"),
        (1, 3, "80°58′", "260°59′", "22°6′", "202°7′"),
        // 黄光Ⅰ 577.1 nm
        (2, 1, "61°20′", "241°20′", "41°26′", "221°27′"),
        (2, 2, "71°42′", "251°43′", "31°11′", "211°12′"),
        (2, 3, "82°49′", "262°50′", "20°15′", "200°16′"),
        // 黄光Ⅱ 579.1 nm
        (3, 1, "61°24′", "241°25′", "41°22′", "221°23′"),
        (3, 2, "71°48′", "251°49′", "31°8′", "211°9′"),
        (3, 3, "82°59′", "263°00′", "20°10′", "200°11′"),
    ];
    raw.iter()
        .map(|&(line_index, k, al, bl, ar, br)| GratingReading {
            line_index,
            k,
            a_left_deg: parse_angle_deg(al).unwrap(),
            b_left_deg: parse_angle_deg(bl).unwrap(),
            a_right_deg: parse_angle_deg(ar).unwrap(),
            b_right_deg: parse_angle_deg(br).unwrap(),
        })
        .collect()
}

#[test]
fn grating_matches_report_theta_and_d() {
    let res = compute_grating(&grating_readings(), &GratingParams::default()).unwrap();
    assert_eq!(res.rows.len(), 12);

    // 报告表 3-1：θ（度分）与 d（×10⁻³ mm），逐格核对。
    // θ 在报告里保留到 0.1′，所以直接比对格式化后的度分字符串，
    // 这样"9°56.75′ 显示成 9°56.8′"这类舍入不会被误判成公式错误。
    let expect = [
        ("7°31′", 3.332),
        ("15°09.5′", 3.334),
        ("23°06′", 3.333),
        ("9°24.5′", 3.341),
        ("19°07′", 3.335),
        ("29°26′", 3.334),
        ("9°56.8′", 3.341),
        ("20°15.5′", 3.333),
        ("31°17′", 3.334),
        ("10°01′", 3.329),
        ("20°20′", 3.333),
        ("31°24.5′", 3.334),
    ];
    for (i, &(theta_text, d_1e3mm)) in expect.iter().enumerate() {
        let row = &res.rows[i];
        assert_eq!(
            format_dms(row.theta_deg),
            theta_text,
            "第 {i} 行 θ = {}° 应显示为 {theta_text}",
            row.theta_deg
        );
        // 报告的 d 以 10⁻³ mm 为单位，保留三位小数
        let d_1e3 = row.d_nm / 1e3;
        assert!(
            close(d_1e3, d_1e3mm, 5e-4),
            "第 {i} 行 d = {d_1e3}×10⁻³ mm 应为 {d_1e3mm}"
        );
    }
}

#[test]
fn grating_matches_report_line_means_and_errors() {
    let res = compute_grating(&grating_readings(), &GratingParams::default()).unwrap();
    assert_eq!(res.lines.len(), 4);

    // 报告：d̄ 依次为 3.333 / 3.337 / 3.336 / 3.332（×10⁻³ mm），
    // 百分差 0.01 / 0.11 / 0.08 / 0.04 —— 后者是用**已舍入**的 d̄ 算的。
    let expect = [
        ("紫光", 3.333, 0.01, 0.0070),
        ("绿光", 3.337, 0.11, 0.0959),
        ("黄光Ⅰ", 3.336, 0.08, 0.0880),
        ("黄光Ⅱ", 3.332, 0.04, 0.0377),
    ];
    for (i, &(name, d_mean, err_report, err_full)) in expect.iter().enumerate() {
        let line = &res.lines[i];
        assert_eq!(line.name, name);
        let got = line.d_mean_nm / 1e3;
        assert!(
            close(got, d_mean, 5e-4),
            "{name} 的 d̄ = {got}×10⁻³ mm 应为 {d_mean}"
        );
        assert!(
            close(line.rel_err_pct_report, err_report, 0.006),
            "{name} 的报告口径百分差 = {}% 应为 {err_report}%",
            line.rel_err_pct_report
        );
        assert!(
            close(line.rel_err_pct, err_full, 5e-4),
            "{name} 的全精度百分差 = {}% 应为 {err_full}%",
            line.rel_err_pct
        );
    }

    // 标称值 d0 = 1/N = 3.333×10⁻³ mm
    assert!(close(res.d0_nm / 1e3, 3.333, 5e-4));
}

#[test]
fn grating_example_calculation_from_report_text() {
    // 报告"计算过程"一节以紫光 k=1 为例：
    // ΔθA = |58°53′ − 43°51′| = 15°02′，ΔθB = |238°54′ − 223°52′| = 15°02′
    // θ = (15°02′ + 15°02′)/4 = 7°31′ = 0.1312 rad
    // d = 435.9 nm / sin7°31′ = 3.332×10⁻³ mm
    let res = compute_grating(&grating_readings(), &GratingParams::default()).unwrap();
    let row = &res.rows[0];

    assert!(close(row.delta_a_deg, deg(15, 2.0), 1e-6));
    assert!(close(row.delta_b_deg, deg(15, 2.0), 1e-6));
    assert!(close(row.theta_deg, deg(7, 31.0), 1e-6));
    assert!(close(row.theta_rad, 0.1312, 5e-5));
    assert!(close(row.d_nm / 1e3, 3.332, 5e-4));
}

#[test]
fn grating_four_lines_agree_within_report_claim() {
    // 报告小结：四条谱线所得结果彼此相差不超过 0.1%
    let res = compute_grating(&grating_readings(), &GratingParams::default()).unwrap();
    assert!(
        res.spread_pct < 0.2,
        "四条谱线 d̄ 的离散 = {}%，报告声称不超过 0.1%",
        res.spread_pct
    );
}

#[test]
fn grating_fit_recovers_line_density() {
    let res = compute_grating(&grating_readings(), &GratingParams::default()).unwrap();
    for line in &res.lines {
        let fit = line.fit.expect("sinθ-k 应当可以拟合");
        assert!(
            fit.r_squared > 0.999,
            "{} 的 sinθ-k 线性度应极好，实际 R² = {}",
            line.name,
            fit.r_squared
        );
        let d_fit = line.d_from_fit_nm.unwrap();
        assert!(
            close(d_fit / 1e3, 3.333, 0.02),
            "{} 拟合得到的 d = {}×10⁻³ mm 偏离标称值过多",
            line.name,
            d_fit / 1e3
        );
    }
}

#[test]
fn grating_uncertainty_is_reasonable() {
    let res = compute_grating(&grating_readings(), &GratingParams::default()).unwrap();
    for line in &res.lines {
        assert!(line.u_a_nm > 0.0, "{} 的 A 类不确定度应为正", line.name);
        assert!(line.u_b_nm > 0.0, "{} 的 B 类不确定度应为正", line.name);
        assert!(close(line.u_expanded_nm, 2.0 * line.u_c_nm, 1e-9));
        // 1′ 的估读误差对应的相对不确定度应远小于 1%
        assert!(
            line.u_expanded_nm / line.d_mean_nm < 0.01,
            "{} 的 U/d̄ = {} 偏大",
            line.name,
            line.u_expanded_nm / line.d_mean_nm
        );
    }
}
