//! 大学物理实验数据处理内核。
//!
//! 这个 crate 的库部分**不依赖任何 GUI 库**，只做纯计算：
//! 角度解析、逐差法、最小二乘拟合、不确定度合成。
//! 界面（`src/main.rs`）只负责采集输入和展示结果。
//!
//! 误差分层：库层一律用 [`thiserror`] 定义结构化错误，
//! `anyhow` 只出现在二进制入口。

pub mod angle;
pub mod grating;
pub mod newton;
pub mod stats;

pub use angle::{format_dms, parse_angle_deg, AngleError};
pub use grating::{
    compute as compute_grating, GratingError, GratingParams, GratingReading, GratingResult,
    GratingRow, LineSummary, SpectralLine,
};
pub use newton::{
    compute as compute_newton, NewtonError, NewtonParams, NewtonResult, RingReading, RingRow,
};
pub use stats::{linear_fit, mean, std_dev_sample, LinearFit};
