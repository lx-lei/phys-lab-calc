//! 实验4：用分光计测量光栅常数。

use crate::theme::{ERROR, GOOD, MEASURED, SERIES, angle_edit, computed, edit, measured, muted};
use eframe::egui::{self, Ui};
use egui_plot::{Corner, Legend, Line, Plot, PlotPoints, Points};
use phys_lab_calc::angle::format_dms;
use phys_lab_calc::csv_io::{self, GratingRecord};
use phys_lab_calc::grating::{
    GratingParams, GratingReading, GratingResult, GratingRow, SpectralLine, compute,
};

/// 一条谱线的可编辑参数。
#[derive(Debug, Clone)]
pub struct LineInput {
    pub name: String,
    pub lambda_nm: String,
}

/// 一行输入。角度保留用户写的度分写法。
#[derive(Debug, Clone)]
pub struct RowInput {
    pub line_index: usize,
    pub k: String,
    pub a_left: String,
    pub b_left: String,
    pub a_right: String,
    pub b_right: String,
}

impl RowInput {
    fn is_blank(&self) -> bool {
        self.k.trim().is_empty()
            && self.a_left.trim().is_empty()
            && self.b_left.trim().is_empty()
            && self.a_right.trim().is_empty()
            && self.b_right.trim().is_empty()
    }
}

pub enum Outcome {
    Ok(Box<GratingResult>),
    Problems(Vec<String>),
}

pub struct GratingView {
    lines: Vec<LineInput>,
    lines_per_mm: String,
    delta_inst_arcmin: String,
    rows: Vec<RowInput>,
    /// 与 `rows` 一一对应的计算结果；被跳过的空行是 `None`。
    computed: Vec<Option<GratingRow>>,
    outcome: Outcome,
    pub notice: Option<(String, bool)>,
}

impl Default for GratingView {
    fn default() -> Self {
        Self::new()
    }
}

impl GratingView {
    pub fn new() -> Self {
        let mut view = Self {
            lines: GratingParams::default()
                .lines
                .iter()
                .map(|l| LineInput {
                    name: l.name.clone(),
                    lambda_nm: format!("{}", l.lambda_nm),
                })
                .collect(),
            lines_per_mm: "300".into(),
            delta_inst_arcmin: "1".into(),
            rows: Vec::new(),
            computed: Vec::new(),
            outcome: Outcome::Problems(Vec::new()),
            notice: None,
        };
        view.reset_rows();
        view.recompute();
        view
    }

    /// 生成 4 条谱线 × 3 个级次的空表。
    fn reset_rows(&mut self) {
        self.rows = Vec::new();
        for line_index in 0..self.lines.len() {
            for k in 1..=3 {
                self.rows.push(RowInput {
                    line_index,
                    k: k.to_string(),
                    a_left: String::new(),
                    b_left: String::new(),
                    a_right: String::new(),
                    b_right: String::new(),
                });
            }
        }
    }

    pub fn load_sample(&mut self) {
        let params = self.params_for_resolve();
        let mut rows = Vec::new();
        let mut failed = None;
        for r in csv_io::sample::grating_report() {
            match csv_io::resolve_line_index(&r.line, &params.lines) {
                Ok(line_index) => rows.push(RowInput {
                    line_index,
                    k: r.k,
                    a_left: r.a_left,
                    b_left: r.b_left,
                    a_right: r.a_right,
                    b_right: r.b_right,
                }),
                Err(e) => {
                    failed = Some(e);
                    break;
                }
            }
        }
        if let Some(e) = failed {
            self.notice = Some((format!("载入范例失败：{e}"), true));
            return;
        }
        self.rows = rows;
        self.notice = Some(("已载入实验4 报告范例数据".into(), false));
        self.recompute();
    }

    fn clear(&mut self) {
        self.reset_rows();
        self.notice = Some(("已清空读数".into(), false));
        self.recompute();
    }

    /// 只用来解析谱线名的参数快照（波长解析不了也无所谓）。
    fn params_for_resolve(&self) -> GratingParams {
        GratingParams {
            lines: self
                .lines
                .iter()
                .map(|l| SpectralLine {
                    name: l.name.trim().to_string(),
                    lambda_nm: l.lambda_nm.trim().parse::<f64>().unwrap_or(0.0),
                })
                .collect(),
            lines_per_mm: 300.0,
            delta_inst_arcmin: 1.0,
        }
    }

    fn import_csv(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("CSV 文件", &["csv", "txt"])
            .set_title("导入实验4 读数")
            .pick_file()
        else {
            return;
        };
        let records = match csv_io::read_grating_csv(&path) {
            Ok(r) => r,
            Err(e) => {
                self.notice = Some((format!("导入失败：{e}"), true));
                return;
            }
        };

        let params = self.params_for_resolve();
        let mut rows = Vec::with_capacity(records.len());
        for (i, r) in records.into_iter().enumerate() {
            match csv_io::resolve_line_index(&r.line, &params.lines) {
                Ok(line_index) => rows.push(RowInput {
                    line_index,
                    k: r.k,
                    a_left: r.a_left,
                    b_left: r.b_left,
                    a_right: r.a_right,
                    b_right: r.b_right,
                }),
                Err(e) => {
                    self.notice = Some((format!("导入失败：CSV 第 {} 行：{e}", i + 1), true));
                    return;
                }
            }
        }
        let n = rows.len();
        self.rows = rows;
        self.notice = Some((format!("已从 {} 导入 {n} 行", path.display()), false));
        self.recompute();
    }

    fn export_csv(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("CSV 文件", &["csv"])
            .set_file_name("光栅读数.csv")
            .set_title("导出实验4 读数")
            .save_file()
        else {
            return;
        };
        let records: Vec<GratingRecord> = self
            .rows
            .iter()
            .filter(|r| !r.is_blank())
            .map(|r| GratingRecord {
                line: self
                    .lines
                    .get(r.line_index)
                    .map(|l| l.name.trim().to_string())
                    .unwrap_or_else(|| r.line_index.to_string()),
                k: r.k.trim().to_string(),
                a_left: r.a_left.trim().to_string(),
                b_left: r.b_left.trim().to_string(),
                a_right: r.a_right.trim().to_string(),
                b_right: r.b_right.trim().to_string(),
            })
            .collect();
        match csv_io::write_grating_csv(&path, &records) {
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
                let mut computed: Vec<Option<GratingRow>> = vec![None; self.rows.len()];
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
            !r.is_blank()
                && !r.k.trim().is_empty()
                && !r.a_left.trim().is_empty()
                && !r.b_left.trim().is_empty()
                && !r.a_right.trim().is_empty()
                && !r.b_right.trim().is_empty()
        })
    }

    fn parse_params(&self, problems: &mut Vec<String>) -> Option<GratingParams> {
        let mut bad = false;
        let mut lines = Vec::with_capacity(self.lines.len());
        for (i, l) in self.lines.iter().enumerate() {
            let name = l.name.trim();
            if name.is_empty() {
                problems.push(format!("第 {} 条谱线：名称不能为空", i + 1));
                bad = true;
                continue;
            }
            match l.lambda_nm.trim().parse::<f64>() {
                Ok(lambda_nm) if lambda_nm > 0.0 && lambda_nm.is_finite() => {
                    lines.push(SpectralLine {
                        name: name.to_string(),
                        lambda_nm,
                    });
                }
                _ => {
                    problems.push(format!(
                        "第 {} 条谱线（{name}）：波长应为正数，实际为 {:?}",
                        i + 1,
                        l.lambda_nm
                    ));
                    bad = true;
                }
            }
        }
        if lines.is_empty() {
            problems.push("至少需要一条谱线".into());
            bad = true;
        }

        let lines_per_mm = match self.lines_per_mm.trim().parse::<f64>() {
            Ok(v) if v > 0.0 && v.is_finite() => v,
            _ => {
                problems.push(format!(
                    "每毫米刻线数 N 应为正数，实际为 {:?}",
                    self.lines_per_mm
                ));
                bad = true;
                0.0
            }
        };
        let delta_inst_arcmin = match self.delta_inst_arcmin.trim().parse::<f64>() {
            Ok(v) if v >= 0.0 && v.is_finite() => v,
            _ => {
                problems.push(format!(
                    "游标误差限 Δ仪 应为非负数，实际为 {:?}",
                    self.delta_inst_arcmin
                ));
                bad = true;
                0.0
            }
        };

        if bad {
            return None;
        }
        Some(GratingParams {
            lines,
            lines_per_mm,
            delta_inst_arcmin,
        })
    }

    fn parse_rows(&self, problems: &mut Vec<String>) -> Option<Vec<GratingReading>> {
        use phys_lab_calc::angle::parse_angle_deg;

        let mut out = Vec::new();
        let mut bad = false;
        for (i, row) in self.rows.iter().enumerate() {
            if row.is_blank() {
                continue;
            }
            let no = i + 1;
            let cells = [
                ("A左", &row.a_left),
                ("B左", &row.b_left),
                ("A右", &row.a_right),
                ("B右", &row.b_right),
            ];
            if row.k.trim().is_empty() || cells.iter().any(|(_, c)| c.trim().is_empty()) {
                problems.push(format!("第 {no} 行：级次和四个读数都要填"));
                bad = true;
                continue;
            }
            let k = match row.k.trim().parse::<u32>() {
                Ok(v) => v,
                Err(_) => {
                    problems.push(format!("第 {no} 行：级次 k 应为正整数，实际为 {:?}", row.k));
                    bad = true;
                    continue;
                }
            };
            let mut degs = [0.0f64; 4];
            let mut row_bad = false;
            for (j, (name, raw)) in cells.iter().enumerate() {
                match parse_angle_deg(raw) {
                    Ok(v) => degs[j] = v,
                    Err(e) => {
                        problems.push(format!("第 {no} 行 {name} 读数：{e}"));
                        row_bad = true;
                    }
                }
            }
            if row_bad {
                bad = true;
                continue;
            }
            out.push(GratingReading {
                line_index: row.line_index,
                k,
                a_left_deg: degs[0],
                b_left_deg: degs[1],
                a_right_deg: degs[2],
                b_right_deg: degs[3],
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
                self.result_ui(ui);
                ui.add_space(12.0);
                self.plot_ui(ui);
            });
    }

    fn params_ui(&mut self, ui: &mut Ui) {
        ui.heading("已知量与仪器参数");
        let known = ui.visuals().text_color();
        let mut delete: Option<usize> = None;
        egui::Grid::new("grating_lines")
            .num_columns(4)
            .spacing([16.0, 6.0])
            .show(ui, |ui| {
                ui.label("谱线");
                ui.label("波长 λ (nm)");
                ui.label("");
                ui.label("");
                ui.end_row();
                for (i, line) in self.lines.iter_mut().enumerate() {
                    ui.label(format!("{}", i + 1));
                    edit(ui, &mut line.name, 110.0, known);
                    edit(ui, &mut line.lambda_nm, 90.0, known);
                    if ui.button("删除").clicked() {
                        delete = Some(i);
                    }
                    ui.end_row();
                }
            });
        if let Some(i) = delete {
            self.remove_line(i);
        }

        ui.horizontal(|ui| {
            if ui.button("添加谱线").clicked() {
                self.lines.push(LineInput {
                    name: format!("谱线{}", self.lines.len() + 1),
                    lambda_nm: "500.0".into(),
                });
                self.recompute();
            }
        });

        egui::Grid::new("grating_params")
            .num_columns(4)
            .spacing([16.0, 6.0])
            .show(ui, |ui| {
                ui.label("每毫米刻线数 N");
                edit(ui, &mut self.lines_per_mm, 80.0, known);
                ui.label("游标估读误差限 Δ仪 (′)");
                edit(ui, &mut self.delta_inst_arcmin, 60.0, known);
                ui.end_row();
            });
        ui.label(muted(
            "Δ仪 是单次游标读数的误差限，按均匀分布折算成 B 类不确定度；标称值 d0 = 1/N。",
        ));
    }

    /// 删除一条谱线，连同引用它的读数行一起删掉。
    ///
    /// 只把读数行改指向别的谱线是危险的：波长变了，d 会跟着变，
    /// 而界面上看不出来。
    fn remove_line(&mut self, index: usize) {
        if self.lines.len() <= 1 {
            self.notice = Some(("至少要保留一条谱线".into(), true));
            return;
        }
        let name = self.lines[index].name.trim().to_string();
        self.lines.remove(index);
        let before = self.rows.len();
        self.rows.retain(|r| r.line_index != index);
        for row in &mut self.rows {
            if row.line_index > index {
                row.line_index -= 1;
            }
        }
        let removed = before - self.rows.len();
        self.notice = Some((format!("已删除谱线「{name}」及其 {removed} 行读数"), false));
        self.recompute();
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
                self.rows.push(RowInput {
                    line_index: 0,
                    k: "1".into(),
                    a_left: String::new(),
                    b_left: String::new(),
                    a_right: String::new(),
                    b_right: String::new(),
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
            lines,
            rows,
            computed: results,
            ..
        } = self;

        let names: Vec<String> = lines.iter().map(|l| l.name.trim().to_string()).collect();

        egui::Grid::new("grating_table")
            .num_columns(11)
            .striped(true)
            .spacing([6.0, 4.0])
            .show(ui, |ui| {
                ui.label(measured("谱线"));
                ui.label(measured("级次 k"));
                ui.label(measured("左 A 窗"));
                ui.label(measured("左 B 窗"));
                ui.label(measured("右 A 窗"));
                ui.label(measured("右 B 窗"));
                ui.label(computed("ΔθA"));
                ui.label(computed("ΔθB"));
                ui.label(computed("θ"));
                ui.label(computed("θ (rad)"));
                ui.label(computed("d (10⁻³ mm)"));
                ui.end_row();

                for (i, row) in rows.iter_mut().enumerate() {
                    let res = results.get(i).and_then(|r| r.as_ref());

                    egui::ComboBox::from_id_salt(("line", i))
                        .selected_text(
                            names
                                .get(row.line_index)
                                .cloned()
                                .unwrap_or_else(|| "?".into()),
                        )
                        .width(110.0)
                        .show_ui(ui, |ui| {
                            for (idx, name) in names.iter().enumerate() {
                                ui.selectable_value(&mut row.line_index, idx, name);
                            }
                        });

                    edit(ui, &mut row.k, 36.0, MEASURED);
                    angle_edit(ui, &mut row.a_left, 100.0);
                    angle_edit(ui, &mut row.b_left, 100.0);
                    angle_edit(ui, &mut row.a_right, 100.0);
                    angle_edit(ui, &mut row.b_right, 100.0);

                    match res {
                        Some(r) => {
                            ui.label(computed(format_dms(r.delta_a_deg)));
                            ui.label(computed(format_dms(r.delta_b_deg)));
                            ui.label(computed(format_dms(r.theta_deg)));
                            ui.label(computed(format!("{:.4}", r.theta_rad)));
                            ui.label(computed(format!("{:.4}", r.d_nm / 1e3)));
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
            "角度可以写 58°53′、58 53、58:53 或十进制度 58.8833；输入框下方会回显解析出的十进制度。\
             逗号是 CSV 分隔符，度分不要用逗号分隔。",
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
                ui.label(computed(format!(
                    "标称值 d0 = 1/N = {:.4} ×10⁻³ mm",
                    res.d0_nm / 1e3
                )));
                ui.add_space(6.0);

                egui::Grid::new("grating_result")
                    .num_columns(9)
                    .striped(true)
                    .spacing([12.0, 4.0])
                    .show(ui, |ui| {
                        ui.label("谱线");
                        ui.label(computed("d̄ (10⁻³ mm)"));
                        ui.label(computed("百分差"));
                        ui.label(computed("报告口径"));
                        ui.label(computed("u_A (nm)"));
                        ui.label(computed("u_B (nm)"));
                        ui.label(computed("U (k=2) (nm)"));
                        ui.label(computed("拟合 d (10⁻³ mm)"));
                        ui.label(computed("拟合 R²"));
                        ui.end_row();

                        for l in &res.lines {
                            ui.label(l.name.clone());
                            ui.label(computed(format!("{:.4}", l.d_mean_nm / 1e3)));
                            ui.label(computed(format!("{:.3}%", l.rel_err_pct)));
                            ui.label(computed(format!("{:.2}%", l.rel_err_pct_report)));
                            ui.label(computed(format!("{:.3}", l.u_a_nm)));
                            ui.label(computed(format!("{:.3}", l.u_b_nm)));
                            ui.label(computed(format!("{:.3}", l.u_expanded_nm)));
                            ui.label(computed(
                                l.d_from_fit_nm
                                    .map(|v| format!("{:.4}", v / 1e3))
                                    .unwrap_or_else(|| "—".into()),
                            ));
                            ui.label(computed(
                                l.fit
                                    .map(|f| format!("{:.6}", f.r_squared))
                                    .unwrap_or_else(|| "—".into()),
                            ));
                            ui.end_row();
                        }
                    });

                ui.add_space(8.0);
                egui::Grid::new("grating_overall")
                    .num_columns(2)
                    .spacing([18.0, 6.0])
                    .show(ui, |ui| {
                        ui.label("四线总平均 d̄");
                        ui.label(computed(format!(
                            "{:.4} ×10⁻³ mm",
                            res.d_overall_mean_nm / 1e3
                        )));
                        ui.end_row();

                        ui.label("与标称值的相对误差");
                        ui.label(computed(format!(
                            "{:.3}%（报告口径 {:.2}%）",
                            res.overall_rel_err_pct, res.overall_rel_err_pct_report
                        )));
                        ui.end_row();

                        ui.label("四条谱线 d̄ 之间的离散");
                        ui.label(computed(format!("{:.3}%", res.spread_pct)));
                        ui.end_row();
                    });

                for l in &res.lines {
                    ui.label(computed(format!(
                        "{}：d = ({:.4} ± {:.4}) ×10⁻³ mm，k = 2",
                        l.name,
                        l.d_mean_nm / 1e3,
                        l.u_expanded_nm / 1e3
                    )));
                }

                let consistent = res
                    .lines
                    .iter()
                    .all(|l| (l.d_mean_nm - res.d0_nm).abs() <= l.u_expanded_nm);
                if consistent {
                    ui.colored_label(
                        GOOD,
                        "各谱线的 |d̄ − d0| 都不超过各自的 U，测量值与标称值一致",
                    );
                } else {
                    ui.colored_label(
                        ERROR,
                        "有谱线的 |d̄ − d0| 超过 U，测量值与标称值不一致，请检查读数或 N",
                    );
                }
            }
        }
    }

    fn plot_ui(&self, ui: &mut Ui) {
        let Outcome::Ok(res) = &self.outcome else {
            return;
        };
        ui.heading("sinθ–k 图");
        Plot::new("grating_plot")
            .height(320.0)
            .legend(Legend::default().position(Corner::RightBottom))
            .x_axis_label("级次 k")
            .y_axis_label("sin θ")
            .show(ui, |plot_ui| {
                for (i, line) in res.lines.iter().enumerate() {
                    let color = SERIES[i % SERIES.len()];
                    let pts: Vec<[f64; 2]> = res
                        .rows
                        .iter()
                        .filter(|r| r.line_index == line.line_index)
                        .map(|r| [f64::from(r.k), r.theta_rad.sin()])
                        .collect();
                    plot_ui.points(
                        Points::new(format!("{} 实测", line.name), PlotPoints::from(pts))
                            .color(color)
                            .radius(5.0),
                    );
                    if let Some(f) = line.fit {
                        let ks: Vec<f64> = res
                            .rows
                            .iter()
                            .filter(|r| r.line_index == line.line_index)
                            .map(|r| f64::from(r.k))
                            .collect();
                        let k_min = ks.iter().copied().fold(f64::INFINITY, f64::min);
                        let k_max = ks.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                        let seg = vec![
                            [k_min, f.intercept + f.slope * k_min],
                            [k_max, f.intercept + f.slope * k_max],
                        ];
                        plot_ui.line(
                            Line::new(format!("{} 拟合", line.name), PlotPoints::from(seg))
                                // 图例里带上 R²，但 id 用上面那个稳定的名字
                                .color(color)
                                .width(1.5),
                        );
                    }
                }
            });
        ui.label(muted(
            "sinθ = (λ/d)·k，所以斜率 = λ/d；拟合直线过原点附近，线性度反映数据质量。",
        ));
    }
}
