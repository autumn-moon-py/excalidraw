//! 面向 AI 的紧凑场景摘要与文件校验。

use std::collections::{HashMap, HashSet};

use serde_json::{json, Map, Value};

use crate::model::{Element, FixedPointBinding, SceneFile};

fn r1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn binding_element(value: &Value) -> Option<String> {
    serde_json::from_value::<FixedPointBinding>(value.clone())
        .ok()
        .map(|b| b.element_id)
}

fn bounds_of(elements: &[Element]) -> Option<(f64, f64, f64, f64)> {
    if elements.is_empty() {
        return None;
    }
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for el in elements {
        min_x = min_x.min(el.x);
        min_y = min_y.min(el.y);
        max_x = max_x.max(el.x + el.width);
        max_y = max_y.max(el.y + el.height);
    }
    Some((min_x, min_y, max_x - min_x, max_y - min_y))
}

fn box_json(el: &Element) -> Value {
    json!([r1(el.x), r1(el.y), r1(el.width), r1(el.height)])
}

/// 紧凑摘要：绑定文字折叠进容器、箭头用 from/to 表达，尽量少占 token。
pub fn summarize(scene: &SceneFile, full: bool) -> Value {
    let by_id: HashMap<&str, &Element> = scene
        .elements
        .iter()
        .map(|el| (el.id.as_str(), el))
        .collect();
    let group_names = scene.group_names();
    let mut frames = Vec::new();
    let mut items = Vec::new();

    for el in &scene.elements {
        if el.is_deleted {
            continue;
        }
        if el.is_frame() {
            frames.push(json!({
                "id": el.id,
                "name": el.name.clone().unwrap_or_else(|| el.id.clone()),
                "box": box_json(el)
            }));
            continue;
        }
        if el.container_id.is_some() {
            continue;
        }

        let mut obj = Map::new();
        obj.insert("id".into(), json!(el.id));
        obj.insert("type".into(), json!(el.kind));

        let text = if el.is_text() {
            el.text.clone()
        } else {
            el.bound_text_id()
                .and_then(|id| by_id.get(id))
                .and_then(|text| text.text.clone())
        };
        if let Some(text) = text.filter(|t| !t.is_empty()) {
            obj.insert("text".into(), json!(text));
        }
        obj.insert("box".into(), box_json(el));

        if !el.group_ids.is_empty() {
            let labels: Vec<String> = el
                .group_ids
                .iter()
                .map(|gid| group_names.get(gid).cloned().unwrap_or_else(|| gid.clone()))
                .collect();
            obj.insert("group".into(), json!(labels.join("/")));
        }
        if let Some(fid) = &el.frame_id {
            let name = by_id
                .get(fid.as_str())
                .and_then(|f| f.name.clone())
                .unwrap_or_else(|| fid.clone());
            obj.insert("frame".into(), json!(name));
        }
        if el.hidden.unwrap_or(false) {
            obj.insert("hidden".into(), json!(true));
        }
        if el.locked {
            obj.insert("locked".into(), json!(true));
        }
        if let Some(layer) = &el.layer_name {
            if layer != &el.id {
                obj.insert("layer".into(), json!(layer));
            }
        }

        if el.is_linear() {
            if let Some(from) = binding_element(&el.start_binding) {
                obj.insert("from".into(), json!(from));
            }
            if let Some(to) = binding_element(&el.end_binding) {
                obj.insert("to".into(), json!(to));
            }
            if full {
                if let Some(points) = &el.points {
                    let abs: Vec<Value> = points
                        .iter()
                        .map(|p| json!([r1(el.x + p[0]), r1(el.y + p[1])]))
                        .collect();
                    obj.insert("pts".into(), json!(abs));
                }
            }
        }
        items.push(Value::Object(obj));
    }

    let drawable: Vec<&Element> = scene
        .elements
        .iter()
        .filter(|el| !el.is_deleted && !el.is_frame() && !el.hidden.unwrap_or(false))
        .collect();
    let owned: Vec<Element> = drawable.iter().map(|el| (*el).clone()).collect();
    let bounds = bounds_of(&owned)
        .map(|(x, y, w, h)| json!([r1(x), r1(y), r1(w), r1(h)]))
        .unwrap_or_else(|| json!([0, 0, 0, 0]));

    let mut out = Map::new();
    out.insert("count".into(), json!(items.len()));
    out.insert("bounds".into(), bounds);
    out.insert("frames".into(), Value::Array(frames));
    out.insert("elements".into(), Value::Array(items));

    if full {
        let mut groups: HashMap<String, (String, usize)> = HashMap::new();
        for el in &scene.elements {
            for gid in &el.group_ids {
                let entry = groups.entry(gid.clone()).or_insert((
                    group_names.get(gid).cloned().unwrap_or_else(|| gid.clone()),
                    0,
                ));
                entry.1 += 1;
            }
        }
        let mut list: Vec<Value> = groups
            .into_iter()
            .map(|(id, (name, count))| json!({"id": id, "name": name, "count": count}))
            .collect();
        list.sort_by(|a, b| {
            a.get("name")
                .and_then(Value::as_str)
                .cmp(&b.get("name").and_then(Value::as_str))
        });
        out.insert("groups".into(), Value::Array(list));
    }

    Value::Object(out)
}

/// 结构校验：悬空引用算错误，顺序/越界等问题算警告。
pub fn validate(scene: &SceneFile) -> Value {
    let mut errors: Vec<String> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();

    if scene.file_type != "excalidraw" {
        errors.push(format!(
            "文件 type 应为 excalidraw，实际为 {}",
            scene.file_type
        ));
    }
    if scene.version != 2 {
        warnings.push(format!(
            "文件 version 为 {}，当前工具按 v2 处理",
            scene.version
        ));
    }

    let mut seen: HashSet<&str> = HashSet::new();
    for el in &scene.elements {
        if el.id.trim().is_empty() {
            errors.push("存在空 id 的元素".to_string());
        } else if !seen.insert(el.id.as_str()) {
            errors.push(format!("重复 id: {}", el.id));
        }
        if el.width < 0.0 || el.height < 0.0 {
            errors.push(format!("{} ({}) 的宽高为负数", el.id, el.kind));
        }
    }

    let ids: HashSet<&str> = scene.elements.iter().map(|e| e.id.as_str()).collect();
    let frame_ids: HashSet<&str> = scene
        .elements
        .iter()
        .filter(|e| e.is_frame())
        .map(|e| e.id.as_str())
        .collect();
    let by_id: HashMap<&str, &Element> = scene
        .elements
        .iter()
        .map(|el| (el.id.as_str(), el))
        .collect();

    for el in &scene.elements {
        if el.is_text() {
            if el.text.is_none() {
                warnings.push(format!("文字元素 {} 缺少 text 字段", el.id));
            }
            if el.font_size.is_none() || el.font_family.is_none() {
                warnings.push(format!("文字元素 {} 缺少字体信息", el.id));
            }
            if let Some(cid) = &el.container_id {
                match by_id.get(cid.as_str()) {
                    None => errors.push(format!(
                        "文字 {} 的 containerId 指向不存在的元素 {}",
                        el.id, cid
                    )),
                    Some(container) => {
                        if !matches!(
                            container.kind.as_str(),
                            "rectangle" | "diamond" | "ellipse" | "arrow" | "line"
                        ) {
                            errors.push(format!(
                                "文字 {} 的容器 {} 类型为 {}，不能承载文字",
                                el.id, cid, container.kind
                            ));
                        }
                    }
                }
            }
        }

        if el.is_linear() {
            let len = el.points.as_ref().map(|p| p.len()).unwrap_or(0);
            if len < 2 {
                errors.push(format!("线性元素 {} 的 points 少于 2 个点", el.id));
            }
            for (name, binding) in [
                ("startBinding", &el.start_binding),
                ("endBinding", &el.end_binding),
            ] {
                if binding.is_null() {
                    continue;
                }
                match serde_json::from_value::<FixedPointBinding>(binding.clone()) {
                    Ok(parsed) => {
                        if !ids.contains(parsed.element_id.as_str()) {
                            errors.push(format!(
                                "{} 的 {} 指向不存在的元素 {}",
                                el.id, name, parsed.element_id
                            ));
                        }
                        if parsed.fixed_point.iter().any(|v| !(0.0..=1.0).contains(v)) {
                            warnings.push(format!("{} 的 {} 固定点超出 0..1 范围", el.id, name));
                        }
                    }
                    Err(_) => errors.push(format!("{} 的 {} 结构不合法", el.id, name)),
                }
            }
        }

        if el.is_frame() && el.name.as_deref().unwrap_or("").trim().is_empty() {
            warnings.push(format!("画框 {} 没有名称", el.id));
        }

        if let Some(fid) = &el.frame_id {
            if !frame_ids.contains(fid.as_str()) {
                errors.push(format!("{} 的 frameId 指向不存在的画框 {}", el.id, fid));
            } else if let Some(frame) = by_id.get(fid.as_str()) {
                let inside = el.x >= frame.x - 0.5
                    && el.y >= frame.y - 0.5
                    && el.x + el.width <= frame.x + frame.width + 0.5
                    && el.y + el.height <= frame.y + frame.height + 0.5;
                if !inside {
                    warnings.push(format!(
                        "{} 声明属于画框 {}，但位置超出了画框范围",
                        el.id, fid
                    ));
                }
            }
        }

        if let Some(bound) = &el.bound_elements {
            for item in bound {
                if !ids.contains(item.id.as_str()) {
                    errors.push(format!(
                        "{} 的 boundElements 引用了不存在的元素 {}",
                        el.id, item.id
                    ));
                }
                if item.kind != "text" && item.kind != "arrow" {
                    warnings.push(format!(
                        "{} 的 boundElements 含有未知类型 {}",
                        el.id, item.kind
                    ));
                }
            }
        }
    }

    let mut prev_index: Option<&str> = None;
    for el in &scene.elements {
        match el.index.as_deref() {
            None => warnings.push(format!("元素 {} 缺少 index", el.id)),
            Some(index) => {
                if let Some(prev) = prev_index {
                    if index <= prev {
                        warnings.push(format!("元素 {} 的 index 未严格递增", el.id));
                    }
                }
                prev_index = Some(index);
            }
        }
    }

    json!({
        "ok": errors.is_empty(),
        "errors": errors,
        "warnings": warnings,
        "elements": scene.elements.len()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compiler::compile_scene;
    use crate::spec::SceneSpec;
    use serde_json::json;

    #[test]
    fn summary_folds_bound_text() {
        let spec: SceneSpec = serde_json::from_value(json!({
            "nodes": [
                {"name": "A", "type": "rect", "at": [0,0], "text": "房间"},
                {"name": "B", "type": "rect", "at": [300,0], "text": "走廊"}
            ],
            "edges": [{"from": "A", "to": "B", "text": "门"}]
        }))
        .unwrap();
        let (scene, _) = compile_scene(&spec).unwrap();
        let summary = summarize(&scene, false);
        let items = summary.get("elements").unwrap().as_array().unwrap();
        // 两个矩形 + 一条箭头；绑定文字被折叠
        assert_eq!(items.len(), 3);
        assert!(items.iter().any(|i| i.get("text") == Some(&json!("房间"))));
        assert!(items
            .iter()
            .any(|i| i.get("from") == Some(&json!("A")) && i.get("to") == Some(&json!("B"))));
    }

    #[test]
    fn validate_detects_dangling_binding() {
        let spec: SceneSpec = serde_json::from_value(json!({
            "nodes": [{"name": "A"}, {"name": "B"}],
            "edges": [{"from": "A", "to": "B"}]
        }))
        .unwrap();
        let (mut scene, _) = compile_scene(&spec).unwrap();
        scene.elements.retain(|e| e.id != "B");
        let result = validate(&scene);
        assert_eq!(result.get("ok"), Some(&json!(false)));
        let errors = result.get("errors").unwrap().as_array().unwrap();
        assert!(errors
            .iter()
            .any(|e| e.as_str().unwrap().contains("不存在的元素")));
    }
}
