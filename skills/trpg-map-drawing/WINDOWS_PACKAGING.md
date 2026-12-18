# Windows 自包含命令行工具包方案

## 目标

把 `trpg-map-drawing` 技能封装为 Windows 命令行工具包：目录内自带原生可执行文件，运行时不需要 Dart SDK、Rust 工具链、网络或系统字体，用户机器无需二次配置环境，AI 按 `SKILL.md` 调用即可生成 `.excalidraw` 战术地图。

## 方案要点

- 计划文件由 Dart 代码改为 JSON（`MapPlan` 模型映射，字段见 `SKILL.md` 的 JSON 计划字段表）。
- 生成器编译为 `mapgen.exe`（Dart AOT），编译器为 `wb.exe`（Rust release），两者均为单文件原生程序。
- 工具包与 `SKILL.md` 同目录分发，AI 以工具目录为基准调用。

## 当前进度

已完成代码改造与本机（macOS）验证：

- `scaffold/lib/src/plan_json.dart`：JSON 计划解析与字段校验，报错带 JSON 路径。
- `scaffold/bin/mapgen.dart`：命令行入口，`mapgen <计划.json> [-o <输出前缀>]`。
- `scaffold/plans/example_inn.json`：示例计划，已替换原 Dart 示例。
- `pack/build-windows.ps1`：Windows 构建、汇总与冒烟测试脚本。
- `SKILL.md`（v2.2）：工作流、命令与 JSON 字段表已同步。
- 本机验证：`dart analyze` 无问题；示例计划经 `mapgen` 与 `wb build`、`wb validate` 链路通过（`ok: true`）。

尚未执行：

- 在 Windows 上运行构建脚本，产出 `mapgen.exe`、`wb.exe` 并完成冒烟测试。
- 将 `dist/trpg-map-win/` 分发给实际使用环境并在 Windows 上实跑一次技能工作流。

## Windows 构建步骤（待执行）

构建机要求：Windows + PowerShell 7（pwsh）+ Dart SDK 3.x + Rust 工具链（仅构建机需要）。

在仓库根目录执行：

```powershell
pwsh -File skills\trpg-map-drawing\pack\build-windows.ps1
```

可选参数 `-OutDir <目录>` 指定产物目录，默认 `skills\trpg-map-drawing\dist\trpg-map-win`。

脚本流程：

1. `dart pub get` + `dart compile exe bin/mapgen.dart -o mapgen.exe`。
2. `cargo build --release --locked`，复制 `target\release\wb.exe`。
3. 复制 `SKILL.md` 与 `scaffold\plans\example_inn.json` 到 `examples\example_inn.json`。
4. 冒烟测试：对示例计划执行 `mapgen.exe` → `wb.exe build --force` → `wb.exe validate --compact`，校验返回 `ok: true`，结束后清理临时目录。

## 产物布局

```text
trpg-map-win/
  SKILL.md
  mapgen.exe
  wb.exe
  examples/
    example_inn.json
```

## 运行时命令（工具目录内）

```text
<工具目录>\mapgen.exe <计划.json> -o out\<模组>
<工具目录>\wb.exe build out\<模组>.json -o out\<模组>.excalidraw --force
<工具目录>\wb.exe validate out\<模组>.excalidraw --compact
```

## 注意事项

- `dart compile exe` 不支持交叉编译，`mapgen.exe` 必须在 Windows 上构建。
- 模型新增字段时需同步修改 `scaffold/lib/src/model.dart`、`scaffold/lib/src/plan_json.dart` 与 `SKILL.md` 字段表，再重新执行打包脚本。
- 区域名新增汉字时，需先补进 `scaffold/lib/src/cjk_glyphs.dart`，否则 PNG 预览会缺字（画布不受影响）。
- 未在 Windows 实机验证前，不把 `dist` 目录当成最终交付物。
