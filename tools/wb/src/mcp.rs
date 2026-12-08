//! 最小 MCP stdio 服务：换行分隔 JSON-RPC 2.0。

use std::io::{self, BufRead, Write};

use serde_json::{json, Value};

use crate::compiler::{apply_patch, compile_scene};
use crate::inspect::{summarize, validate};
use crate::model::SceneFile;
use crate::spec::{ScenePatch, SceneSpec};

pub fn serve() -> Result<(), String> {
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    for line in stdin.lock().lines() {
        let line = line.map_err(|e| format!("读取 stdin 失败: {}", e))?;
        if line.trim().is_empty() {
            continue;
        }
        let request: Value = match serde_json::from_str(&line) {
            Ok(value) => value,
            Err(err) => {
                let response = json!({
                    "jsonrpc": "2.0",
                    "id": Value::Null,
                    "error": {"code": -32700, "message": format!("JSON 解析失败: {}", err)}
                });
                writeln!(stdout, "{}", response).map_err(|e| e.to_string())?;
                stdout.flush().map_err(|e| e.to_string())?;
                continue;
            }
        };

        let id = request.get("id").cloned();
        if id.is_none() {
            // 通知（initialized / cancelled 等）无需响应
            continue;
        }
        let method = request
            .get("method")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let params = request.get("params").cloned().unwrap_or(Value::Null);

        let response = match dispatch(method, &params) {
            Ok(result) => json!({"jsonrpc": "2.0", "id": id, "result": result}),
            Err(message) => json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": {"code": -32000, "message": message}
            }),
        };
        writeln!(stdout, "{}", response).map_err(|e| e.to_string())?;
        stdout.flush().map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn dispatch(method: &str, params: &Value) -> Result<Value, String> {
    match method {
        "initialize" => Ok(json!({
            "protocolVersion": "2024-11-05",
            "capabilities": {"tools": {"listChanged": false}},
            "serverInfo": {"name": "wb", "version": env!("CARGO_PKG_VERSION")}
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(tools_list()),
        "tools/call" => call_tool(params),
        other => Err(format!("未知方法: {}", other)),
    }
}

fn tools_list() -> Value {
    json!({
        "tools": [
            {
                "name": "build_scene",
                "description": "用紧凑 JSON 场景描述生成完整 .excalidraw 文件。节点支持 name/type/at/w/h/text/fill/stroke/group/frame/round/fs；连线用 from/to/via/text/heads。省略坐标时按 layout 自动排布，箭头绑定、容器文字、分组与画框归属会自动补全。",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "spec": {
                            "description": "场景描述对象，或它的 JSON 字符串",
                            "anyOf": [{"type": "object"}, {"type": "string"}]
                        },
                        "path": {
                            "type": "string",
                            "description": "输出 .excalidraw 路径；省略时只返回文件内容"
                        },
                        "overwrite": {
                            "type": "boolean",
                            "default": true,
                            "description": "目标文件已存在时是否覆盖"
                        }
                    },
                    "required": ["spec"]
                }
            },
            {
                "name": "apply_patch",
                "description": "对已有 .excalidraw 做增量修改。patch 支持 remove（名称数组）、update（名称到字段的映射）、add（节点数组）、edges（连线数组）。其余绑定关系会自动同步。",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string", "description": ".excalidraw 文件路径"},
                        "patch": {
                            "description": "补丁对象，或它的 JSON 字符串",
                            "anyOf": [{"type": "object"}, {"type": "string"}]
                        },
                        "dryRun": {
                            "type": "boolean",
                            "default": false,
                            "description": "只计算不写回文件"
                        }
                    },
                    "required": ["path", "patch"]
                }
            },
            {
                "name": "inspect_scene",
                "description": "读取 .excalidraw 并返回紧凑摘要：元素 id/type/text/box/group/frame、箭头的 from/to。绑定文字会折叠进容器，适合快速了解现有地图。",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string"},
                        "full": {
                            "type": "boolean",
                            "default": false,
                            "description": "额外返回线段绝对坐标与分组统计"
                        }
                    },
                    "required": ["path"]
                }
            },
            {
                "name": "validate_scene",
                "description": "校验 .excalidraw 结构：重复 id、悬空绑定、文字容器、画框归属、索引顺序等。",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string"}
                    },
                    "required": ["path"]
                }
            }
        ]
    })
}

fn call_tool(params: &Value) -> Result<Value, String> {
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| "tools/call 缺少 name".to_string())?;
    let args = params
        .get("arguments")
        .cloned()
        .unwrap_or_else(|| json!({}));

    let result = match name {
        "build_scene" => tool_build_scene(&args),
        "apply_patch" => tool_apply_patch(&args),
        "inspect_scene" => tool_inspect(&args),
        "validate_scene" => tool_validate(&args),
        other => Err(format!("未知工具: {}", other)),
    };

    match result {
        Ok(value) => Ok(json!({
            "content": [{"type": "text", "text": serde_json::to_string(&value).unwrap_or_default()}],
            "isError": false
        })),
        Err(message) => Ok(json!({
            "content": [{"type": "text", "text": format!("错误: {}", message)}],
            "isError": true
        })),
    }
}

fn parse_value<T: serde::de::DeserializeOwned>(value: &Value, label: &str) -> Result<T, String> {
    match value {
        Value::String(text) => {
            serde_json::from_str(text).map_err(|e| format!("解析 {} 失败: {}", label, e))
        }
        other => {
            serde_json::from_value(other.clone()).map_err(|e| format!("解析 {} 失败: {}", label, e))
        }
    }
}

fn tool_build_scene(args: &Value) -> Result<Value, String> {
    let spec_value = args
        .get("spec")
        .ok_or_else(|| "build_scene 缺少 spec".to_string())?;
    let spec: SceneSpec = parse_value(spec_value, "spec")?;
    let (scene, warnings) = compile_scene(&spec)?;
    let path = args.get("path").and_then(Value::as_str).unwrap_or("");
    let overwrite = args
        .get("overwrite")
        .and_then(Value::as_bool)
        .unwrap_or(true);

    let mut out = serde_json::Map::new();
    out.insert("elements".into(), json!(scene.elements.len()));
    out.insert("warnings".into(), json!(warnings));
    if path.is_empty() {
        out.insert("content".into(), json!(scene.to_json(true)?));
    } else {
        if !overwrite && std::path::Path::new(path).exists() {
            return Err(format!("文件已存在且 overwrite=false: {}", path));
        }
        scene.save(path)?;
        out.insert("path".into(), json!(path));
    }
    Ok(Value::Object(out))
}

fn tool_apply_patch(args: &Value) -> Result<Value, String> {
    let path = args
        .get("path")
        .and_then(Value::as_str)
        .ok_or_else(|| "apply_patch 缺少 path".to_string())?;
    let patch_value = args
        .get("patch")
        .ok_or_else(|| "apply_patch 缺少 patch".to_string())?;
    let patch: ScenePatch = parse_value(patch_value, "patch")?;
    let dry_run = args.get("dryRun").and_then(Value::as_bool).unwrap_or(false);

    let mut scene = SceneFile::load(path)?;
    let report = apply_patch(&mut scene, &patch)?;
    if !dry_run {
        scene.save(path)?;
    }
    Ok(json!({
        "path": path,
        "dryRun": dry_run,
        "added": report.added,
        "updated": report.updated,
        "removed": report.removed,
        "warnings": report.warnings,
        "summary": summarize(&scene, false)
    }))
}

fn tool_inspect(args: &Value) -> Result<Value, String> {
    let path = args
        .get("path")
        .and_then(Value::as_str)
        .ok_or_else(|| "inspect_scene 缺少 path".to_string())?;
    let full = args.get("full").and_then(Value::as_bool).unwrap_or(false);
    let scene = SceneFile::load(path)?;
    let mut summary = summarize(&scene, full);
    if let Value::Object(obj) = &mut summary {
        obj.insert("path".into(), json!(path));
    }
    Ok(summary)
}

fn tool_validate(args: &Value) -> Result<Value, String> {
    let path = args
        .get("path")
        .and_then(Value::as_str)
        .ok_or_else(|| "validate_scene 缺少 path".to_string())?;
    let scene = SceneFile::load(path)?;
    Ok(validate(&scene))
}
