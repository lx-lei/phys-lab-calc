//! 程序入口。
//!
//! **临时占位**：GUI（eframe/egui）尚未接入。
//! 计算内核已经在 `phys_lab_calc` 库中完成并有回归测试覆盖，
//! 这里先留一个最小入口，保证工程可以编译、测试、跑质量闸门。

#[cfg(all(feature = "backend-wgpu", feature = "backend-glow"))]
compile_error!("backend-wgpu 与 backend-glow 互斥，请只启用其中一个");

fn main() {
    let backend = if cfg!(feature = "backend-glow") {
        "glow (OpenGL)"
    } else {
        "wgpu (Windows 上优先 DX12，其次 Vulkan)"
    };

    println!("phys-lab-calc {}", env!("CARGO_PKG_VERSION"));
    println!("图形后端：{backend}");
    println!("计算内核已就绪，GUI 尚未接入。");
    println!();
    println!("库层模块：angle / stats / newton / grating");
    println!("回归测试：cargo test --test regression");
}
