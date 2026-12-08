//! 界面外壳：实验选择页 + 两个实验视图 + 底部状态栏。

use crate::grating_view::GratingView;
use crate::newton_view::NewtonView;
use crate::theme::{ERROR, GOOD, color_legend, muted};
use eframe::egui::{self, RichText, Ui};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Screen {
    Home,
    Newton,
    Grating,
}

pub struct PhysLabApp {
    screen: Screen,
    newton: NewtonView,
    grating: GratingView,
}

impl PhysLabApp {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        let mut app = Self {
            screen: Screen::Home,
            newton: NewtonView::new(),
            grating: GratingView::new(),
        };

        // 调试用：直接进入某个实验视图，并可预载报告范例数据。
        //   PHYS_LAB_START=newton|grating  PHYS_LAB_SAMPLE=1
        // 正常使用时不需要设置这两个环境变量。
        if std::env::var_os("PHYS_LAB_SAMPLE").is_some() {
            app.newton.load_sample();
            app.grating.load_sample();
        }
        match std::env::var("PHYS_LAB_START").as_deref() {
            Ok("newton") => app.screen = Screen::Newton,
            Ok("grating") => app.screen = Screen::Grating,
            _ => {}
        }

        app
    }

    fn home_ui(&mut self, ui: &mut Ui) {
        ui.vertical_centered(|ui| {
            ui.add_space(48.0);
            ui.heading(RichText::new("大学物理实验数据处理").size(30.0));
            ui.add_space(6.0);
            ui.label(muted("选择要处理的实验"));
            ui.add_space(36.0);

            ui.horizontal(|ui| {
                let card_w = 420.0;
                let card_h = 220.0;
                let newton_text = "实验3\n\n用牛顿环测定透镜的曲率半径\n\n逐差法算 R · 相对误差 · 不确定度 · d²–k 拟合";
                if ui
                    .add_sized(
                        [card_w, card_h],
                        egui::Button::new(RichText::new(newton_text).size(17.0)),
                    )
                    .clicked()
                {
                    self.screen = Screen::Newton;
                }

                ui.add_space(28.0);

                let grating_text =
                    "实验4\n\n用分光计测量光栅常数\n\n双游标角差 · d = kλ/sinθ · 不确定度 · sinθ–k 拟合";
                if ui
                    .add_sized(
                        [card_w, card_h],
                        egui::Button::new(RichText::new(grating_text).size(17.0)),
                    )
                    .clicked()
                {
                    self.screen = Screen::Grating;
                }
            });

            ui.add_space(40.0);
            color_legend(ui);
            ui.add_space(8.0);
            ui.label(muted(
                "进入后可直接填表，也可导入 CSV；算完可把数据导出成 CSV。",
            ));
        });
    }

    fn top_bar_ui(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            if ui.button("← 返回实验选择").clicked() {
                self.screen = Screen::Home;
            }
            ui.add_space(12.0);
            let title = match self.screen {
                Screen::Newton => "实验3　用牛顿环测定透镜的曲率半径",
                Screen::Grating => "实验4　用分光计测量光栅常数",
                Screen::Home => "",
            };
            ui.heading(title);
        });
    }

    fn status_bar_ui(&self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let notice = match self.screen {
                Screen::Newton => self.newton.notice.as_ref(),
                Screen::Grating => self.grating.notice.as_ref(),
                Screen::Home => None,
            };
            match notice {
                Some((text, is_error)) => {
                    let color = if *is_error { ERROR } else { GOOD };
                    ui.colored_label(color, text);
                }
                None => {
                    ui.label(muted("就绪"));
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                color_legend(ui);
            });
        });
    }
}

impl eframe::App for PhysLabApp {
    fn logic(&mut self, _ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // 解析与计算放在这里：每帧一次，不涉及绘制。
        match self.screen {
            Screen::Newton => self.newton.recompute(),
            Screen::Grating => self.grating.recompute(),
            Screen::Home => {}
        }
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        if self.screen != Screen::Home {
            egui::Panel::top("top_bar").show(ui, |ui| {
                ui.add_space(4.0);
                self.top_bar_ui(ui);
                ui.add_space(4.0);
            });
        }

        egui::Panel::bottom("status_bar").show(ui, |ui| {
            ui.add_space(3.0);
            self.status_bar_ui(ui);
            ui.add_space(3.0);
        });

        egui::CentralPanel::default().show(ui, |ui| match self.screen {
            Screen::Home => self.home_ui(ui),
            Screen::Newton => self.newton.ui(ui),
            Screen::Grating => self.grating.ui(ui),
        });
    }
}
