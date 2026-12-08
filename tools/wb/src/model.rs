//! `.excalidraw` v2 文件模型。
//!
//! 反序列化使用 `flatten` 保留未知字段，保证经过本工具修改后的文件不会丢失
//! 原版或本仓库扩展字段。

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use crate::ids::{now_ms, random_int31};

pub const DEFAULT_STROKE: &str = "#1e1e1e";
pub const DEFAULT_TRANSPARENT: &str = "transparent";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BoundElement {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct FixedPointBinding {
    #[serde(rename = "elementId")]
    pub element_id: String,
    #[serde(rename = "fixedPoint")]
    pub fixed_point: [f64; 2],
    pub mode: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Element {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub x: f64,
    #[serde(default)]
    pub y: f64,
    #[serde(default)]
    pub width: f64,
    #[serde(default)]
    pub height: f64,
    #[serde(default)]
    pub angle: f64,
    #[serde(rename = "strokeColor", default = "default_stroke")]
    pub stroke_color: String,
    #[serde(rename = "backgroundColor", default = "default_transparent")]
    pub background_color: String,
    #[serde(rename = "fillStyle", default = "default_fill_style")]
    pub fill_style: String,
    #[serde(rename = "strokeWidth", default = "default_stroke_width")]
    pub stroke_width: f64,
    #[serde(rename = "strokeStyle", default = "default_stroke_style")]
    pub stroke_style: String,
    #[serde(default, skip_serializing_if = "Value::is_null")]
    pub roundness: Value,
    #[serde(default = "default_roughness")]
    pub roughness: f64,
    #[serde(default = "default_opacity")]
    pub opacity: f64,
    #[serde(default = "random_int31")]
    pub seed: u64,
    #[serde(default = "default_version")]
    pub version: u64,
    #[serde(rename = "versionNonce", default = "random_int31")]
    pub version_nonce: u64,
    #[serde(default)]
    pub index: Option<String>,
    #[serde(rename = "isDeleted", default)]
    pub is_deleted: bool,
    #[serde(rename = "groupIds", default)]
    pub group_ids: Vec<String>,
    #[serde(rename = "frameId", default)]
    pub frame_id: Option<String>,
    #[serde(rename = "boundElements", default)]
    pub bound_elements: Option<Vec<BoundElement>>,
    #[serde(default = "now_ms")]
    pub updated: i64,
    #[serde(default)]
    pub link: Option<String>,
    #[serde(default)]
    pub locked: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hidden: Option<bool>,
    #[serde(rename = "layerName", default, skip_serializing_if = "Option::is_none")]
    pub layer_name: Option<String>,
    #[serde(
        rename = "customData",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub custom_data: Option<Value>,

    // 文字元素
    #[serde(rename = "fontSize", default, skip_serializing_if = "Option::is_none")]
    pub font_size: Option<f64>,
    #[serde(
        rename = "fontFamily",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub font_family: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(
        rename = "originalText",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub original_text: Option<String>,
    #[serde(rename = "textAlign", default, skip_serializing_if = "Option::is_none")]
    pub text_align: Option<String>,
    #[serde(
        rename = "verticalAlign",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub vertical_align: Option<String>,
    #[serde(
        rename = "containerId",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub container_id: Option<String>,
    #[serde(
        rename = "autoResize",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub auto_resize: Option<bool>,
    #[serde(
        rename = "lineHeight",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub line_height: Option<f64>,

    // 线性元素
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub points: Option<Vec<[f64; 2]>>,
    #[serde(
        rename = "startBinding",
        default,
        skip_serializing_if = "Value::is_null"
    )]
    pub start_binding: Value,
    #[serde(rename = "endBinding", default, skip_serializing_if = "Value::is_null")]
    pub end_binding: Value,
    #[serde(
        rename = "startArrowhead",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub start_arrowhead: Option<String>,
    #[serde(
        rename = "endArrowhead",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub end_arrowhead: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub polygon: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub elbowed: Option<bool>,

    // 画框元素
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,

    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

fn default_stroke() -> String {
    DEFAULT_STROKE.to_string()
}

fn default_transparent() -> String {
    DEFAULT_TRANSPARENT.to_string()
}

fn default_fill_style() -> String {
    "solid".to_string()
}

fn default_stroke_width() -> f64 {
    2.0
}

fn default_stroke_style() -> String {
    "solid".to_string()
}

fn default_roughness() -> f64 {
    1.0
}

fn default_opacity() -> f64 {
    100.0
}

fn default_version() -> u64 {
    1
}

impl Element {
    pub fn base(kind: &str, id: &str, x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            id: id.to_string(),
            kind: kind.to_string(),
            x,
            y,
            width,
            height,
            angle: 0.0,
            stroke_color: DEFAULT_STROKE.to_string(),
            background_color: DEFAULT_TRANSPARENT.to_string(),
            fill_style: "solid".to_string(),
            stroke_width: 2.0,
            stroke_style: "solid".to_string(),
            roundness: Value::Null,
            roughness: 1.0,
            opacity: 100.0,
            seed: random_int31(),
            version: 1,
            version_nonce: random_int31(),
            index: None,
            is_deleted: false,
            group_ids: Vec::new(),
            frame_id: None,
            bound_elements: Some(Vec::new()),
            updated: now_ms(),
            link: None,
            locked: false,
            hidden: None,
            layer_name: None,
            custom_data: None,
            font_size: None,
            font_family: None,
            text: None,
            original_text: None,
            text_align: None,
            vertical_align: None,
            container_id: None,
            auto_resize: None,
            line_height: None,
            points: None,
            start_binding: Value::Null,
            end_binding: Value::Null,
            start_arrowhead: None,
            end_arrowhead: None,
            polygon: None,
            elbowed: None,
            name: None,
            extra: Map::new(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn new_text(
        id: &str,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        text: &str,
        font_size: f64,
        font_family: u32,
    ) -> Self {
        let mut el = Self::base("text", id, x, y, width, height);
        el.font_size = Some(font_size);
        el.font_family = Some(font_family);
        el.line_height = Some(crate::text::line_height(font_family));
        el.text = Some(text.to_string());
        el.original_text = Some(text.to_string());
        el.text_align = Some("left".to_string());
        el.vertical_align = Some("top".to_string());
        el.auto_resize = Some(true);
        el.container_id = None;
        el
    }

    pub fn is_frame(&self) -> bool {
        self.kind == "frame"
    }

    pub fn is_text(&self) -> bool {
        self.kind == "text"
    }

    pub fn is_linear(&self) -> bool {
        self.kind == "arrow" || self.kind == "line"
    }

    pub fn bound_text_id(&self) -> Option<&str> {
        self.bound_elements
            .as_ref()
            .and_then(|list| list.iter().find(|b| b.kind == "text"))
            .map(|b| b.id.as_str())
    }

    pub fn center(&self) -> (f64, f64) {
        (self.x + self.width / 2.0, self.y + self.height / 2.0)
    }

    /// 元素被显式修改时递增版本，便于 Excalidraw 协作层识别更新。
    pub fn touch(&mut self) {
        self.version = self.version.saturating_add(1);
        self.version_nonce = random_int31();
        self.updated = now_ms();
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SceneFile {
    #[serde(rename = "type", default = "file_type")]
    pub file_type: String,
    #[serde(default = "file_version")]
    pub version: u32,
    #[serde(default = "file_source")]
    pub source: String,
    #[serde(default)]
    pub elements: Vec<Element>,
    #[serde(rename = "appState", default, skip_serializing_if = "Value::is_null")]
    pub app_state: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub files: Option<Value>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

fn file_type() -> String {
    "excalidraw".to_string()
}

fn file_version() -> u32 {
    2
}

fn file_source() -> String {
    "wb-rust".to_string()
}

impl Default for SceneFile {
    fn default() -> Self {
        Self {
            file_type: file_type(),
            version: file_version(),
            source: file_source(),
            elements: Vec::new(),
            app_state: json!({
                "gridSize": 20,
                "gridStep": 5,
                "viewBackgroundColor": "#ffffff",
                "groupNames": {},
                "collapsedLayerGroups": {}
            }),
            files: Some(json!({})),
            extra: Map::new(),
        }
    }
}

impl SceneFile {
    pub fn load(path: &str) -> Result<Self, String> {
        let content =
            std::fs::read_to_string(path).map_err(|e| format!("读取文件失败 {}: {}", path, e))?;
        Self::from_json(&content)
    }

    pub fn from_json(content: &str) -> Result<Self, String> {
        let mut scene: SceneFile =
            serde_json::from_str(content).map_err(|e| format!("解析 .excalidraw 失败: {}", e))?;
        scene.normalize();
        Ok(scene)
    }

    pub fn normalize(&mut self) {
        if self.app_state.is_null() {
            self.app_state = json!({});
        }
        if self.files.is_none() {
            self.files = Some(json!({}));
        }
    }

    pub fn to_json(&self, pretty: bool) -> Result<String, String> {
        let mut scene = self.clone();
        scene.normalize();
        if pretty {
            serde_json::to_string_pretty(&scene).map_err(|e| format!("序列化失败: {}", e))
        } else {
            serde_json::to_string(&scene).map_err(|e| format!("序列化失败: {}", e))
        }
    }

    pub fn save(&self, path: &str) -> Result<(), String> {
        if let Some(parent) = std::path::Path::new(path).parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("创建目录失败 {}: {}", parent.display(), e))?;
            }
        }
        let json = self.to_json(true)?;
        std::fs::write(path, json).map_err(|e| format!("写入文件失败 {}: {}", path, e))
    }

    /// 按 id、图层名、画框名查找元素下标。
    #[allow(dead_code)]
    pub fn find_index(&self, key: &str) -> Option<usize> {
        self.elements.iter().position(|el| {
            el.id == key
                || el.layer_name.as_deref() == Some(key)
                || (el.is_frame() && el.name.as_deref() == Some(key))
        })
    }

    #[allow(dead_code)]
    pub fn find(&self, key: &str) -> Option<&Element> {
        self.find_index(key).map(|i| &self.elements[i])
    }

    pub fn group_names(&self) -> BTreeMap<String, String> {
        self.app_state
            .get("groupNames")
            .and_then(|v| v.as_object())
            .map(|obj| {
                obj.iter()
                    .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string())))
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn set_group_names(&mut self, names: &BTreeMap<String, String>) {
        if !self.app_state.is_object() {
            self.app_state = json!({});
        }
        let obj = self
            .app_state
            .as_object_mut()
            .expect("appState normalized to object");
        obj.insert(
            "groupNames".to_string(),
            Value::Object(
                names
                    .iter()
                    .map(|(k, v)| (k.clone(), Value::String(v.clone())))
                    .collect(),
            ),
        );
    }
}

pub fn color_or(value: Option<&str>, default: &str) -> String {
    match value {
        Some(v) => normalize_color(v),
        None => default.to_string(),
    }
}

/// 支持少量常用颜色名，其余一律按原值透传。
pub fn normalize_color(value: &str) -> String {
    match value.trim().to_ascii_lowercase().as_str() {
        "white" => "#ffffff".to_string(),
        "black" => "#1e1e1e".to_string(),
        "red" => "#e03131".to_string(),
        "green" => "#2f9e44".to_string(),
        "blue" => "#1971c2".to_string(),
        "yellow" => "#f08c00".to_string(),
        "orange" => "#e8590c".to_string(),
        "purple" | "violet" => "#6741d9".to_string(),
        "gray" | "grey" => "#868e96".to_string(),
        "cyan" => "#0c8599".to_string(),
        "teal" => "#099268".to_string(),
        "pink" => "#c2255c".to_string(),
        "transparent" | "none" => "transparent".to_string(),
        other => other.to_string(),
    }
}
