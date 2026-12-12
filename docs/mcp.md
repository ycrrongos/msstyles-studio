# msstyles-studio AI MCP Server (`studio-mcp`)

`studio-mcp` 是 `msstyles-studio` 内置的 **Model Context Protocol (MCP)** 服务器，通过标准 stdio JSON-RPC 2.0 协议暴露 12 个主题工程工具，让 Claude Desktop、Cursor、Windsurf、Gemini CLI 等 AI 助手可以直接分析、批量调色、替换贴图/图集并实时渲染预览 Windows `.msstyles` 主题。

## 构建

```bash
cargo build --release --bin studio-mcp
```

生成的可执行文件位于 `target/release/studio-mcp`（Windows 为 `target/release/studio-mcp.exe`）。

## 客户端配置示例

在 Claude Desktop (`claude_desktop_config.json`)、Cursor (`.cursor/mcp.json`) 或 Gemini CLI (`settings.json`) 中添加：

```json
{
  "mcpServers": {
    "msstyles-studio": {
      "command": "/path/to/msstyles-studio/target/release/studio-mcp"
    }
  }
}
```

## 提供的工具列表

| 工具名 | 功能说明 |
|---|---|
| `inspect_theme` | 解析 `.msstyles` 概览（平台、类/部件/状态/属性数量、IMAGE 与 STREAM 数量） |
| `list_classes` | 列出或按关键字检索主题中的所有类 |
| `get_part_properties` | 读取指定 `(class, part, state)` 的全部有效属性及继承来源 |
| `search_properties` | 跨全主题按类名、属性类型（`color`/`image`/`stream`/`margins` 等）检索属性 |
| `edit_properties` | 批量原地修改颜色、边距、枚举、整数、布尔、贴图引用并自动备份写回 |
| `batch_recolor_theme` | 按类名过滤批量将主题颜色属性柔和混合至目标色板（如 `#7cc7f8`） |
| `list_images` | 列出所有 `IMAGE` 控件图与 `STREAM` DWM 图集资源的 ID、尺寸与体积 |
| `inspect_image_usage` | 查询指定图片/图集被哪些部位引用，以及其 `IMAGECOUNT`/`IMAGELAYOUT`/`SIZINGMARGINS` |
| `export_image` | 将指定 `IMAGE` 或 `STREAM` 导出为直通 Alpha PNG 文件供 AI 视觉检查或编辑 |
| `replace_image` | 从本地直通 Alpha PNG 替换主题中的 `IMAGE` 或 `STREAM`（自动预乘并重建 PE `.rsrc`） |
| `batch_tint_images` | 单次原子重建 PE，批量为多个 `IMAGE`/`STREAM` 贴图着色 |
| `render_preview` | 渲染 `controls` / `window` 预览图（支持 `win10` 假圆角图集 / `win11` 原生圆角 / `basic` 边框） |
