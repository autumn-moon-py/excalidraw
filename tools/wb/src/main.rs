//! wb：AI 友好的 .excalidraw 场景生成与增量编辑工具。

mod compiler;
mod ids;
mod inspect;
mod mcp;
mod model;
mod spec;
mod text;

use std::io::Read;

use serde_json::Value;

use compiler::{apply_patch, compile_scene};
use inspect::{summarize, validate};
use model::SceneFile;
use spec::{ScenePatch, SceneSpec};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = match run(&args) {
        Ok(()) => 0,
        Err(message) => {
            eprintln!("错误: {}", message);
            1
        }
    };
    std::process::exit(code);
}

fn run(args: &[String]) -> Result<(), String> {
    let command = args.first().map(String::as_str).unwrap_or("help");
    match command {
        "build" => cmd_build(&args[1..]),
        "apply" => cmd_apply(&args[1..]),
        "inspect" => cmd_inspect(&args[1..]),
        "validate" => cmd_validate(&args[1..]),
        "mcp" | "serve" => mcp::serve(),
        "help" | "-h" | "--help" => {
            print_help();
            Ok(())
        }
        "--version" | "-V" => {
            println!("wb {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        other => Err(format!("未知命令: {}\n运行 wb --help 查看用法", other)),
    }
}

fn read_input(path: &str) -> Result<String, String> {
    if path == "-" {
        let mut text = String::new();
        std::io::stdin()
            .read_to_string(&mut text)
            .map_err(|e| format!("读取 stdin 失败: {}", e))?;
        Ok(text)
    } else {
        std::fs::read_to_string(path).map_err(|e| format!("读取文件失败 {}: {}", path, e))
    }
}

fn print_json(value: &Value, compact: bool) -> Result<(), String> {
    let text = if compact {
        serde_json::to_string(value)
    } else {
        serde_json::to_string_pretty(value)
    }
    .map_err(|e| format!("序列化输出失败: {}", e))?;
    println!("{}", text);
    Ok(())
}

fn cmd_build(args: &[String]) -> Result<(), String> {
    let mut spec_path: Option<String> = None;
    let mut out_path: Option<String> = None;
    let mut force = false;
    let mut compact = false;
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "-o" | "--out" => {
                i += 1;
                out_path = Some(
                    args.get(i)
                        .ok_or_else(|| "--out 需要一个路径".to_string())?
                        .clone(),
                );
            }
            "--force" => force = true,
            "--compact" => compact = true,
            "-h" | "--help" => {
                print_help();
                return Ok(());
            }
            flag if flag.starts_with('-') && flag != "-" => {
                return Err(format!("未知参数: {}", flag));
            }
            other => {
                if spec_path.is_some() {
                    return Err(format!("多余的参数: {}", other));
                }
                spec_path = Some(other.to_string());
            }
        }
        i += 1;
    }
    let spec_path = spec_path.ok_or_else(|| "build 需要场景描述文件路径（或 -）".to_string())?;
    let content = read_input(&spec_path)?;
    let spec: SceneSpec =
        serde_json::from_str(&content).map_err(|e| format!("解析场景描述失败: {}", e))?;
    let (scene, warnings) = compile_scene(&spec)?;
    for warning in &warnings {
        eprintln!("警告: {}", warning);
    }

    match out_path {
        Some(path) if path == "-" => {
            let text = scene.to_json(!compact)?;
            println!("{}", text);
        }
        Some(path) => {
            if !force && std::path::Path::new(&path).exists() {
                return Err(format!("文件已存在，使用 --force 覆盖: {}", path));
            }
            scene.save(&path)?;
            print_json(
                &serde_json::json!({
                    "path": path,
                    "elements": scene.elements.len(),
                    "warnings": warnings
                }),
                compact,
            )?;
        }
        None => {
            let text = scene.to_json(!compact)?;
            println!("{}", text);
        }
    }
    Ok(())
}

fn cmd_apply(args: &[String]) -> Result<(), String> {
    let mut positional: Vec<String> = Vec::new();
    let mut dry_run = false;
    let mut compact = false;
    for arg in args {
        match arg.as_str() {
            "--dry-run" => dry_run = true,
            "--compact" => compact = true,
            "-h" | "--help" => {
                print_help();
                return Ok(());
            }
            flag if flag.starts_with('-') && flag != "-" => {
                return Err(format!("未知参数: {}", flag));
            }
            other => positional.push(other.to_string()),
        }
    }
    let file = positional
        .first()
        .ok_or_else(|| "apply 需要 .excalidraw 文件路径".to_string())?
        .clone();
    let patch_path = positional
        .get(1)
        .cloned()
        .unwrap_or_else(|| "-".to_string());
    let patch_text = read_input(&patch_path)?;
    let patch: ScenePatch =
        serde_json::from_str(&patch_text).map_err(|e| format!("解析补丁失败: {}", e))?;

    let mut scene = SceneFile::load(&file)?;
    let report = apply_patch(&mut scene, &patch)?;
    if !dry_run {
        scene.save(&file)?;
    }
    print_json(
        &serde_json::json!({
            "path": file,
            "dryRun": dry_run,
            "added": report.added,
            "updated": report.updated,
            "removed": report.removed,
            "warnings": report.warnings
        }),
        compact,
    )
}

fn cmd_inspect(args: &[String]) -> Result<(), String> {
    let mut file: Option<String> = None;
    let mut full = false;
    let mut compact = false;
    for arg in args {
        match arg.as_str() {
            "--full" => full = true,
            "--compact" => compact = true,
            "-h" | "--help" => {
                print_help();
                return Ok(());
            }
            flag if flag.starts_with('-') => return Err(format!("未知参数: {}", flag)),
            other => {
                if file.is_some() {
                    return Err(format!("多余的参数: {}", other));
                }
                file = Some(other.to_string());
            }
        }
    }
    let file = file.ok_or_else(|| "inspect 需要 .excalidraw 文件路径".to_string())?;
    let scene = SceneFile::load(&file)?;
    let mut summary = summarize(&scene, full);
    if let Value::Object(obj) = &mut summary {
        obj.insert("path".into(), serde_json::json!(file));
    }
    print_json(&summary, compact)
}

fn cmd_validate(args: &[String]) -> Result<(), String> {
    let mut file: Option<String> = None;
    let mut compact = false;
    for arg in args {
        match arg.as_str() {
            "--compact" => compact = true,
            "-h" | "--help" => {
                print_help();
                return Ok(());
            }
            flag if flag.starts_with('-') => return Err(format!("未知参数: {}", flag)),
            other => {
                if file.is_some() {
                    return Err(format!("多余的参数: {}", other));
                }
                file = Some(other.to_string());
            }
        }
    }
    let file = file.ok_or_else(|| "validate 需要 .excalidraw 文件路径".to_string())?;
    let scene = SceneFile::load(&file)?;
    let result = validate(&scene);
    let ok = result.get("ok").and_then(Value::as_bool).unwrap_or(false);
    print_json(&result, compact)?;
    if !ok {
        return Err("校验未通过，详见上方 errors".to_string());
    }
    Ok(())
}

fn print_help() {
    let help = r##"wb - AI 友好的 Excalidraw 白板工具

用法:
  wb build <spec.json|-> -o <out.excalidraw> [--force] [--compact]
  wb apply <file.excalidraw> [patch.json|-] [--dry-run]
  wb inspect <file.excalidraw> [--full]
  wb validate <file.excalidraw>
  wb mcp                作为 MCP stdio 服务运行

场景描述示例:
{
  "frame": {"name": "遗迹一层", "w": 1600, "h": 1000},
  "nodes": [
    {"name": "入口", "type": "rect", "at": [100, 100], "text": "入口", "fill": "blue"},
    {"name": "大厅", "type": "ellipse", "at": [400, 100], "w": 240, "h": 180, "text": "大厅"},
    {"name": "宝库", "type": "diamond", "at": [800, 120], "text": "宝库"}
  ],
  "edges": [
    {"from": "入口", "to": "大厅", "text": "木门"}
  ]
}

节点字段:
  name/id, type(rect|diamond|ellipse|text|line|arrow|frame),
  at/x/y, w/h/size, text, fill, stroke, color, sw, dash, rough, opacity,
  round, fs, font, group, frame, layer, hidden, lock, link, angle, points

连线字段:
  from, to, via, text, heads(end|both|start|none)，样式字段同节点

layout:
  {"mode": "row|col|grid", "gap": 40, "cols": 3, "x": 0, "y": 0}
  仅对未指定坐标的节点生效

补丁示例:
{
  "remove": ["旧房间"],
  "update": {"大厅": {"text": "中央大厅", "fill": "#fff3bf"}},
  "add": [{"name": "密室", "type": "rect", "text": "密室"}],
  "edges": [{"from": "大厅", "to": "密室", "text": "暗门"}]
}
"##;
    println!("{}", help.trim_end());
}
