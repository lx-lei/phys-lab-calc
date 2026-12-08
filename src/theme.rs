//! 配色与几个复用的小控件。
//!
//! 配色沿用两份实验报告的约定：**红 = 实测数据、蓝 = 计算数据、黑 = 已知量**。

use eframe::egui::{Color32, RichText, TextEdit, Ui, vec2};
use phys_lab_calc::angle::parse_angle_deg;

/// 实测数据（报告里的红字）。
pub const MEASURED: Color32 = Color32::from_rgb(196, 30, 30);
/// 计算数据（报告里的蓝字）。
pub const COMPUTED: Color32 = Color32::from_rgb(0, 84, 180);
/// 出错。
pub const ERROR: Color32 = Color32::from_rgb(190, 20, 20);
/// 结果合理。
pub const GOOD: Color32 = Color32::from_rgb(20, 120, 60);
/// 次要说明文字。
pub const MUTED: Color32 = Color32::from_rgb(110, 110, 110);

/// 四条谱线在图里的颜色，避开红/蓝以免和"实测/计算"混淆。
pub const SERIES: [Color32; 6] = [
    Color32::from_rgb(120, 60, 160),
    Color32::from_rgb(20, 130, 90),
    Color32::from_rgb(200, 120, 20),
    Color32::from_rgb(60, 130, 170),
    Color32::from_rgb(160, 70, 110),
    Color32::from_rgb(110, 110, 60),
];

pub fn measured(s: impl Into<String>) -> RichText {
    RichText::new(s).color(MEASURED)
}

pub fn computed(s: impl Into<String>) -> RichText {
    RichText::new(s).color(COMPUTED)
}

pub fn muted(s: impl Into<String>) -> RichText {
    RichText::new(s).color(MUTED).small()
}

/// 单行输入框。
///
/// 这里必须同时给 `min_size`：egui 的 `Grid` 把单元格的可用宽度限制在**上一帧的列宽**上，
/// 而 `TextEdit` 的宽度又被可用宽度封顶（`desired_width.at_most(available_width)`）。
/// 结果就是列宽一旦由表头决定就再也撑不开，`238°54′` 会被截成 `238°`。
/// `min_size` 会覆盖这个上限，列宽才能长到需要的大小。
pub fn edit(ui: &mut Ui, text: &mut String, width: f32, color: Color32) {
    ui.add(
        TextEdit::singleline(text)
            .desired_width(width)
            .min_size(vec2(width, ui.spacing().interact_size.y))
            .text_color(color),
    );
}

/// 角度输入框 + 下方实时回显解析结果。
///
/// 回显是必要的：`58°53′` 和 `58.8833` 肉眼差不太多，
/// 但一个是度分、一个是十进制度，输错时界面能立刻看出来。
pub fn angle_edit(ui: &mut Ui, text: &mut String, width: f32) {
    ui.vertical(|ui| {
        ui.add(
            TextEdit::singleline(text)
                .desired_width(width)
                .min_size(vec2(width, ui.spacing().interact_size.y))
                .text_color(MEASURED),
        );
        if text.trim().is_empty() {
            return;
        }
        match parse_angle_deg(text) {
            Ok(deg) => {
                ui.label(computed(format!("= {deg:.4}°")).small());
            }
            Err(e) => {
                ui.label(RichText::new(e.to_string()).color(ERROR).small());
            }
        }
    });
}

/// 底部的配色说明。
pub fn color_legend(ui: &mut Ui) {
    ui.horizontal(|ui| {
        ui.label(measured("■ 实测数据"));
        ui.add_space(12.0);
        ui.label(computed("■ 计算数据"));
        ui.add_space(12.0);
        ui.label("■ 已知量");
    });
}
