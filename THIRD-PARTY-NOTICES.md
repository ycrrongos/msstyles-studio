# 第三方许可与来源

本项目（`msstyles-studio`）是以下两个 MIT 项目的派生作品。所有移植代码在源文件头部注明来源。

## themeloom

- 上游：https://github.com/maluramichael/themeloom
- 许可：MIT
- 使用方式：
  - `crates/studio-pe`：`read.rs` / `lib.rs` 的资源树读取与 `ResourceSet` 模型直接移植（去掉了整份重建式的写入器）。
  - 设计参考：三栏布局、Scene/Region 预览命中模型、Tauri 单入口命令、Session 撤销。
- 版权：Copyright (c) 2026 Michael Malura

```
MIT License

Copyright (c) 2026 Michael Malura

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## msstyleEditor / libmsstyle

- 上游：https://github.com/nptr/msstyleEditor
- 许可：MIT
- 使用方式：
  - `crates/studio-core/src/vista/propstream.rs`：Vista+ 属性流（32 字节头、各类型负载、头部启发式、跳过未知字节的恢复策略）逐条移植自 `libmsstyle/PropertyStream.cs` 与 `StyleProperty.cs`。
  - `crates/studio-core/data/tables.json`：由 `tools/export-tables/` 从 `VisualStylePartMap` / `VisualStyleStateMap` / `VisualStylePropertyMap` / `VisualStyleEnumMap` / `VisualStyleAnimationMap` 导出，不手抄。
  - `tools/ref-dump/`：直接编译 `libmsstyle` 源文件得到的参考转储器，用于验收（计数与属性值必须逐项一致）。
  - 测试夹具 `w7_aero.msstyles` 来自其 `libmsstyleTests/styles/`（仓库不分发样本文件）。
- 版权：Copyright (c) 2017-2024 nptr

```
MIT License

Copyright (c) 2017-2024 nptr

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## 主题样本（不随仓库分发）

`fixtures/` 下的 `aero.msstyles`、`aerolite.msstyles` 等是 Microsoft Windows 的系统文件，`MaoyuNing.msstyles` 是私有主题，仅在本机用于验收，`.gitignore` 已排除 `*.msstyles`。
