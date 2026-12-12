# msstyles-studio

Windows 10/11 主题（`.msstyles`，Vista+ 格式）可视化编辑器：在合成预览里点某个元素，就改这个元素。

- 方案与里程碑：[`docs/方案.md`](docs/方案.md)
- 当前阶段：**M3 起步**（预览 / 检查 / 图片编辑已可用）
  - 解析：三份真实主题与 msstyleEditor 参考实现**逐属性一致**（9071 / 11576 / 5316 条）
  - 控件预览：对照 msstyleEditor 的 Control Demo 补齐常用控件，点击按 Windows 逻辑操作
  - 两种窗口框架：Windows Basic（`Window`）与现代 DWM（`DWMWindow`，图集部件）都能预览并一键切换；现代框架带 Win8 / Win10 / Win11 预设，默认从主题读取标题栏高与边框
  - E 检查：右侧列出该控件的全部状态样式，点任意状态单独预览；每个属性带中文说明，可直接改颜色/开关/枚举/边距并保存回 `.msstyles`
  - 文件管理器：VSCode 风格目录树，浏览磁盘、绝对路径打开 `.msstyles`，支持显示/隐藏与刷新
  - 滚动条：轨道按轴向平铺、箭头/滑块状态、按真实行程拖拽，透明色键抠掉箭头背景图
  - 状态栏缩放柄、滚动条抓手等细节也已补上；滚轮、按住箭头自动重复、菜单勾选联动也做了
  - 用 `WindowsTheme-test` 里的三套主题回归过滚动条与菜单
  - Tab 按主题三段式合成（左右边条自然宽度 + 中间拉伸），每个 Tab 只有一个点击区域；组合框/Spin/工具栏/表头补了内建箭头
  - 标题栏三个按钮按主题图片尺寸摆放并补内建字形；基本窗口边框的粗细/标题栏高度改为从主题读取
  - 现代框架：Win11 用系统圆角，Win10/8 用 DWMWindow 图集拼 TOP/LEFT/RIGHT/BOTTOM 边框，支持主题加粗边框与透明假圆角
  - 图片编辑：九宫格边距、9 宫格预览、亮度/对比度/饱和度、替换图片、保存回 `.msstyles`（自动备份）

![控件预览与属性讲解](docs/images/inspector-help.png)

![文件管理器](docs/images/explorer.png)

## 目录

```
crates/
  studio-pe/               PE 资源读取（移植自 themeloom-pe，MIT）
  studio-core/             解析 + 模型 + 数据表 + 渲染 + 交互 + 图片读写 + 预览载荷
    data/tables.json       msstyleEditor 数据表导出（构建时嵌入）
    src/help.rs            属性/枚举/状态/类的中文说明
    src/images.rs          IMAGE 列表、导出、UpdateResource 写回
    src/vista/             CMAP、属性流、类/部件/状态树
    src/render/            画布、图片解码、九宫格、控件场景、UiState、图集
    src/session.rs         主题 + 交互状态 + 场景缓存 + 重载
    src/web.rs             前端 JSON 载荷（Tauri 与本地服务共用）
  studio-cli/              `studio` 命令行（inspect / props / preview / serve / image）
app/
  ui/                      预览与图片编辑界面（纯 HTML/CSS/JS，两种壳共用）
  src-tauri/               Tauri 桌面壳（Rust）
tools/
  export-tables/           从 msstyleEditor 导出类/部件/状态/属性/枚举数据表
  probe/                   PE 资源遍历、写回路线实测
  ref-dump/                编译 libmsstyle 得到的参考转储器 + 逐行对比脚本
  dev/                     启动脚本、无头浏览器点击/按键/编辑器探针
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

# 离线渲染预览：两种场景 + 两种窗口框架
cargo run -p studio-cli -- preview fixtures\aero-26100.msstyles --scene controls --out work\controls.png
cargo run -p studio-cli -- preview fixtures\aero-26100.msstyles --scene window --frame modern --preset win11 --out work\modern.png
cargo run -p studio-cli -- preview fixtures\aero-26100.msstyles --scene window --frame basic --out work\basic.png

# 导出某张图（调试图片解码/预乘 alpha）
cargo run -p studio-cli -- image fixtures\aero-26100.msstyles --id 1291 --out work\img.png
```

## 两种窗口框架

Windows 10/11 的 msstyles 里同时有两套外框：

| 框架 | 类 | 组成 | 场景 |
|---|---|---|---|
| 经典 / Basic | `Window` | CAPTION、FRAMELEFT/RIGHT/BOTTOM、标题按钮 | Windows Basic（无 DWM 合成）、经典应用 |
| 现代 / DWM | `DWMWindow` | TOPFRAME/LEFTFRAME、阴影、BUTTONACTIVECAPTION、CLOSEGLYPH96/120/144/192 | Win10/11 由 DWM 合成的现代外框 |

现代的部件来自**图集**：类 part 0 的 `IMAGEATLAS` 指向 STREAM（aero 是 #1348），每个部件用 `ATLASRECT`
指定图集里的位置，再按 `IMAGECOUNT` 切帧、按 DPI 选字形。渲染器已经支持这条路径。

- 工具栏“现代框架 / Basic 框架”一键切换，控件页和窗口页都会跟着换；
- 打开主题时若存在 `DWMWindow`，默认用现代框架，否则退回 Basic；
- 命令行：`preview --frame basic|modern`。

![现代 DWM 框架](docs/images/frame-modern.png)
![Windows Basic 框架](docs/images/frame-basic.png)

（截图是 `MaoyuNing`：它的现代框架图集本身就是 macOS 风格三色圆点，预览如实画出。）

### 现代框架预设（Win8 / Win10 / Win11）

| 预设 | 圆角 | 标题栏高 | 标题按钮 |
|---|---|---|---|
| Win8 | 0 | 30 | 45×29 |
| Win10 | 0 | 30 | 46×30 |
| Win11 | 8 | 32 | 46×30 |
| 自动（默认） | 读平台 | 读 `CAPTIONBARHEIGHT` + 8 | 读 `DWMWindow` 图集 |

“自动”从主题里读标题栏高（系统度量 1205）、边框（1201）和标题按钮大小（`BUTTONACTIVECAPTION` 的
`ATLASRECT`/`IMAGECOUNT`）；圆角不在 msstyles 里（Win11 是 DWM 偏好），按检测到的平台给 0 或 8。
工具栏下拉框实时显示“自动 · Win11（圆角 8）”这样的摘要。

![Win8 预设](docs/images/frame-win8.png)
![Win11 预设](docs/images/frame-win11.png)

## 文件管理器与绝对路径

左侧是 VSCode 风格的资源管理器：

- 盘符 → 目录懒加载展开，目录在前、文件在后，按名称排序；
- `.msstyles` 高亮，单击直接打开（绝对路径），打开后对应行高亮；
- `.theme` 会提示打开同目录的 `.msstyles`；`⟳` 刷新；顶部“文件”按钮显示/隐藏侧栏；
- 路径输入框同样接受绝对路径，状态栏显示完整路径；
- 后端会去掉 Windows `\\?\` 前缀，树里看到的都是普通 `C:\...` 路径。

![文件管理器](docs/images/explorer.png)
## 属性讲解

- Inspector 每个属性一行中文说明，例如 `SIZINGMARGINS` → “九宫格边距（左、上、右、下）：四边保持原样，只拉伸中间”；
- 枚举值显示中文（“贴图 / 填充 / 拉伸 / 平铺”），原始值保留在 meta 行；
- 状态 chip 中英对照（`UNCHECKEDNORMAL · 未勾选`）；选中元素时显示该类是干什么的；
- 说明来源：`libmsstyle` 自带描述 + Microsoft Learn
  [Property Identifiers (Windows Controls)](https://learn.microsoft.com/zh-cn/windows/win32/controls/property-typedefs)
  + 主题制作经验；没有把握的保持原样，不编造。

## 滚动条与控件复查

滚动条这一轮做了比较彻底的修正：

- 点击箭头/轨道原来只写进 `scrollbar_v_line_down` 这类 widget id，渲染却读基础 id，所以“点了没反应”——现在统一映射到基础 id；
- 拖拽原来硬编码 220px 满量程，现在把真实可移动距离 `travel` 传给状态机，1px 对应 1px，拖出边界会钳制；
- 轨道按轴向平铺：Aero 的 1px 渐变走九宫格，MaoyuNing 这种箭头花纹按整图平铺，不再拉成巨大的 X；
- 箭头/轨道/滑块补了 normal / hot / pressed；Aero 的箭头图只有底色时，用画布补一个 chevron；
- `TRANSPARENT=true` 但没写 `TRANSPARENTCOLOR` 的主题，取切片左上角颜色做色键，去掉白底方块；
- 补了滚动条抓手和状态栏右下角缩放柄；TrackBar 的点击/拖拽也改成按真实轨道宽度映射。

![滚动条](docs/images/scrollbars.png)
## 属性编辑与写回

属性面板里每个可编辑属性都有输入控件：颜色选择器、枚举胶囊、数字框、复选框、四边边距。
改动标记为“未保存”，点“保存属性”批量提交：服务端按字节给 `VARIANT/NORMAL` 流打补丁
（定长值原地覆盖，流长度和其余记录偏移不变），只替换这一条资源，自动生成 `.msstyles.bak`，
然后重载并刷新预览。请求的状态没有该属性时会写入 Common，并返回实际写入的 state。

![属性编辑](docs/images/props-editor.png)

不支持变长属性（字符串/列表/原始字节）；COLORREF 没有 alpha；多步撤销和“在此状态覆盖”是下一步。
## 图片编辑器

调研过的开源网页编辑器：[TOAST UI Image Editor](https://github.com/nhn/tui.image-editor)（MIT，依赖 Fabric.js）、
[miniPaint](https://github.com/viliusle/miniPaint)（MIT，Photoshop 式）、
[Fabric.js](https://github.com/fabricjs/fabric.js)（MIT）、
[DarkroomJS](https://github.com/MattKetmo/darkroomjs)（MIT）。
它们都是通用图片编辑，不懂九宫格、预乘 alpha、IMAGE 资源编号，所以这里做了一个**专为 msstyles 定制**的
Canvas 编辑器（零依赖）：

- 从当前部件或全部 IMAGE（1241 张）里选图；
- 九宫格边距：输入框 + 画布拖动虚线，实时参考线与角点；
- 九宫格预览：按边距拉伸到按钮形状，直接看变形；
- 亮度/对比度/饱和度；替换图片；导出 PNG；
- **保存到主题**：服务端重新预乘 alpha，用 Win32 `UpdateResource` 只替换这一个 `IMAGE`，首次保存生成
  `.msstyles.bak`，保存后自动重载刷新预览。

![图片编辑器](docs/images/editor.png)

注意：写回目前仅支持 Windows；属性（颜色/边距/开关）的编辑与 VARIANT 写回是下一步。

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
- [nptr/msstyleEditor](https://github.com/nptr/msstyleEditor) — Vista+ 解析语义、属性与类/部件/状态数据表、Control Demo 控件清单

---

## 新功能与修复记录

### 1. 跨平台 PE 写回与核心 Bug 修复
- **纯 Rust PE `.rsrc` 写回器（`crates/studio-pe/src/write.rs`）**：支持在 Linux / macOS / Windows 上原生原子写回 `IMAGE`、`STREAM` 与 `VARIANT` 资源，并自动更新 PE 校验和与安全目录表。
- **图像与渲染修复**：修复直通 Alpha PNG 双重反预乘导致的半透明暗边、修复双线性采样暗晕与帧边界串色、修复 Win10 `DWMWindow` 假圆角边框与九宫格边距钳制、修复 `Spin`/`Combo`/`ListView` 交互状态、缓存跨帧图像解码。
- **接口与 Tauri 补全**：完善 HTTP 请求体上限与规范 JSON 解析、统一支持 `IMAGE` 与 `STREAM`（如 `DWMWindow` 图集）读写，并补齐 Tauri 桌面壳 `fs_list`/`images`/`image`/`image_save` 命令。

### 2. 网页版图像工坊与界面排版升级（`app/ui/`）
- 重新设计三栏 IDE 工作区，拆分为 **实时预览 / 图像工坊 / 类与属性** 三种清晰工作模式，工具栏新增 **点选检查** 开关与缩放/底色切换。
- 零依赖网页图像编辑工具全面升级：支持 **魔棒/色键抠图与边缘羽化**、**自由裁切**、**画笔/橡皮擦/吸管**、**九宫格边距可视化拖拽与多尺寸拉伸预览**、**多状态帧图切片与单帧导入/导出**、**Win10 假圆角透明蒙版生成**、**亮度/对比度/饱和度/色相/着色/不透明度调节**、**缩放与渐变填充**、**30 步撤销/重做**，一键写回主题 `IMAGE` 或 `STREAM` 图集。

### 3. AI MCP Server（`crates/studio-mcp`）
- 新增基于 stdio JSON-RPC 2.0 的 `studio-mcp` 服务，提供 12 个主题制作工具（解析检查、类/属性检索与编辑、批量主题改色、图像与图集导出/替换/批量着色、离线渲染预览），详见 [`docs/mcp.md`](docs/mcp.md)。

### 4. 全新猫羽雫（Nekoha Shizuku）Win10 / Win11 主题
- 提供可复现构建脚本 [`tools/build_nekoha_theme.py`](tools/build_nekoha_theme.py)，基于公开猫羽雫插画素材进行抠图、裁切与色彩融合，全新制作支持 **Windows 10（含 DWM 假圆角）** 与 **Windows 11** 的视觉主题包。
