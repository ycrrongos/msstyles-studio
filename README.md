# msstyles-studio

Windows 10/11 主题（`.msstyles`，Vista+ 格式）可视化编辑器：在合成预览里右键某个元素，就改这个元素。

- 方案与里程碑：[`docs/方案.md`](docs/方案.md)
- 当前阶段：**M1（Vista+ 只读解析 + P0 预览）**
  - 解析：CMAP / VARIANT 属性流 / 资源读取完成，三份真实主题与 msstyleEditor 参考实现**逐属性一致**
  - 预览：软件画布 + PNG 图片解码（预乘 alpha）+ 九宫格 + 窗口/控件两个场景与命中区域
  - 待做：可点选的 Tauri 界面（M1 收尾）、Inspector（M2）、编辑写回（M3）

## 目录

```
crates/
  studio-pe/               PE 资源读取（移植自 themeloom-pe，MIT）
  studio-core/             解析 + 模型 + 数据表 + 渲染
    data/tables.json       msstyleEditor 数据表导出（构建时嵌入）
    src/vista/             CMAP、属性流、类/部件/状态树
    src/render/            画布、图片解码、九宫格、预览场景
  studio-cli/              `studio` 命令行
tools/
  export-tables/           从 msstyleEditor 导出类/部件/状态/属性/枚举数据表
  probe/                   PE 资源遍历、写回路线实测
  ref-dump/                编译 libmsstyle 得到的参考转储器 + 逐行对比脚本
docs/                      方案与进度
refs/                      上游参考源码（gitignore，只读）
fixtures/                  真实主题样本（gitignore）
```

## 快速开始

```powershell
# 需要 Rust 1.80+ 与 MSVC/SDK（见 docs/方案.md §11.7）
$env:CARGO_NET_OFFLINE = 'true'   # 依赖已缓存时可用
cargo test --workspace

# 计数与类/部件/状态/属性树
cargo run -p studio-cli -- inspect fixtures\aero-26100.msstyles
cargo run -p studio-cli -- inspect fixtures\MaoyuNing.msstyles --class Window --props

# 与参考实现逐属性对比（需要 refs/msstyleEditor 与 Roslyn csc）
powershell -NoProfile -ExecutionPolicy Bypass -File tools\ref-dump\compare.ps1

# 渲染预览图与命中区域 JSON
cargo run -p studio-cli -- preview fixtures\aero-26100.msstyles --scene window --out work\preview.png --regions work\regions.json
cargo run -p studio-cli -- preview fixtures\aero-26100.msstyles --scene controls --out work\controls.png

# 导出某张图（调试图片解码/预乘 alpha）
cargo run -p studio-cli -- image fixtures\aero-26100.msstyles --id 1291 --out work\img.png
```

## 样本

`fixtures/` 不随仓库分发（体积 + 版权），跑 `cargo test` 前请放入：

| 文件 | 来源 | 用于 |
|---|---|---|
| `aero-26100.msstyles` | `C:\Windows\Resources\Themes\aero\aero.msstyles` | Win11 系统主题回归（344 类 / 9071 属性） |
| `MaoyuNing.msstyles` | `sg11\MaoyuNing\Themes\MaoyuNing\MaoyuNing.msstyles` | 验收口径（374 类 / 11576 属性 / 1511 颜色 / 1294 图） |
| `w7_aero.msstyles` | `refs\msstyleEditor\libmsstyleTests\styles\w7_aero.msstyles` | Win7 代际回归（257 类 / 5316 属性） |

缺样本时测试会失败并提示，不会静默跳过。

## 工具链

| 用途 | 要求 | 本机状态 |
|---|---|---|
| 版本控制 | git | 2.56.1 |
| core / CLI | Rust 1.80+、MSVC Build Tools 2022 + Windows SDK | 1.100.1 / 14.44.35207 / 10.0.26100.0 |
| 前端 / 壳 | Node 20+、Tauri 2.x（WebView2） | 26.14.0 / 2.12.6 / WebView2 158 |
| 参考实现对比 | Roslyn csc + .NET Framework 4.x | 借用 `QingChenWindows\tools\roslyn` |

Rust 构建需要显式指定 MSVC 与 SDK 路径（Rust 不会自动发现）：

```powershell
$msvc = 'C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Tools\MSVC\14.44.35207'
$sdk  = 'C:\Program Files (x86)\Windows Kits\10'
$env:Path = "$msvc\bin\Hostx64\x64;$sdk\bin\10.0.26100.0\x64;$env:Path"
$env:LIB = "$msvc\lib\x64;$sdk\Lib\10.0.26100.0\um\x64;$sdk\Lib\10.0.26100.0\ucrt\x64"
```

依赖只有 `png`（图片解码）；JSON 读取自带小解析器，避免为一个固定 schema 引入 serde 依赖树。

## 许可

本项目 MIT。派生自两个 MIT 项目，版权与许可全文见 [`THIRD-PARTY-NOTICES.md`](THIRD-PARTY-NOTICES.md)：

- [maluramichael/themeloom](https://github.com/maluramichael/themeloom) — PE 资源读取、Scene/Region 预览命中模型、Tauri 单入口
- [nptr/msstyleEditor](https://github.com/nptr/msstyleEditor) — Vista+ 解析语义、属性与类/部件/状态数据表、绘制判定
