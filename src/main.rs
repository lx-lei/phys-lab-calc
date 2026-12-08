//! 程序入口。
//!
//! 图形后端二选一（编译期互斥）：
//!
//! - `backend-wgpu`（默认）：Windows 上优先 DX12，其次 Vulkan；macOS 用 Metal。
//!   运行时可用环境变量 `WGPU_BACKEND=dx12|vulkan|gl|metal` 覆盖。
//! - `backend-glow`：OpenGL 兜底，给 wgpu 起不来的老机器用。

// 发布版在 Windows 上不弹控制台窗口
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod grating_view;
mod newton_view;
mod theme;

use eframe::egui;

#[cfg(all(feature = "backend-wgpu", feature = "backend-glow"))]
compile_error!("backend-wgpu 与 backend-glow 互斥，请只启用其中一个");

fn main() -> eframe::Result<()> {
    // 只有 wgpu 后端会改 options，glow 构建下这个 mut 用不到
    #[cfg_attr(not(feature = "backend-wgpu"), allow(unused_mut))]
    let mut options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("大学物理实验数据处理")
            .with_inner_size([1180.0, 840.0])
            .with_min_inner_size([920.0, 620.0]),
        ..Default::default()
    };

    #[cfg(feature = "backend-wgpu")]
    {
        use eframe::egui_wgpu::{WgpuSetup, wgpu::Backends};

        // 实验室机器是 2018 年后的，DX12 / Vulkan 都可用；
        // 显式指定而不是用 wgpu 默认值，避免落到 ANGLE 之类的软件路径。
        let platform_default = if cfg!(target_os = "windows") {
            Backends::DX12 | Backends::VULKAN
        } else if cfg!(target_os = "macos") {
            Backends::METAL
        } else {
            Backends::VULKAN | Backends::GL
        };
        let backends = Backends::from_env().unwrap_or(platform_default);
        if let WgpuSetup::CreateNew(create_new) = &mut options.wgpu_options.wgpu_setup {
            create_new.instance_descriptor.backends = backends;
        }
    }

    eframe::run_native(
        "大学物理实验数据处理",
        options,
        Box::new(|cc| Ok(Box::new(app::PhysLabApp::new(cc)))),
    )
}
