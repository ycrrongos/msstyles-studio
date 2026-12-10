# msstyles-studio

Windows 10/11 主题（`.msstyles`，Vista+ 格式）可视化编辑器：在合成预览里点某个元素，就改这个元素。

- 方案与里程碑：[`docs/方案.md`](docs/方案.md)
- 当前阶段：**M2 进行中**
  - 解析：三份真实主题与 msstyleEditor 参考实现**逐属性一致**（9071 / 11576 / 5316 条）
  - 控件预览：对照 msstyleEditor 的 Control Demo 补齐全部常用控件，点击按 Windows 逻辑操作
  - E 检查：光标停在控件上按 `E`，右侧列出该控件的**全部状态样式**，点任意状态即可单独预览
  - 待做：变体切换、属性编辑与写回（M3）、图片替换（M4）、CLI 批量（M5）

![控件预览与 E 检查](docs/images/ui-controls.png)

## 目录

```
crates/
  studio-pe/               PE 资源读取（移植自 themeloom-pe，MIT）
  studio-core/             解析 + 模型 + 数据表 + 渲染 + 交互状态机 + 预览载荷
    data/tables.json       msstyleEditor 数据表导出（构建时嵌入）
    src/vista/             CMAP、属性流、类/部件/状态树
    src/render/            画布、图片解码、九宫格、控件场景、UiState
    src/session.rs         载入的主题 + 交互状态 + 场景缓存
    src/web.rs             前端 JSON 载荷（Tauri 与本地服务共用）
  studio-cli/              `studio` 命令行（inspect / props / preview / serve / image）
app/
  ui/                      预览界面（纯 HTML/CSS/JS，两种壳共用）
  src-tauri/               Tauri 桌面壳（Rust）
tools/
  export-tables/           从 msstyleEditor 导出类/部件/状态/属性/枚举数据表
  probe/                   PE 资源遍历、写回路线实测
  ref-dump/                编译 libmsstyle 得到的参考转储器 + 逐行对比脚本
  dev/                     启动脚本、无头浏览器点击/按键探针
docs/                      方案、进度与界面截图
refs/                      上游参考源码（gitignore，只读）
fixtures/                  真实主题样本（gitignore）
```

## 快速开始

```powershell
# 需要 Rust 1.80+ 与 MSVC/SDK（见 docs/方案.md §11.7）
$env:CARGO_NET_OFFLINE = 'true'   # 依赖已缓存时可用
cargo test --workspace

# 交互式预览（浏览器）。务必用 release：debug 每次事件约 2 秒
powershell -NoProfile -ExecutionPolicy Bypass -File tools\dev\serve.ps1
# 或手动：
cargo run --release -p studio-cli -- serve --port 43130
# 然后打开 http://127.0.0.1:43130/

# 计数与类/部件/状态/属性树
cargo run -p studio-cli -- inspect fixtures\aero-26100.msstyles
cargo run -p studio-cli -- inspect fixtures\MaoyuNing.msstyles --class Window --props

# 与参考实现逐属性对比（需要 refs/msstyleEditor 与 Roslyn csc）
powershell -NoProfile -ExecutionPolicy Bypass -File tools\ref-dump\compare.ps1

# 离线渲染预览图与命中区域 JSON
cargo run -p studio-cli -- preview fixtures\aero-26100.msstyles --scene controls --out work\controls.png --regions work\regions.json

# 导出某张图（调试图片解码/预乘 alpha）
cargo run -p studio-cli -- image fixtures\aero-26100.msstyles --id 1291 --out work\img.png
```

## 控件预览

控件清单对照 [msstyleEditor](https://github.com/nptr/msstyleEditor) 自带的 Control Demo
（`Dialogs/ControlDemoDialog.cs`：真实 WinForms 控件 + 当前系统主题），并参考
[HO-COOH/Win32ControlsGallery](https://github.com/HO-COOH/Win32ControlsGallery) 的控件覆盖：

| 分组 | 控件 |
|---|---|
| 按钮 | Pushbutton（标准/禁用/默认）、CommandLink、Radio（未选/已选/禁用）、Checkbox（四种状态 + 三态） |
| 输入 | Edit（normal/disabled/password/readonly，点击获得焦点边框）、Combobox（可编辑/列表/简单，展开选择）、Spinner（GroupBox 内） |
| 范围 | 水平/垂直滚动条（箭头/轨道/拖动滑块）、TrackBar（点击/拖动） |
| 进度 | Progressbar：Normal / Error / Paused / Marquee |
| 列表 | Listbox、ListView（表头 + 行选择）、TreeView（展开/折叠 + 行选择） |
| 容器 | TabControl（4 页，点击切换）、菜单栏（点开下拉、悬停切换菜单）、工具栏、状态栏、Link |

交互按 Win32 语义实现（状态机在 `studio-core/src/render/ui.rs`）：

- 悬停 → `HOT`，按下 → `PRESSED`，松开且在同一个控件上才触发（Win32 按钮语义）；
- Checkbox 两态切换，三态按 未选 → 已选 → 混合 循环；Radio 同组互斥；
- 点击选项卡切换页面；Combobox 点箭头展开、点条目选中并收起；
- 滚动条箭头滚一行、轨道滚一页、拖动滑块连续滚动；TrackBar 点击/拖动设置数值；
- 菜单：点开下拉，打开状态下悬停其他菜单会切换（与 Windows 一致）；
- 每个控件都会产出带 `widget` id 的命中区域，前端只做坐标命中，不重复解释主题。

### E：查看这个控件的全部样式

光标停在某个控件上按 **E**，右侧进入检查模式：

- 显示 `class.part`、控件 id、当前状态；
- 列出该部件的**所有状态**（例如 `Button.CHECKBOX` 21 个：UNCHECKEDNORMAL/HOT/PRESSED/DISABLED、CHECKED*、MIXED*、IMPLICIT*、EXCLUDED*……），当前状态高亮；
- 点任意状态，预览里这个控件就按该状态重绘（不影响它的交互状态），用于逐个对照样式；
- 同时列出该状态下的全部属性与来源（`state` / `part` / `class` 三级继承）；
- `Esc` 或再按 `E` 退出。

![离线渲染的控件页](docs/images/preview-controls-raw.png)

> 说明：控件背景/边框/图片全部取自被打开的 `.msstyles`。少数部件在主题里只是 1×N 的纯色条
> （如 Listbox/ListView 的 item），Windows 只把它当选中色用，无法当图片画；这类元素用
> Windows 默认选中色绘制，但命中区域仍指向真实的类/部件/状态，Inspector 里能看到它的属性。

无头验收（真实鼠标/键盘事件，不弹窗）：

```powershell
# 先启动 studio serve，再：
powershell -NoProfile -ExecutionPolicy Bypass -File tools\dev\ui-interact.ps1 -Screenshot work\ui.png
# => 点击 checkbox 变 CHECKEDHOT；E 后 21 个状态 chip；点 chip 切到 UNCHECKEDDISABLED；点选项卡切到"列表"
```

## 界面与桌面壳

同一份前端（`app/ui/`）有两种运行方式：

1. **浏览器模式（推荐）**：`studio serve` 起本地 HTTP 服务，页面从 `/api/*` 取数据。
2. **Tauri 桌面壳**：`cd app\src-tauri; cargo run --release`。

> 本机实测：Tauri 壳在 agent 会话里启动时 WebView2 环境创建失败
> （`Failed to setup app: 拒绝访问 (os error 5)`）；上游 themeloom 自己的 app 也一样，
> 同一进程里 WinForms 窗口正常，说明是当前会话对 WebView2 的限制，不是项目代码。
> 因此默认用浏览器模式验证；桌面壳保留，换普通桌面会话可再试。

## 样本

`fixtures/` 不随仓库分发（体积 + 版权），跑测试前请放入：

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
| 前端 / 壳 | WebView2（Tauri 2.12） | 158 已装；当前会话不可用，见上 |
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
- [nptr/msstyleEditor](https://github.com/nptr/msstyleEditor) — Vista+ 解析语义、属性与类/部件/状态数据表、绘制判定、Control Demo 控件清单
