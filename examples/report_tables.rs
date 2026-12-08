//! 打印与两份实验报告逐格对应的计算表，用来人工核对公式链。
//!
//! ```bash
//! cargo run --example report_tables
//! ```
//!
//! 数据取自：
//! - `实验3  用牛顿环测定透镜的曲率半径  实验报告2.pdf` 第 3–4 页
//! - `实验4 分光计测量光栅常数 实验报告.pdf` 第 4 页表 3-1

use phys_lab_calc::angle::{format_dms, parse_angle_deg};
use phys_lab_calc::grating::{GratingParams, GratingReading, compute as compute_grating};
use phys_lab_calc::newton::{NewtonParams, RingReading, compute as compute_newton};

fn newton_readings() -> Vec<RingReading> {
    [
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
    ]
    .iter()
    .map(|&(k, left_mm, right_mm)| RingReading {
        k,
        left_mm,
        right_mm,
    })
    .collect()
}

fn grating_readings() -> Vec<GratingReading> {
    [
        (0usize, 1u32, "58°53′", "238°54′", "43°51′", "223°52′"),
        (0, 2, "66°35′", "246°36′", "36°16′", "216°17′"),
        (0, 3, "74°36′", "254°37′", "28°24′", "208°25′"),
        (1, 1, "60°48′", "240°49′", "41°59′", "222°00′"),
        (1, 2, "70°34′", "250°35′", "32°20′", "212°21′"),
        (1, 3, "80°58′", "260°59′", "22°6′", "202°7′"),
        (2, 1, "61°20′", "241°20′", "41°26′", "221°27′"),
        (2, 2, "71°42′", "251°43′", "31°11′", "211°12′"),
        (2, 3, "82°49′", "262°50′", "20°15′", "200°16′"),
        (3, 1, "61°24′", "241°25′", "41°22′", "221°23′"),
        (3, 2, "71°48′", "251°49′", "31°8′", "211°9′"),
        (3, 3, "82°59′", "263°00′", "20°10′", "200°11′"),
    ]
    .iter()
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

fn main() {
    println!("========== 实验3 牛顿环 ==========");
    let n = compute_newton(&newton_readings(), &NewtonParams::default()).unwrap();
    println!(
        "{:>3} {:>8} {:>8} {:>8} {:>12} {:>12} {:>12}",
        "k", "左", "右", "d", "d²", "Δd²", "R(m)"
    );
    for r in &n.rows {
        println!(
            "{:>3} {:>8.3} {:>8.3} {:>8.3} {:>12.6} {:>12} {:>12}",
            r.k,
            r.left_mm,
            r.right_mm,
            r.d_mm,
            r.d2_mm2,
            r.delta_d2
                .map(|v| format!("{v:.6}"))
                .unwrap_or_else(|| "-".into()),
            r.r_m
                .map(|v| format!("{v:.9}"))
                .unwrap_or_else(|| "-".into()),
        );
    }
    println!("R̄ = {:.6} m  (报告写 0.886 m)", n.r_mean_m);
    println!(
        "相对误差：全精度 {:.4}%  /  报告口径（R̄ 取 0.001 m）{:.4}%  (报告写 3.6%)",
        n.rel_err_pct, n.rel_err_pct_report
    );
    println!(
        "u_A = {:.6} m, u_B = {:.6} m, u_c = {:.6} m, U(k=2) = {:.6} m",
        n.u_a_m, n.u_b_m, n.u_c_m, n.u_expanded_m
    );
    if let Some(f) = n.fit {
        println!(
            "d²-k 拟合：斜率 = {:.6} mm²/圈, 截距 = {:.6}, R² = {:.6}",
            f.slope, f.intercept, f.r_squared
        );
        println!("拟合 R = {:.6} m", n.r_from_fit_m.unwrap());
    }

    println!();
    println!("========== 实验4 分光计 ==========");
    let g = compute_grating(&grating_readings(), &GratingParams::default()).unwrap();
    println!(
        "{:<6} {:>2} {:>9} {:>9} {:>9} {:>9} {:>10} {:>9} {:>10}",
        "谱线", "k", "A左", "B左", "A右", "B右", "θ", "θ(rad)", "d(10⁻³mm)"
    );
    for r in &g.rows {
        println!(
            "{:<6} {:>2} {:>9} {:>9} {:>9} {:>9} {:>10} {:>9.4} {:>10.4}",
            g.lines
                .iter()
                .find(|l| l.line_index == r.line_index)
                .map(|l| l.name.as_str())
                .unwrap_or("?"),
            r.k,
            format_dms(r.a_left_deg),
            format_dms(r.b_left_deg),
            format_dms(r.a_right_deg),
            format_dms(r.b_right_deg),
            format_dms(r.theta_deg),
            r.theta_rad,
            r.d_nm / 1e3,
        );
    }
    println!();
    println!("d0 = 1/N = {:.4} ×10⁻³ mm", g.d0_nm / 1e3);
    for l in &g.lines {
        println!(
            "{:<6} d̄ = {:.4}×10⁻³ mm  百分差：全精度 {:.4}%  /  报告口径 {:.4}%",
            l.name,
            l.d_mean_nm / 1e3,
            l.rel_err_pct,
            l.rel_err_pct_report
        );
        println!(
            "       u_A = {:.4} nm, u_B = {:.4} nm, u_c = {:.4} nm, U = {:.4} nm (相对 {:.4}%)",
            l.u_a_nm,
            l.u_b_nm,
            l.u_c_nm,
            l.u_expanded_nm,
            l.u_expanded_nm / l.d_mean_nm * 100.0
        );
        if let Some(f) = l.fit {
            println!(
                "       sinθ-k 拟合：斜率 = {:.6e}, R² = {:.8}, 拟合 d = {:.4}×10⁻³ mm",
                f.slope,
                f.r_squared,
                l.d_from_fit_nm.unwrap() / 1e3
            );
        }
    }
    println!(
        "总平均 d̄ = {:.4}×10⁻³ mm, 相对误差 = {:.4}%, 四线离散 = {:.4}%",
        g.d_overall_mean_nm / 1e3,
        g.overall_rel_err_pct,
        g.spread_pct
    );
}
