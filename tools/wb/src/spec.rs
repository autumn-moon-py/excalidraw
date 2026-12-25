//! 面向 AI 的紧凑场景描述结构。
//!
//! 设计目标：字段可省略、短键可用、名称可直接互相引用；所有几何与双向字段
//! 由编译器补全，AI 只需要描述“有什么、连到哪”。

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::{Map, Value};

#[derive(Deserialize, Clone, Copy, Debug)]
#[serde(untagged)]
pub enum Pos {
    Array([f64; 2]),
    Object { x: f64, y: f64 },
}

impl Pos {
    pub fn value(self) -> (f64, f64) {
        match self {
            Pos::Array([x, y]) => (x, y),
            Pos::Object { x, y } => (x, y),
        }
    }
}

#[derive(Deserialize, Clone, Copy, Debug)]
#[serde(untagged)]
pub enum Size {
    Array([f64; 2]),
    Object { w: f64, h: f64 },
}

impl Size {
    pub fn value(self) -> (f64, f64) {
        match self {
            Size::Array([w, h]) => (w, h),
            Size::Object { w, h } => (w, h),
        }
    }
}

/// 单个分组引用：纯字符串按名称生成 id 与显示名；
/// 对象形式可显式指定 `id`，让分组 id 与图层面板显示名解耦。
#[derive(Deserialize, Clone, Debug)]
#[serde(untagged)]
pub enum GroupItem {
    Plain(String),
    Named {
        name: String,
        #[serde(default)]
        id: Option<String>,
    },
}

impl GroupItem {
    pub fn display_name(&self) -> &str {
        match self {
            GroupItem::Plain(name) => name,
            GroupItem::Named { name, .. } => name,
        }
    }

    pub fn explicit_id(&self) -> Option<&str> {
        match self {
            GroupItem::Plain(_) => None,
            GroupItem::Named { id, .. } => id.as_deref(),
        }
    }
}

#[derive(Deserialize, Clone, Debug)]
#[serde(untagged)]
pub enum GroupSpec {
    Single(GroupItem),
    Multi(Vec<GroupItem>),
}

impl GroupSpec {
    pub fn entries(&self) -> Vec<GroupItem> {
        match self {
            GroupSpec::Single(item) => {
                if item.display_name().trim().is_empty() {
                    Vec::new()
                } else {
                    vec![item.clone()]
                }
            }
            GroupSpec::Multi(list) => list
                .iter()
                .filter(|item| !item.display_name().trim().is_empty())
                .cloned()
                .collect(),
        }
    }
}

#[derive(Deserialize, Clone, Debug)]
#[serde(untagged)]
pub enum FontSpec {
    Number(u32),
    Name(String),
}

#[derive(Deserialize, Clone, Debug)]
#[serde(untagged)]
pub enum Endpoint {
    Name(String),
    Point([f64; 2]),
}

#[derive(Deserialize, Clone, Debug, Default)]
pub struct FrameSpec {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub at: Option<Pos>,
    #[serde(default)]
    pub x: Option<f64>,
    #[serde(default)]
    pub y: Option<f64>,
    #[serde(default)]
    pub w: Option<f64>,
    #[serde(default)]
    pub h: Option<f64>,
    #[serde(default)]
    pub size: Option<Size>,
    #[serde(default)]
    pub stroke: Option<String>,
    #[serde(default)]
    pub fill: Option<String>,
    #[serde(default)]
    pub layer: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Deserialize, Clone, Debug, Default)]
pub struct LayoutSpec {
    /// row | col | grid
    #[serde(default)]
    pub mode: Option<String>,
    #[serde(default)]
    pub gap: Option<f64>,
    #[serde(default)]
    pub cols: Option<usize>,
    #[serde(default)]
    pub x: Option<f64>,
    #[serde(default)]
    pub y: Option<f64>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Deserialize, Clone, Debug, Default)]
pub struct ItemSpec {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub seed: Option<u64>,
    #[serde(default)]
    pub name: Option<String>,
    /// rectangle | diamond | ellipse | text | arrow | line | frame
    #[serde(rename = "type", default, alias = "shape", alias = "kind")]
    pub kind: Option<String>,

    #[serde(default)]
    pub at: Option<Pos>,
    #[serde(default)]
    pub x: Option<f64>,
    #[serde(default)]
    pub y: Option<f64>,
    #[serde(default)]
    pub w: Option<f64>,
    #[serde(default)]
    pub h: Option<f64>,
    #[serde(default)]
    pub size: Option<Size>,

    #[serde(default, alias = "label")]
    pub text: Option<String>,
    /// 文字颜色（形状内文字单独指定时使用）
    #[serde(default, alias = "textColor")]
    pub text_color: Option<String>,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default, alias = "background")]
    pub fill: Option<String>,
    #[serde(default)]
    pub stroke: Option<String>,
    #[serde(default, alias = "strokeWidth")]
    pub sw: Option<f64>,
    #[serde(default, alias = "strokeStyle")]
    pub dash: Option<String>,
    #[serde(default, alias = "fillStyle")]
    pub fill_style: Option<String>,
    #[serde(default, alias = "roughness")]
    pub rough: Option<f64>,
    #[serde(default)]
    pub opacity: Option<f64>,
    #[serde(default)]
    pub round: Option<bool>,
    #[serde(default)]
    pub font: Option<FontSpec>,
    #[serde(default, alias = "fontSize")]
    pub fs: Option<f64>,
    #[serde(default)]
    pub align: Option<String>,
    #[serde(default, alias = "verticalAlign")]
    pub valign: Option<String>,

    #[serde(default)]
    pub group: Option<GroupSpec>,
    #[serde(default)]
    pub frame: Option<String>,
    #[serde(default, alias = "locked")]
    pub lock: Option<bool>,
    #[serde(default)]
    pub hidden: Option<bool>,
    #[serde(default)]
    pub layer: Option<String>,
    #[serde(default)]
    pub link: Option<String>,
    #[serde(default)]
    pub angle: Option<f64>,

    #[serde(default)]
    pub points: Option<Vec<[f64; 2]>>,

    // 连线专用
    #[serde(default)]
    pub from: Option<Endpoint>,
    #[serde(default)]
    pub to: Option<Endpoint>,
    #[serde(default)]
    pub via: Option<Vec<[f64; 2]>>,
    /// end | both | start | none
    #[serde(default)]
    pub heads: Option<String>,

    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl ItemSpec {
    pub fn display_name(&self) -> Option<String> {
        self.name
            .clone()
            .or_else(|| self.id.clone())
            .filter(|s| !s.trim().is_empty())
    }
}

#[derive(Deserialize, Clone, Debug, Default)]
pub struct SceneSpec {
    #[serde(default)]
    pub frame: Option<FrameSpec>,
    #[serde(default, alias = "viewBackgroundColor")]
    pub background: Option<String>,
    #[serde(default)]
    pub grid: Option<f64>,
    #[serde(default)]
    pub layout: Option<LayoutSpec>,
    #[serde(
        default,
        alias = "elements",
        alias = "els",
        alias = "shapes",
        alias = "items"
    )]
    pub nodes: Vec<ItemSpec>,
    #[serde(default, alias = "links", alias = "arrows")]
    pub edges: Vec<ItemSpec>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Deserialize, Clone, Debug, Default)]
pub struct ScenePatch {
    #[serde(default)]
    pub remove: Vec<String>,
    #[serde(default)]
    pub update: BTreeMap<String, ItemSpec>,
    #[serde(default, alias = "nodes", alias = "elements")]
    pub add: Vec<ItemSpec>,
    #[serde(default, alias = "links", alias = "arrows")]
    pub edges: Vec<ItemSpec>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

pub fn ensure_no_unknown(extra: &Map<String, Value>, context: &str) -> Result<(), String> {
    if extra.is_empty() {
        return Ok(());
    }
    let mut keys: Vec<&str> = extra.keys().map(|k| k.as_str()).collect();
    keys.sort_unstable();
    Err(format!(
        "{} 中存在未知字段: {}（请检查拼写）",
        context,
        keys.join(", ")
    ))
}
