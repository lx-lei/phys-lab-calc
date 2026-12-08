//! 实验3：用牛顿环测定透镜的曲率半径。

use crate::theme::{COMPUTED, ERROR, GOOD, MEASURED, computed, edit, measured, muted};
use eframe::egui::{self, Ui};
use egui_plot::{Corner, Legend, Line, Plot, PlotPoints, Points};
use phys_lab_calc::csv_io::{self, NewtonRecord};
use phys_lab_calc::newton::{NewtonParams, NewtonResult, RingReading, RingRow, compute};

/// 一行输入，保留字符串以便用户自由编辑。
#[derive(Debug, Clone)]
pub struct RowInput {
    pub k: String,
    pub left: String,
    pub right: String,
}

impl RowInput {
    fn is_blank(&self) -> bool {
        self.k.trim().is_empty() && self.left.trim().is_empty() && self.right.trim().is_empty()
    }
}

/// 计算结果或输入问题。
pub enum Outcome {
    Ok(Box<NewtonResult>),
    Problems(Vec<String>),
}

pub struct NewtonView {
    lambda_nm: String,
    delta_k: String,
    r_ref_mm: String,
    delta_inst_mm: String,
    rows: Vec<RowInput>,
    /// 与 `rows` 一一对应的计算结果；被跳过的空行是 `None`。
    computed: Vec<Option<RingRow>>,
    outcome: Outcome,
    pub notice: Option<(String, bool)>,
}

impl Default for NewtonView {
    fn default() -> Self {
        Self::new()
    }
}

impl NewtonView {
    pub fn new() -> Self {
        let mut view = Self {
            lambda_nm: "589.3".into(),
            delta_k: "5".into(),
            r_ref_mm: "855".into(),
            delta_inst_mm: "0.01".into(),
            rows: Vec::new(),
            computed: Vec::new(),
            outcome: Outcome::Problems(Vec::new()),
            notice: None,
        };
        view.set_ring_range(12, 10);
        view.recompute();
        view
    }

    /// 生成 k = k_max, k_max-1, … 共 count 行的空表。
    fn set_ring_range(&mut self, k_max: u32, count: usize) {
        self.rows = (0..count)
            .map(|i| RowInput {
                k: k_max.saturating_sub(i as u32).to_string(),
                left: String::new(),
                right: String::new(),
            })
            .collect();
    }

    pub fn load_sample(&mut self) {
        self.rows = csv_io::sample::newton_report()
            .into_iter()
            .map(|r| RowInput {
                k: r.k,
                left: r.left_mm,
                right: r.right_mm,
            })
            .collect();
        self.notice = Some(("已载入实验3 报告范例数据".into(), false));
        self.recompute();
    }

    fn clear(&mut self) {
        self.set_ring_range(12, 10);
        self.notice = Some(("已清空读数".into(), false));
        self.recompute();
    }

    fn import_csv(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("CSV 文件", &["csv", "txt"])
            .set_title("导入实验3 读数")
            .pick_file()
        else {
            return;
        };
        match csv_io::read_newton_csv(&path) {
            Ok(records) => {
                let n = records.len();
                self.rows = records
                    .into_iter()
                    .map(|r| RowInput {
                        k: r.k,
                        left: r.left_mm,
                        right: r.right_mm,
                    })
                    .collect();
                self.notice = Some((format!("已从 {} 导入 {n} 行", path.display()), false));
                self.recompute();
            }
            Err(e) => {
                self.notice = Some((format!("导入失败：{e}"), true));
            }
        }
    }

    fn export_csv(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("CSV 文件", &["csv"])
            .set_file_name("牛顿环读数.csv")
            .set_title("导出实验3 读数")
            .save_file()
        else {
            return;
        };
        let records: Vec<NewtonRecord> = self
            .rows
            .iter()
            .filter(|r| !r.is_blank())
            .map(|r| NewtonRecord {
                k: r.k.trim().to_string(),
                left_mm: r.left.trim().to_string(),
                right_mm: r.right.trim().to_string(),
            })
            .collect();
        match csv_io::write_newton_csv(&path, &records) {
            Ok(()) => {
                self.notice = Some((
                    format!("已导出 {} 行到 {}", records.len(), path.display()),
                    false,
                ));
            }
            Err(e) => {
                self.notice = Some((format!("导出失败：{e}"), true));
            }
        }
    }

    /// 解析输入并重算。每帧调用一次，数据量很小，开销可以忽略。
    pub fn recompute(&mut self) {
        let mut problems = Vec::new();

        let params = self.parse_params(&mut problems);
        let readings = self.parse_rows(&mut problems);

        let (Some(params), Some(readings)) = (params, readings) else {
            self.computed = vec![None; self.rows.len()];
            self.outcome = Outcome::Problems(problems);
            return;
        };

        match compute(&readings, &params) {
            Ok(res) => {
                // 把结果行摊回到输入行的位置上
                let mut computed: Vec<Option<RingRow>> = vec![None; self.rows.len()];
                let mut it = res.rows.iter();
                for (i, slot) in computed.iter_mut().enumerate() {
                    if self.row_has_reading(i) {
                        *slot = it.next().cloned();
                    }
                }
                self.computed = computed;
                self.outcome = Outcome::Ok(Box::new(res));
            }
            Err(e) => {
                self.computed = vec![None; self.rows.len()];
                problems.push(e.to_string());
                self.outcome = Outcome::Problems(problems);
            }
        }
    }

    fn row_has_reading(&self, index: usize) -> bool {
        self.rows.get(index).is_some_and(|r| {
            !r.is_blank() && !r.left.trim().is_empty() && !r.right.trim().is_empty()
        })
    }

    fn parse_params(&self, problems: &mut Vec<String>) -> Option<NewtonParams> {
        let mut bad = false;
        let lambda_nm = parse_f64(&self.lambda_nm, "波长 λ", problems, &mut bad);
        let delta_k = parse_u32(&self.delta_k, "级次差 m-n", problems, &mut bad);
        let r_ref_mm = parse_f64(&self.r_ref_mm, "标定值 R标", problems, &mut bad);
        let delta_inst_mm = parse_f64(&self.delta_inst_mm, "仪器误差限 Δ仪", problems, &mut bad);
        if bad {
            return None;
        }
        Some(NewtonParams {
            lambda_nm: lambda_nm?,
            delta_k: delta_k?,
            r_ref_mm: r_ref_mm?,
            delta_inst_mm: delta_inst_mm?,
        })
    }

    fn parse_rows(&self, problems: &mut Vec<String>) -> Option<Vec<RingReading>> {
        let mut out = Vec::new();
        let mut bad = false;
        for (i, row) in self.rows.iter().enumerate() {
            if row.is_blank() {
                continue;
            }
            let no = i + 1;
            if row.k.trim().is_empty() || row.left.trim().is_empty() || row.right.trim().is_empty()
            {
                problems.push(format!("第 {no} 行：环次、左读数、右读数都要填"));
                bad = true;
                continue;
            }
            let k = match row.k.trim().parse::<u32>() {
                Ok(v) => v,
                Err(_) => {
                    problems.push(format!(
                        "第 {no} 行：环次 k 应为非负整数，实际为 {:?}",
                        row.k
                    ));
                    bad = true;
                    continue;
                }
            };
            let left_mm = match row.left.trim().parse::<f64>() {
                Ok(v) => v,
                Err(_) => {
                    problems.push(format!("第 {no} 行：左读数应为数字，实际为 {:?}", row.left));
                    bad = true;
                    continue;
                }
            };
            let right_mm = match row.right.trim().parse::<f64>() {
                Ok(v) => v,
                Err(_) => {
                    problems.push(format!(
                        "第 {no} 行：右读数应为数字，实际为 {:?}",
                        row.right
                    ));
                    bad = true;
                    continue;
                }
            };
            out.push(RingReading {
                k,
                left_mm,
                right_mm,
            });
        }
        if bad {
            return None;
        }
        if out.is_empty() {
            problems.push("还没有填入任何读数".into());
            return None;
        }
        Some(out)
    }

    pub fn ui(&mut self, ui: &mut Ui) {
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                self.params_ui(ui);
                ui.add_space(10.0);
                self.toolbar_ui(ui);
                ui.add_space(6.0);
                self.table_ui(ui);
                ui.add_space(12.0);
                // 结果和图并排：窗口够宽时一屏能看全，不用滚动
                ui.columns(2, |cols| {
                    self.result_ui(&mut cols[0]);
                    self.plot_ui(&mut cols[1]);
                });
            });
    }

    fn params_ui(&mut self, ui: &mut Ui) {
        ui.heading("已知量与仪器参数");
        egui::Grid::new("newton_params")
            .num_columns(4)
            .spacing([16.0, 6.0])
            .show(ui, |ui| {
                ui.label("波长 λ (nm)");
                edit(ui, &mut self.lambda_nm, 90.0, ui.visuals().text_color());
                ui.label("级次差 m-n");
                edit(ui, &mut self.delta_k, 60.0, ui.visuals().text_color());
                ui.end_row();

                ui.label("标定值 R标 (mm)");
                edit(ui, &mut self.r_ref_mm, 90.0, ui.visuals().text_color());
                ui.label("读数显微镜误差限 Δ仪 (mm)");
                edit(ui, &mut self.delta_inst_mm, 60.0, ui.visuals().text_color());
                ui.end_row();
            });
        ui.label(muted(
            "Δ仪 是单次读数的误差限，按均匀分布折算成 B 类不确定度；改它会直接影响 U。",
        ));
    }

    fn toolbar_ui(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            if ui.button("导入 CSV…").clicked() {
                self.import_csv();
            }
            if ui.button("导出 CSV…").clicked() {
                self.export_csv();
            }
            ui.separator();
            if ui.button("载入报告范例数据").clicked() {
                self.load_sample();
            }
            if ui.button("清空读数").clicked() {
                self.clear();
            }
            ui.separator();
            if ui.button("添加一行").clicked() {
                let next_k = self
                    .rows
                    .iter()
                    .filter_map(|r| r.k.trim().parse::<u32>().ok())
                    .min()
                    .unwrap_or(1)
                    .saturating_sub(1);
                self.rows.push(RowInput {
                    k: next_k.to_string(),
                    left: String::new(),
                    right: String::new(),
                });
                self.recompute();
            }
            if ui.button("删除末行").clicked() {
                self.rows.pop();
                self.recompute();
            }
        });
    }

    fn table_ui(&mut self, ui: &mut Ui) {
        ui.heading("数据表");
        // 注意：局部变量不能叫 `computed`，会遮蔽同名的着色函数
        let Self {
            rows,
            computed: results,
            ..
        } = self;

        egui::Grid::new("newton_table")
            .num_columns(8)
            .striped(true)
            .spacing([10.0, 4.0])
            .show(ui, |ui| {
                ui.label(measured("环次 k"));
                ui.label(measured("左读数 (mm)"));
                ui.label(measured("右读数 (mm)"));
                ui.label(computed("直径 d (mm)"));
                ui.label(computed("d² (mm²)"));
                ui.label(computed("配对 n"));
                ui.label(computed("d_m²−d_n² (mm²)"));
                ui.label(computed("R (m)"));
                ui.end_row();

                for (i, row) in rows.iter_mut().enumerate() {
                    let res = results.get(i).and_then(|r| r.as_ref());
                    edit(ui, &mut row.k, 50.0, MEASURED);
                    edit(ui, &mut row.left, 80.0, MEASURED);
                    edit(ui, &mut row.right, 80.0, MEASURED);
                    match res {
                        Some(r) => {
                            ui.label(computed(format!("{:.3}", r.d_mm)));
                            ui.label(computed(format!("{:.6}", r.d2_mm2)));
                            ui.label(computed(
                                r.pair_n
                                    .map(|n| n.to_string())
                                    .unwrap_or_else(|| "—".into()),
                            ));
                            ui.label(computed(
                                r.delta_d2
                                    .map(|v| format!("{v:.6}"))
                                    .unwrap_or_else(|| "—".into()),
                            ));
                            ui.label(computed(
                                r.r_m
                                    .map(|v| format!("{v:.6}"))
                                    .unwrap_or_else(|| "—".into()),
                            ));
                        }
                        None => {
                            for _ in 0..5 {
                                ui.label(computed("—"));
                            }
                        }
                    }
                    ui.end_row();
                }
            });
        ui.label(muted(
            "环次 k 取最大一级往下排；能配出 m-n 的行才会算 R，其余行只提供 d²。",
        ));
    }

    fn result_ui(&self, ui: &mut Ui) {
        ui.heading("结果");
        match &self.outcome {
            Outcome::Problems(list) => {
                ui.colored_label(ERROR, "无法计算：");
                for p in list {
                    ui.colored_label(ERROR, format!("· {p}"));
                }
            }
            Outcome::Ok(res) => {
                egui::Grid::new("newton_result")
                    .num_columns(2)
                    .spacing([18.0, 6.0])
                    .show(ui, |ui| {
                        ui.label("曲率半径平均值 R（各组平均）");
                        ui.label(computed(format!(
                            "{:.4} m  （报告范例 0.886 m）",
                            res.r_mean_m
                        )));
                        ui.end_row();

                        ui.label("相对误差（全精度）");
                        ui.label(computed(format!("{:.2}%", res.rel_err_pct)));
                        ui.end_row();

                        ui.label("相对误差（报告口径）");
                        ui.label(computed(format!("{:.2}%", res.rel_err_pct_report)));
                        ui.end_row();

                        ui.label("A 类不确定度 u_A");
                        ui.label(computed(format!("{:.5} m", res.u_a_m)));
                        ui.end_row();

                        ui.label("B 类不确定度 u_B");
                        ui.label(computed(format!("{:.5} m", res.u_b_m)));
                        ui.end_row();

                        ui.label("合成不确定度 u_c");
                        ui.label(computed(format!("{:.5} m", res.u_c_m)));
                        ui.end_row();

                        ui.label("扩展不确定度 U (k=2)");
                        ui.label(computed(format!("{:.5} m", res.u_expanded_m)));
                        ui.end_row();

                        ui.label("最终结果");
                        ui.label(computed(format!(
                            "R = ({:.3} ± {:.3}) m，k = 2",
                            res.r_mean_m, res.u_expanded_m
                        )));
                        ui.end_row();
                    });

                let gap = (res.r_mean_m * 1000.0 - self.r_ref_mm.parse::<f64>().unwrap_or(0.0))
                    .abs()
                    / 1000.0;
                if gap <= res.u_expanded_m {
                    ui.colored_label(
                        GOOD,
                        format!(
                            "|R平均 − R标| = {gap:.4} m 不超过 U，测量值与标定值在扩展不确定度范围内一致"
                        ),
                    );
                } else {
                    ui.colored_label(
                        ERROR,
                        format!(
                            "|R平均 − R标| = {gap:.4} m 超过 U = {:.4} m，两者不一致，请检查读数或标定值",
                            res.u_expanded_m
                        ),
                    );
                }

                if let (Some(fit), Some(r_fit)) = (res.fit, res.r_from_fit_m) {
                    ui.add_space(6.0);
                    ui.label(computed(format!(
                        "d²–k 线性拟合：斜率 = {:.6} mm²/圈，截距 = {:.4}，R² = {:.6}",
                        fit.slope, fit.intercept, fit.r_squared
                    )));
                    ui.label(computed(format!(
                        "由拟合斜率得到 R = {r_fit:.4} m（斜率 = 4λR，与逐差法互相印证）"
                    )));
                }
            }
        }
    }

    fn plot_ui(&self, ui: &mut Ui) {
        let Outcome::Ok(res) = &self.outcome else {
            return;
        };
        ui.heading("d²–k 图");
        let pts: Vec<[f64; 2]> = res
            .rows
            .iter()
            .map(|r| [f64::from(r.k), r.d2_mm2])
            .collect();
        let fit_line: Option<Vec<[f64; 2]>> = res.fit.map(|f| {
            let k_min = res
                .rows
                .iter()
                .map(|r| f64::from(r.k))
                .fold(f64::INFINITY, f64::min);
            let k_max = res
                .rows
                .iter()
                .map(|r| f64::from(r.k))
                .fold(f64::NEG_INFINITY, f64::max);
            vec![
                [k_min, f.intercept + f.slope * k_min],
                [k_max, f.intercept + f.slope * k_max],
            ]
        });

        Plot::new("newton_plot")
            .height(240.0)
            .legend(Legend::default().position(Corner::LeftTop))
            .x_axis_label("环次 k")
            .y_axis_label("d² (mm²)")
            .show(ui, |plot_ui| {
                plot_ui.points(
                    Points::new("实测 d²", PlotPoints::from(pts))
                        .color(MEASURED)
                        .radius(5.0),
                );
                if let Some(line) = fit_line {
                    plot_ui.line(
                        Line::new("最小二乘拟合", PlotPoints::from(line))
                            .color(COMPUTED)
                            .width(2.0),
                    );
                }
            });
    }
}

fn parse_f64(raw: &str, name: &str, problems: &mut Vec<String>, bad: &mut bool) -> Option<f64> {
    match raw.trim().parse::<f64>() {
        Ok(v) if v.is_finite() => Some(v),
        _ => {
            problems.push(format!("{name} 应为数字，实际为 {raw:?}"));
            *bad = true;
            None
        }
    }
}

fn parse_u32(raw: &str, name: &str, problems: &mut Vec<String>, bad: &mut bool) -> Option<u32> {
    match raw.trim().parse::<u32>() {
        Ok(v) => Some(v),
        Err(_) => {
            problems.push(format!("{name} 应为非负整数，实际为 {raw:?}"));
            *bad = true;
            None
        }
    }
}
