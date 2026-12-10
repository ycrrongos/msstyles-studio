# msstyles-studio

Windows 10/11 主题（`.msstyles`，Vista+ 格式）可视化编辑器：在合成预览里点某个元素，就改这个元素。

- 方案与里程碑：[`docs/方案.md`](docs/方案.md)
- 当前阶段：**M1 完成，M2 进行中**
  - 解析：CMAP / VARIANT 属性流 / 资源读取完成，三份真实主题与 msstyleEditor 参考实现**逐属性一致**
  - 渲染：软件画布 + PNG 解码（预乘 alpha）+ 九宫格，窗口场景与控件画廊，每次绘制产出命中区域
  - 界面：可点选预览 + Inspector（悬停高亮、点击选中、属性来源标记）
  - 待做：变体切换、编辑与写回（M3）、图片替换（M4）、CLI 批量（M5）

![界面](docs/images/ui-preview.png)

## 目录

```
crates/
  studio-pe/               PE 资源读取（移植自 themeloom-pe，MIT）
  studio-core/             解析 + 模型 + 数据表 + 渲染 + 预览载荷
    data/tables.json       msstyleEditor 数据表导出（构建时嵌入）
    src/vista/             CMAP、属性流、类/部件/状态树
    src/render/            画布、图片解码、九宫格、场景
    src/web.rs             前端用的 JSON 载荷（Tauri 与本地服务共用）
  studio-cli/              `studio` 命令行（inspect / props / preview / serve / image）
app/
  ui/                      预览界面（纯 HTML/CSS/JS，两种壳共用）
  src-tauri/               Tauri 桌面壳（Rust）
tools/
  export-tables/           从 msstyleEditor 导出类/部件/状态/属性/枚举数据表
  probe/                   PE 资源遍历、写回路线实测
  ref-dump/                编译 libmsstyle 得到的参考转储器 + 逐行对比脚本
  dev/                     本地预览服务启动脚本、无头浏览器 UI 点击探针
docs/                      方案、进度与界面截图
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

# 交互式预览（浏览器，推荐）
cargo run -p studio-cli -- serve --port 43130
# 然后打开 http://127.0.0.1:43130/

# 离线渲染预览图与命中区域 JSON
cargo run -p studio-cli -- preview fixtures\aero-26100.msstyles --scene window --out work\preview.png --regions work\regions.json
cargo run -p studio-cli -- preview fixtures\aero-26100.msstyles --scene controls --out work\controls.png

# 导出某张图（调试图片解码/预乘 alpha）
cargo run -p studio-cli -- image fixtures\aero-26100.msstyles --id 1291 --out work\img.png
```

## 界面

同一份前端（`app/ui/`）有两种运行方式：

1. **浏览器模式（当前可用）**：`studio serve` 起一个本地 HTTP 服务，页面从 `/api/*` 取数据。
2. **Tauri 桌面壳**：`cd app\src-tauri; cargo run`。

> 本机实测：Tauri 壳在 agent 会话里启动时 WebView2 环境创建失败（`Failed to setup app: 拒绝访问 (os error 5)`），
> 上游 themeloom 自己的 app 也一样；同一进程里 WinForms 窗口正常，说明是当前会话对 WebView2 的限制，
> 不是项目代码。因此默认用浏览器模式验证；桌面壳保留，换普通桌面会话可再试。

界面能力：

- 悬停高亮、点击选中，右侧 Inspector 列出该 `class.part(state)` 的全部属性；
- 每个属性带来源标记：`state`（当前状态）/ `part`（部件 Common）/ `class`（类的 Common Properties）；
- 两个舞台：`窗口`（标题栏、边框、标题按钮、菜单、工具栏、选项卡、按钮四态、输入框、滚动条、进度条、状态栏）
  与 `控件`（26 个部件状态的画廊）；
- 顶部可切换样本文件，底部显示平台与计数。

![控件画廊](docs/images/ui-controls.png)

无头验证（不弹窗，验证"点哪里选中什么"）：

```powershell
# 先启动 studio serve，再：
powershell -NoProfile -ExecutionPolicy Bypass -File tools\dev\ui-probe.ps1 -X 150 -Y 228 -Screenshot work\ui.png
# => {"title":"Button.PUSHBUTTON","sub":"... NORMAL ...","props":16,...}
```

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
- [nptr/msstyleEditor](https://github.com/nptr/msstyleEditor) — Vista+ 解析语义、属性与类/部件/状态数据表、绘制判定
