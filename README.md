# 大学物理实验数据处理

处理两个实验的数据：

- **实验3**　用牛顿环测定透镜的曲率半径
- **实验4**　用分光计测量光栅常数

打开后先选实验，进入后填表或导入 CSV，程序算出中间量、平均值、相对误差和不确定度，并画出拟合图。

## 怎么运行

**Windows**：解压 zip 后双击 `phys-lab-calc.exe`。如果启动时报图形错误，换 `phys-lab-calc-glow.exe`（OpenGL 版，给老显卡兜底）。不需要安装、不写注册表。

**macOS**：双击 `phys-lab-calc.app`。

## 配色约定

沿用实验报告的写法：

| 颜色 | 含义 |
|---|---|
| 红 | 实测数据 |
| 蓝 | 计算数据 |
| 黑 | 已知量 |

## CSV 格式

**实验3**：`k,left_mm,right_mm`

```csv
k,left_mm,right_mm
12,5.843,11.220
11,5.940,11.115
```

**实验4**：`line,k,A_left,B_left,A_right,B_right`

```csv
line,k,A_left,B_left,A_right,B_right
紫光,1,"58°53′","238°54′","43°51′","223°52′"
```

- 角度可以写 `58°53′`、`58 53`、`58:53`、`58度53分` 或十进制度 `58.8833`；分可以带小数（`15°09.5′`）。
- **不要用逗号分隔度分**——逗号是 CSV 分隔符，会把一格拆成两列。程序发现列数不对会直接报错。
- 谱线列可以写名称（`紫光`、`黄I`、`黄1`）、序号（`0`）或波长（`435.9`）。
- 读入时自动识别 `,` / `;` / Tab 分隔符，UTF-8 和 GBK 编码都能读，第一行是表头会跳过。
- 导出固定为 UTF-8 带 BOM + CRLF，角度加引号，Excel 直接打开不会乱码。

## 关于"相对误差"的两个口径

报告里的相对误差是先把平均值舍入再算的，程序会同时给出两个值：

| 实验 | 全精度 | 报告口径 |
|---|---|---|
| 实验3 范例 | 3.67% | 3.63%（报告写 3.6%） |
| 实验4 绿光 | 0.096% | 0.11%（报告写 0.11%） |

## 不确定度

按 GUM 简化方案：A 类（重复测量的 `s/√n`）+ B 类（仪器误差限按均匀分布）合成 `u_c`，扩展不确定度 `U = 2·u_c`。仪器误差限在界面上可以改：

- 实验3：读数显微镜 `Δ仪 = 0.01 mm`
- 实验4：游标估读 `Δ仪 = 1′`

## 从源码构建

```bash
cargo test --all-targets      # 63 项测试，含用两份报告实测数据做的回归
cargo run --example report_tables   # 打印与报告逐格对应的计算表
cargo build --release         # 默认 wgpu 后端（Windows 上 DX12/Vulkan）
cargo build --release --no-default-features --features backend-glow   # OpenGL 兜底版
./scripts/bundle-macos.sh     # 打成 macOS .app
```

需要 Rust 1.95 或更新（eframe 0.38 / egui_plot 0.39 的最低要求）。

## 调试

直接进入某个实验视图并预载报告范例数据，方便和报告逐格对照：

```bash
PHYS_LAB_START=newton  PHYS_LAB_SAMPLE=1 cargo run
PHYS_LAB_START=grating PHYS_LAB_SAMPLE=1 cargo run
```

`cargo run --example report_tables` 会把两份报告对应的完整计算表打印到终端。
