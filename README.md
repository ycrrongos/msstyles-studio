# msstyles-studio

Windows 10/11 主题（`.msstyles`，Vista+ 格式）可视化编辑器：在合成预览里右键某个元素，就改这个元素。

- 方案与里程碑：[`docs/方案.md`](docs/方案.md)
- 当前阶段：**M0（评估与脚手架）**，尚未开始写编辑器代码

## 目录

```
docs/                     方案与评估结论
refs/                     上游参考源码（gitignore，只读）
  themeloom/              骨架来源：Rust core + Tauri + React（MIT）
  msstyleEditor/          Vista+ 解析、属性数据表、绘制判定来源（C#，MIT）
tools/
  export-tables/          从 msstyleEditor 导出类/部件/状态/属性/枚举数据表
  probe/                  PE 资源遍历、写回路线实测
```

## 工具链要求

| 用途 | 要求 | 本机状态（2026-12-09） |
|---|---|---|
| 版本控制 | git | 2.56.1 已装 |
| core / CLI | Rust 1.80+、MSVC Build Tools 2022 + Windows SDK | 1.100.1 / 14.44.35207 / 10.0.26100.0 已装并验证 |
| 前端 / 壳 | Node 20+、Tauri 2.12.x（WebView2） | 26.14.0 / 2.12.6 / WebView2 158 已装并验证 |
| M0 工具脚本 | PowerShell 5.1、.NET Framework 4.x csc 或 Roslyn | 可用 |

Rust 构建需要显式指定 MSVC 与 SDK 路径（Rust 不会自动发现）：

```powershell
$msvc = 'C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Tools\MSVC\14.44.35207\bin\Hostx64\x64'
$sdk  = 'C:\Program Files (x86)\Windows Kits\10'
$env:Path = "$msvc;$sdk\bin\10.0.26100.0\x64;$env:Path"
$env:LIB = "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Tools\MSVC\14.44.35207\lib\x64;$sdk\Lib\10.0.26100.0\um\x64;$sdk\Lib\10.0.26100.0\ucrt\x64"
```

实测：`cargo test --workspace` 全绿，`npx tauri build` 产出 exe + MSI + NSIS。

## 许可

本项目派生自两个 MIT 项目，保留其许可与版权声明：

- [maluramichael/themeloom](https://github.com/maluramichael/themeloom) — PE 读写、渲染器骨架、Session、Tauri 壳
- [nptr/msstyleEditor](https://github.com/nptr/msstyleEditor) — Vista+ 解析语义、属性与类/部件/状态数据表、绘制判定
