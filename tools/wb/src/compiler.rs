//! 紧凑场景描述 -> 完整 `.excalidraw` 元素的编译器，以及增量补丁应用。

use std::collections::{BTreeMap, HashMap, HashSet};

use serde_json::{json, Value};

use crate::ids::{seq_index, slug, unique_id};
use crate::model::*;
use crate::spec::*;
use crate::text::*;

#[derive(Default, Debug)]
pub struct PatchReport {
    pub added: usize,
    pub updated: usize,
    pub removed: usize,
    pub warnings: Vec<String>,
}

#[derive(Clone, Copy, PartialEq)]
enum LayoutMode {
    Row,
    Col,
    Grid,
}

#[derive(Clone, Copy)]
struct Cursor {
    x: f64,
    y: f64,
    origin_x: f64,
    row_h: f64,
    col: usize,
}

pub struct Compiler {
    pub elements: Vec<Element>,
    group_names: BTreeMap<String, String>,
    used: HashSet<String>,
    mode: LayoutMode,
    gap: f64,
    cols: usize,
    origin: (f64, f64),
    cursors: HashMap<String, Cursor>,
    auto_layout: bool,
    auto_next: (f64, f64),
    default_frame: Option<String>,
    dirty: HashSet<String>,
    warnings: Vec<String>,
    added: usize,
    updated: usize,
    removed: usize,
}

impl Compiler {
    fn new_for_spec(spec: &SceneSpec) -> Result<Self, String> {
        let layout = spec.layout.clone().unwrap_or_default();
        ensure_no_unknown(&layout.extra, "layout")?;
        let mode = match layout
            .mode
            .as_deref()
            .unwrap_or("grid")
            .to_ascii_lowercase()
            .as_str()
        {
            "row" => LayoutMode::Row,
            "col" | "column" => LayoutMode::Col,
            _ => LayoutMode::Grid,
        };
        Ok(Self {
            elements: Vec::new(),
            group_names: BTreeMap::new(),
            used: HashSet::new(),
            mode,
            gap: layout.gap.unwrap_or(40.0).max(0.0),
            cols: layout.cols.unwrap_or(3).max(1),
            origin: (layout.x.unwrap_or(0.0), layout.y.unwrap_or(0.0)),
            cursors: HashMap::new(),
            auto_layout: true,
            auto_next: (layout.x.unwrap_or(0.0), layout.y.unwrap_or(0.0)),
            default_frame: None,
            dirty: HashSet::new(),
            warnings: Vec::new(),
            added: 0,
            updated: 0,
            removed: 0,
        })
    }

    fn from_scene(scene: &SceneFile) -> Self {
        let elements = scene.elements.clone();
        let used = elements.iter().map(|e| e.id.clone()).collect();
        let group_names = scene.group_names();
        let auto_next = bounds_of(&elements)
            .map(|(_, min_y, max_x, _)| (max_x + 80.0, min_y))
            .unwrap_or((0.0, 0.0));
        Self {
            elements,
            group_names,
            used,
            mode: LayoutMode::Grid,
            gap: 40.0,
            cols: 3,
            origin: (0.0, 0.0),
            cursors: HashMap::new(),
            auto_layout: false,
            auto_next,
            default_frame: None,
            dirty: HashSet::new(),
            warnings: Vec::new(),
            added: 0,
            updated: 0,
            removed: 0,
        }
    }

    fn alloc_id(&mut self, hint: Option<&str>, prefix: &str) -> String {
        unique_id(hint, prefix, &mut self.used)
    }

    fn push(&mut self, el: Element) -> usize {
        self.used.insert(el.id.clone());
        self.dirty.insert(el.id.clone());
        self.elements.push(el);
        self.elements.len() - 1
    }

    fn insert_at(&mut self, pos: usize, el: Element) -> usize {
        self.used.insert(el.id.clone());
        self.dirty.insert(el.id.clone());
        let pos = pos.min(self.elements.len());
        self.elements.insert(pos, el);
        pos
    }

    fn frame_index(&self, key: &str) -> Option<usize> {
        self.elements.iter().position(|e| {
            e.is_frame()
                && (e.id == key
                    || e.name.as_deref() == Some(key)
                    || e.layer_name.as_deref() == Some(key))
        })
    }

    fn frame_id(&self, key: &str) -> Result<String, String> {
        self.frame_index(key)
            .map(|i| self.elements[i].id.clone())
            .ok_or_else(|| format!("未找到画框: {}（请先声明 frame 或 type=frame 的元素）", key))
    }

    /// 增量新增元素时，若未显式指定画框，则按位置自动归入包含它的画框。
    fn containing_frame(&self, el: &Element) -> Option<String> {
        self.elements
            .iter()
            .find(|frame| {
                frame.is_frame()
                    && el.x >= frame.x
                    && el.y >= frame.y
                    && el.x + el.width <= frame.x + frame.width
                    && el.y + el.height <= frame.y + frame.height
            })
            .map(|frame| frame.id.clone())
    }

    fn resolve_groups(&mut self, groups: &GroupSpec, scope: &str) -> Vec<String> {
        let prefix = if scope.is_empty() {
            "group".to_string()
        } else {
            format!("group-{}", slug(scope))
        };
        groups
            .entries()
            .into_iter()
            .filter_map(|entry| {
                let name = entry.display_name().trim().to_string();
                if name.is_empty() {
                    return None;
                }
                // 对象形式显式给出 id 时，id 决定分组键，name 只作为图层显示名
                let explicit = entry
                    .explicit_id()
                    .map(str::trim)
                    .filter(|id| !id.is_empty())
                    .map(slug)
                    .filter(|id| !id.is_empty());
                let gid = match explicit {
                    Some(id) => format!("group-{}", id),
                    None => format!("{}-{}", prefix, slug(&name)),
                };
                self.group_names.insert(gid.clone(), name);
                Some(gid)
            })
            .collect()
    }

    fn group_scope(&self, item: &ItemSpec) -> String {
        match item.frame.as_deref() {
            Some(key) if !is_no_frame(key) => key.to_string(),
            Some(_) => String::new(),
            None => self.default_frame.clone().unwrap_or_default(),
        }
    }

    fn position_for(&mut self, item: &ItemSpec, w: f64, h: f64) -> Result<(f64, f64), String> {
        if let Some(pos) = item.at {
            return Ok(pos.value());
        }
        if item.x.is_some() || item.y.is_some() {
            return Ok((
                item.x.unwrap_or(self.origin.0),
                item.y.unwrap_or(self.origin.1),
            ));
        }
        let frame_idx = match item.frame.as_deref() {
            Some(key) => Some(
                self.frame_index(key)
                    .ok_or_else(|| format!("未找到画框: {}", key))?,
            ),
            None => None,
        };
        Ok(self.take_slot(frame_idx, w, h))
    }

    fn take_slot(&mut self, frame_idx: Option<usize>, w: f64, h: f64) -> (f64, f64) {
        if !self.auto_layout {
            let pos = self.auto_next;
            self.auto_next.1 += h + self.gap;
            if self.auto_next.1 > 4000.0 {
                self.auto_next = (pos.0 + 400.0, 0.0);
            }
            return pos;
        }
        let (key, origin) = match frame_idx {
            Some(idx) => {
                let frame = &self.elements[idx];
                (frame.id.clone(), (frame.x + 20.0, frame.y + 50.0))
            }
            None => (String::new(), self.origin),
        };
        let cursor = self.cursors.entry(key).or_insert(Cursor {
            x: origin.0,
            y: origin.1,
            origin_x: origin.0,
            row_h: 0.0,
            col: 0,
        });
        let pos = (cursor.x, cursor.y);
        cursor.row_h = cursor.row_h.max(h);
        match self.mode {
            LayoutMode::Row => {
                cursor.x += w + self.gap;
            }
            LayoutMode::Col => {
                cursor.y += h + self.gap;
            }
            LayoutMode::Grid => {
                cursor.x += w + self.gap;
                cursor.col += 1;
                if cursor.col >= self.cols {
                    cursor.col = 0;
                    cursor.x = cursor.origin_x;
                    cursor.y += cursor.row_h + self.gap;
                    cursor.row_h = 0.0;
                }
            }
        }
        pos
    }

    #[allow(clippy::too_many_arguments)]
    fn add_frame(
        &mut self,
        id_hint: Option<&str>,
        name_hint: Option<&str>,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        stroke: Option<&str>,
        fill: Option<&str>,
        layer: Option<&str>,
    ) -> usize {
        let id = self.alloc_id(id_hint.or(name_hint), "frame");
        let mut el = Element::base("frame", &id, x, y, w.max(20.0), h.max(20.0));
        el.stroke_color = color_or(stroke, DEFAULT_STROKE);
        el.background_color = color_or(fill, "transparent");
        el.name = Some(
            name_hint
                .map(|s| s.to_string())
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| id.clone()),
        );
        if let Some(layer) = layer {
            el.layer_name = Some(layer.to_string());
        }
        self.push(el)
    }

    fn add_frame_from_item(&mut self, item: &ItemSpec) -> Result<usize, String> {
        let (mut w, mut h) = (1200.0, 900.0);
        if let Some(size) = item.size {
            let v = size.value();
            w = v.0;
            h = v.1;
        }
        if let Some(v) = item.w {
            w = v;
        }
        if let Some(v) = item.h {
            h = v;
        }
        let (x, y) = if let Some(pos) = item.at {
            pos.value()
        } else {
            (item.x.unwrap_or(0.0), item.y.unwrap_or(0.0))
        };
        Ok(self.add_frame(
            item.id.as_deref(),
            item.name.as_deref(),
            x,
            y,
            w,
            h,
            item.stroke.as_deref(),
            item.fill.as_deref(),
            item.layer.as_deref(),
        ))
    }

    fn add_frame_from_spec(&mut self, frame: &FrameSpec) -> Result<usize, String> {
        ensure_no_unknown(&frame.extra, "frame")?;
        let (mut w, mut h) = (1200.0, 900.0);
        if let Some(size) = frame.size {
            let v = size.value();
            w = v.0;
            h = v.1;
        }
        if let Some(v) = frame.w {
            w = v;
        }
        if let Some(v) = frame.h {
            h = v;
        }
        let (x, y) = if let Some(pos) = frame.at {
            pos.value()
        } else {
            (frame.x.unwrap_or(0.0), frame.y.unwrap_or(0.0))
        };
        Ok(self.add_frame(
            frame.id.as_deref(),
            frame.name.as_deref(),
            x,
            y,
            w,
            h,
            frame.stroke.as_deref(),
            frame.fill.as_deref(),
            frame.layer.as_deref(),
        ))
    }

    fn apply_style(&self, el: &mut Element, item: &ItemSpec, kind: &str) {
        el.stroke_color = color_or(
            item.stroke.as_deref().or(item.color.as_deref()),
            DEFAULT_STROKE,
        );
        el.background_color = color_or(item.fill.as_deref(), "transparent");
        el.fill_style = item
            .fill_style
            .clone()
            .unwrap_or_else(|| "solid".to_string());
        el.stroke_width = item.sw.unwrap_or(2.0).max(0.5);
        el.stroke_style = item.dash.clone().unwrap_or_else(|| "solid".to_string());
        el.roughness = item.rough.unwrap_or(1.0);
        el.opacity = item.opacity.unwrap_or(100.0).clamp(0.0, 100.0);
        if item.round.unwrap_or(false) {
            el.roundness = match kind {
                "rectangle" => json!({"type": 3}),
                "diamond" | "line" | "arrow" => json!({"type": 2}),
                _ => Value::Null,
            };
        }
    }

    fn apply_meta(&mut self, el: &mut Element, item: &ItemSpec) -> Result<(), String> {
        if let Some(seed) = item.seed {
            el.seed = seed;
        }
        if let Some(groups) = &item.group {
            let scope = self.group_scope(item);
            el.group_ids = self.resolve_groups(groups, &scope);
        }
        match item.frame.as_deref() {
            Some(key) if is_no_frame(key) => {
                el.frame_id = None;
            }
            Some(key) => {
                el.frame_id = Some(self.frame_id(key)?);
            }
            None => {
                if let Some(frame_id) = &self.default_frame {
                    el.frame_id = Some(frame_id.clone());
                } else if let Some(frame_id) = self.containing_frame(el) {
                    el.frame_id = Some(frame_id);
                }
            }
        }
        if let Some(lock) = item.lock {
            el.locked = lock;
        }
        if item.hidden.unwrap_or(false) {
            el.hidden = Some(true);
        }
        if let Some(layer) = &item.layer {
            el.layer_name = if layer.is_empty() {
                None
            } else {
                Some(layer.clone())
            };
        } else if let Some(name) = item.name.as_deref() {
            if !name.is_empty() && name != el.id {
                el.layer_name = Some(name.to_string());
            }
        }
        if let Some(link) = &item.link {
            el.link = if link.is_empty() {
                None
            } else {
                Some(link.clone())
            };
        }
        if let Some(angle) = item.angle {
            el.angle = angle;
        }
        Ok(())
    }

    fn attach_bound_text(
        &mut self,
        container_idx: usize,
        raw: &str,
        font_size: f64,
        font_family: u32,
        color: &str,
    ) -> Result<usize, String> {
        let container = self.elements[container_idx].clone();
        let (kind, w, h) = (container.kind.clone(), container.width, container.height);
        let max_w = bound_text_max_width(&kind, w, font_size);
        let wrapped = wrap_text(raw, max_w, font_size, font_family);
        let (tw, th) = measure_text(&wrapped, font_size, font_family);
        let max_h = bound_text_max_height(&kind, h, th);
        let (cx, cy) = container_coords(&kind, container.x, container.y, w, h);
        let (tx, ty) = (cx + (max_w - tw) / 2.0, cy + (max_h - th) / 2.0);
        let text_id = self.alloc_id(Some(&format!("{}-text", container.id)), "t");
        let mut text =
            Element::new_text(&text_id, tx, ty, tw, th, &wrapped, font_size, font_family);
        text.stroke_color = color.to_string();
        text.text_align = Some("center".to_string());
        text.vertical_align = Some("middle".to_string());
        text.container_id = Some(container.id.clone());
        text.original_text = Some(raw.to_string());
        let idx = self.insert_at(container_idx + 1, text);
        self.elements[container_idx].bound_elements = Some(vec![BoundElement {
            id: text_id,
            kind: "text".to_string(),
        }]);
        Ok(idx)
    }

    fn attach_arrow_label(
        &mut self,
        arrow_idx: usize,
        raw: &str,
        font_size: f64,
        font_family: u32,
        color: &str,
    ) -> Result<usize, String> {
        let arrow = self.elements[arrow_idx].clone();
        let mid = linear_midpoint(&arrow);
        let max_w = bound_text_max_width(&arrow.kind, arrow.width, font_size);
        let wrapped = wrap_text(raw, max_w, font_size, font_family);
        let (tw, th) = measure_text(&wrapped, font_size, font_family);
        let (tx, ty) = (mid.0 - tw / 2.0, mid.1 - th / 2.0);
        let text_id = self.alloc_id(Some(&format!("{}-label", arrow.id)), "t");
        let mut text =
            Element::new_text(&text_id, tx, ty, tw, th, &wrapped, font_size, font_family);
        text.stroke_color = color.to_string();
        text.text_align = Some("center".to_string());
        text.vertical_align = Some("middle".to_string());
        text.container_id = Some(arrow.id.clone());
        text.original_text = Some(raw.to_string());
        let idx = self.insert_at(arrow_idx + 1, text);
        self.elements[arrow_idx].bound_elements = Some(vec![BoundElement {
            id: text_id,
            kind: "text".to_string(),
        }]);
        Ok(idx)
    }

    fn add_shape(&mut self, item: &ItemSpec, kind: &str) -> Result<usize, String> {
        let id_hint = item.id.as_deref().or(item.name.as_deref());
        let font_family = resolve_font(item.font.as_ref())?;
        let font_size = item.fs.unwrap_or(DEFAULT_FONT_SIZE);
        let raw_text = item.text.clone().filter(|s| !s.is_empty());
        let text_color = color_or(item.text_color.as_deref(), DEFAULT_STROKE);

        let mut w = item.w;
        let mut h = item.h;
        if let Some(size) = item.size {
            let v = size.value();
            w = w.or(Some(v.0));
            h = h.or(Some(v.1));
        }

        if kind == "text" {
            let raw = raw_text.ok_or_else(|| "text 类型元素需要 text 字段".to_string())?;
            let (tw, th, final_text, auto_resize) = if let Some(max_w) = w {
                let wrapped = wrap_text(&raw, max_w, font_size, font_family);
                let (ww, hh) = measure_text(&wrapped, font_size, font_family);
                (ww, hh, wrapped, false)
            } else {
                let (ww, hh) = measure_text(&raw, font_size, font_family);
                (ww, hh, normalize_text(&raw), true)
            };
            let height = h.unwrap_or(th);
            let (x, y) = self.position_for(item, tw, height)?;
            let id = self.alloc_id(id_hint, "t");
            let mut el =
                Element::new_text(&id, x, y, tw, height, &final_text, font_size, font_family);
            el.stroke_color = text_color;
            el.auto_resize = Some(auto_resize);
            if let Some(align) = &item.align {
                el.text_align = Some(align.clone());
            }
            if let Some(valign) = &item.valign {
                el.vertical_align = Some(valign.clone());
            }
            self.apply_meta(&mut el, item)?;
            return Ok(self.push(el));
        }

        if (w.is_none() || h.is_none()) && raw_text.is_some() {
            let (tw, th) = measure_text(raw_text.as_deref().unwrap(), font_size, font_family);
            let (aw, ah) = auto_shape_size(kind, tw, th);
            w = w.or(Some(aw));
            h = h.or(Some(ah));
        }
        let default = default_size(kind);
        let w = round_up_10(w.unwrap_or(default.0)).max(20.0);
        let h = round_up_10(h.unwrap_or(default.1)).max(20.0);
        let (x, y) = self.position_for(item, w, h)?;
        let id = self.alloc_id(id_hint, "el");
        let mut el = Element::base(kind, &id, x, y, w, h);
        self.apply_style(&mut el, item, kind);
        self.apply_meta(&mut el, item)?;
        let idx = self.push(el);

        if let Some(text) = raw_text {
            if matches!(kind, "rectangle" | "diamond" | "ellipse") {
                let color = item
                    .text_color
                    .as_deref()
                    .map(normalize_color)
                    .unwrap_or_else(|| DEFAULT_STROKE.to_string());
                self.attach_bound_text(idx, &text, font_size, font_family, &color)?;
            }
        }
        Ok(idx)
    }

    fn add_linear_node(&mut self, item: &ItemSpec, kind: &str) -> Result<usize, String> {
        let raw_points = item
            .points
            .as_ref()
            .ok_or_else(|| "线性元素需要 points".to_string())?;
        if raw_points.len() < 2 {
            return Err("points 至少需要两个点".to_string());
        }
        let pts: Vec<(f64, f64)> = raw_points.iter().map(|p| (p[0], p[1])).collect();
        let id = self.alloc_id(
            item.id.as_deref().or(item.name.as_deref()),
            if kind == "arrow" { "a" } else { "l" },
        );
        let mut el = Element::base(kind, &id, 0.0, 0.0, 0.0, 0.0);
        self.apply_style(&mut el, item, kind);
        self.apply_meta(&mut el, item)?;
        if kind == "line" {
            el.polygon = Some(false);
        } else {
            el.elbowed = Some(false);
        }
        let (start_head, end_head) = parse_heads(item.heads.as_deref(), kind);
        el.start_arrowhead = start_head.map(str::to_string);
        el.end_arrowhead = end_head.map(str::to_string);
        set_points(&mut el, &pts);
        let idx = self.push(el);
        if let Some(text) = item.text.as_deref().filter(|s| !s.is_empty()) {
            let fs = item.fs.unwrap_or(DEFAULT_FONT_SIZE);
            let family = resolve_font(item.font.as_ref())?;
            let color = color_or(
                item.text_color.as_deref().or(item.color.as_deref()),
                DEFAULT_STROKE,
            );
            self.attach_arrow_label(idx, text, fs, family, &color)?;
        }
        Ok(idx)
    }

    fn endpoint_center(&self, endpoint: &Endpoint) -> Result<(f64, f64), String> {
        match endpoint {
            Endpoint::Point(p) => Ok((p[0], p[1])),
            Endpoint::Name(name) => {
                let idx = self
                    .elements
                    .iter()
                    .position(|e| {
                        e.id == *name
                            || e.layer_name.as_deref() == Some(name.as_str())
                            || (e.is_frame() && e.name.as_deref() == Some(name.as_str()))
                    })
                    .ok_or_else(|| format!("连线引用了不存在的元素: {}", name))?;
                Ok(self.elements[idx].center())
            }
        }
    }

    fn anchor_for(
        &self,
        endpoint: &Endpoint,
        toward: (f64, f64),
    ) -> Result<((f64, f64), Value), String> {
        match endpoint {
            Endpoint::Point(p) => Ok(((p[0], p[1]), Value::Null)),
            Endpoint::Name(name) => {
                let idx = self
                    .elements
                    .iter()
                    .position(|e| {
                        e.id == *name
                            || e.layer_name.as_deref() == Some(name.as_str())
                            || (e.is_frame() && e.name.as_deref() == Some(name.as_str()))
                    })
                    .ok_or_else(|| format!("连线引用了不存在的元素: {}", name))?;
                let el = &self.elements[idx];
                let anchor = shape_anchor(el, toward);
                let fx = if el.width.abs() > 0.0001 {
                    ((anchor.0 - el.x) / el.width).clamp(0.0, 1.0)
                } else {
                    0.5
                };
                let fy = if el.height.abs() > 0.0001 {
                    ((anchor.1 - el.y) / el.height).clamp(0.0, 1.0)
                } else {
                    0.5
                };
                Ok((
                    anchor,
                    json!({
                        "elementId": el.id,
                        "fixedPoint": [fx, fy],
                        "mode": "inside"
                    }),
                ))
            }
        }
    }

    fn add_edge(&mut self, item: &ItemSpec) -> Result<usize, String> {
        ensure_no_unknown(
            &item.extra,
            &format!("连线 {}", item.display_name().unwrap_or_default()),
        )?;
        let kind = if item.kind.is_some() {
            normalize_kind(item.kind.as_deref())?
        } else {
            "arrow"
        };
        if kind != "arrow" && kind != "line" {
            return Err("带 from/to 的连线只能是 arrow 或 line".to_string());
        }
        let from = item
            .from
            .as_ref()
            .ok_or_else(|| "连线缺少 from".to_string())?;
        let to = item.to.as_ref().ok_or_else(|| "连线缺少 to".to_string())?;
        let from_center = self.endpoint_center(from)?;
        let to_center = self.endpoint_center(to)?;
        let (start, start_binding) = self.anchor_for(from, to_center)?;
        let (end, end_binding) = self.anchor_for(to, from_center)?;

        let mut pts = vec![start];
        if let Some(via) = &item.via {
            pts.extend(via.iter().map(|p| (p[0], p[1])));
        }
        pts.push(end);
        pts.dedup_by(|a, b| (a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01);
        if pts.len() < 2 {
            return Err("连线起止点重合，无法生成箭头".to_string());
        }

        let id = self.alloc_id(
            item.id.as_deref().or(item.name.as_deref()),
            if kind == "arrow" { "a" } else { "l" },
        );
        let mut el = Element::base(kind, &id, 0.0, 0.0, 0.0, 0.0);
        self.apply_style(&mut el, item, kind);
        self.apply_meta(&mut el, item)?;
        if kind == "line" {
            el.polygon = Some(false);
        } else {
            el.elbowed = Some(false);
        }
        el.start_binding = start_binding;
        el.end_binding = end_binding;
        let (start_head, end_head) = parse_heads(item.heads.as_deref(), kind);
        el.start_arrowhead = start_head.map(str::to_string);
        el.end_arrowhead = end_head.map(str::to_string);
        set_points(&mut el, &pts);
        let idx = self.push(el);

        if let Some(text) = item.text.as_deref().filter(|s| !s.is_empty()) {
            let fs = item.fs.unwrap_or(DEFAULT_FONT_SIZE);
            let family = resolve_font(item.font.as_ref())?;
            let color = color_or(
                item.text_color.as_deref().or(item.color.as_deref()),
                DEFAULT_STROKE,
            );
            self.attach_arrow_label(idx, text, fs, family, &color)?;
        }
        Ok(idx)
    }

    fn add_item(&mut self, item: &ItemSpec) -> Result<usize, String> {
        ensure_no_unknown(
            &item.extra,
            &format!("元素 {}", item.display_name().unwrap_or_default()),
        )?;
        let kind = normalize_kind(item.kind.as_deref())?;
        if kind == "frame" {
            return self.add_frame_from_item(item);
        }
        if item.from.is_some() || item.to.is_some() {
            return self.add_edge(item);
        }
        if kind == "arrow" || kind == "line" {
            if item.points.is_some() {
                return self.add_linear_node(item, kind);
            }
            return Err("箭头/直线需要 from/to 或 points".to_string());
        }
        self.add_shape(item, kind)
    }

    fn remove_by_key(&mut self, key: &str) -> Result<usize, String> {
        let idx = self
            .elements
            .iter()
            .position(|e| e.id == key || e.layer_name.as_deref() == Some(key))
            .ok_or_else(|| format!("未找到要删除的元素: {}", key))?;
        let target = self.elements[idx].clone();
        let mut remove_ids: HashSet<String> = HashSet::new();
        remove_ids.insert(target.id.clone());
        if let Some(text_id) = target.bound_text_id() {
            remove_ids.insert(text_id.to_string());
        }
        let before = self.elements.len();
        self.elements.retain(|e| !remove_ids.contains(&e.id));
        Ok(before - self.elements.len())
    }

    fn update_style(&mut self, idx: usize, item: &ItemSpec) -> bool {
        let mut changed = false;
        {
            let el = &mut self.elements[idx];
            if let Some(v) = &item.stroke {
                el.stroke_color = normalize_color(v);
                changed = true;
            } else if let Some(v) = &item.color {
                el.stroke_color = normalize_color(v);
                changed = true;
            }
            if let Some(v) = &item.fill {
                el.background_color = normalize_color(v);
                changed = true;
            }
            if let Some(v) = &item.fill_style {
                el.fill_style = v.clone();
                changed = true;
            }
            if let Some(v) = item.sw {
                el.stroke_width = v.max(0.5);
                changed = true;
            }
            if let Some(v) = &item.dash {
                el.stroke_style = v.clone();
                changed = true;
            }
            if let Some(v) = item.rough {
                el.roughness = v;
                changed = true;
            }
            if let Some(v) = item.opacity {
                el.opacity = v.clamp(0.0, 100.0);
                changed = true;
            }
            if let Some(v) = item.angle {
                el.angle = v;
                changed = true;
            }
            if let Some(round) = item.round {
                el.roundness = if !round {
                    Value::Null
                } else {
                    match el.kind.as_str() {
                        "rectangle" => json!({"type": 3}),
                        "diamond" | "line" | "arrow" => json!({"type": 2}),
                        _ => Value::Null,
                    }
                };
                changed = true;
            }
        }
        changed
    }

    fn update_meta(&mut self, idx: usize, item: &ItemSpec) -> Result<bool, String> {
        let mut changed = false;
        if let Some(groups) = &item.group {
            let scope = match item.frame.as_deref() {
                Some(key) if !is_no_frame(key) => key.to_string(),
                Some(_) => String::new(),
                None => self.elements[idx]
                    .frame_id
                    .clone()
                    .or_else(|| self.default_frame.clone())
                    .unwrap_or_default(),
            };
            let ids = self.resolve_groups(groups, &scope);
            self.elements[idx].group_ids = ids;
            changed = true;
        }
        if let Some(frame_key) = &item.frame {
            if is_no_frame(frame_key) {
                self.elements[idx].frame_id = None;
            } else {
                let fid = self.frame_id(frame_key)?;
                self.elements[idx].frame_id = Some(fid);
            }
            changed = true;
        }
        if let Some(lock) = item.lock {
            self.elements[idx].locked = lock;
            changed = true;
        }
        if let Some(hidden) = item.hidden {
            self.elements[idx].hidden = if hidden { Some(true) } else { None };
            changed = true;
        }
        if let Some(layer) = &item.layer {
            self.elements[idx].layer_name = if layer.is_empty() {
                None
            } else {
                Some(layer.clone())
            };
            changed = true;
        }
        if let Some(name) = &item.name {
            if self.elements[idx].is_frame() {
                self.elements[idx].name = Some(name.clone());
            } else {
                self.elements[idx].layer_name = Some(name.clone());
            }
            changed = true;
        }
        if let Some(link) = &item.link {
            self.elements[idx].link = if link.is_empty() {
                None
            } else {
                Some(link.clone())
            };
            changed = true;
        }
        Ok(changed)
    }

    fn update_text(&mut self, idx: usize, item: &ItemSpec) -> Result<bool, String> {
        let mut changed = false;
        let kind = self.elements[idx].kind.clone();

        if kind == "frame" {
            if let Some(text) = &item.text {
                self.elements[idx].name = Some(text.clone());
                changed = true;
            }
            return Ok(changed);
        }

        let font_family = resolve_font(item.font.as_ref())?;
        let font_size = item.fs.unwrap_or(DEFAULT_FONT_SIZE);
        let text_color = item
            .text_color
            .as_deref()
            .map(normalize_color)
            .unwrap_or_else(|| DEFAULT_STROKE.to_string());

        if self.elements[idx].is_text() {
            let existing_fs = self.elements[idx].font_size.unwrap_or(DEFAULT_FONT_SIZE);
            let existing_ff = self.elements[idx]
                .font_family
                .unwrap_or(DEFAULT_FONT_FAMILY);
            let existing_auto = self.elements[idx].auto_resize.unwrap_or(true);
            let existing_width = self.elements[idx].width;
            let effective_fs = item.fs.unwrap_or(existing_fs);
            let effective_ff = if item.font.is_some() {
                resolve_font(item.font.as_ref())?
            } else {
                existing_ff
            };
            // 未显式给 w 时，保留原有的固定宽度模式，避免修改文字后突然自动拉宽。
            let fixed_width = item.w.or(if existing_auto {
                None
            } else {
                Some(existing_width)
            });

            if let Some(raw) = &item.text {
                let (w, h, final_text, auto) = if let Some(max_w) = fixed_width {
                    let wrapped = wrap_text(raw, max_w, effective_fs, effective_ff);
                    let (_, hh) = measure_text(&wrapped, effective_fs, effective_ff);
                    (max_w, hh, wrapped, false)
                } else {
                    let (ww, hh) = measure_text(raw, effective_fs, effective_ff);
                    (ww, hh, normalize_text(raw), true)
                };
                let el = &mut self.elements[idx];
                el.text = Some(final_text);
                el.original_text = Some(raw.clone());
                el.width = w;
                el.height = item.h.unwrap_or(h);
                el.font_size = Some(effective_fs);
                el.font_family = Some(effective_ff);
                el.line_height = Some(line_height(effective_ff));
                el.auto_resize = Some(auto);
                if item.text_color.is_some() || item.color.is_some() {
                    el.stroke_color = item
                        .text_color
                        .as_deref()
                        .or(item.color.as_deref())
                        .map(normalize_color)
                        .unwrap_or_else(|| el.stroke_color.clone());
                }
                if let Some(align) = &item.align {
                    el.text_align = Some(align.clone());
                }
                if let Some(valign) = &item.valign {
                    el.vertical_align = Some(valign.clone());
                }
                changed = true;
            } else if item.fs.is_some() || item.font.is_some() || item.w.is_some() {
                let el = &mut self.elements[idx];
                let original = el
                    .original_text
                    .clone()
                    .or_else(|| el.text.clone())
                    .unwrap_or_default();
                let (final_text, auto) = if let Some(max_w) = fixed_width {
                    (
                        wrap_text(&original, max_w, effective_fs, effective_ff),
                        false,
                    )
                } else {
                    (normalize_text(&original), true)
                };
                let (tw, th) = measure_text(&final_text, effective_fs, effective_ff);
                el.text = Some(final_text);
                el.original_text = Some(original);
                el.width = fixed_width.unwrap_or(tw);
                el.height = item.h.unwrap_or(th);
                el.font_size = Some(effective_fs);
                el.font_family = Some(effective_ff);
                el.line_height = Some(line_height(effective_ff));
                el.auto_resize = Some(auto);
                changed = true;
            }
            return Ok(changed);
        }

        let bound_idx = self
            .elements
            .iter()
            .position(|e| e.container_id.as_deref() == Some(self.elements[idx].id.as_str()));

        if self.elements[idx].is_linear() {
            if let Some(raw) = &item.text {
                if raw.is_empty() {
                    if let Some(bi) = bound_idx {
                        self.elements.remove(bi);
                    }
                    self.elements[idx].bound_elements = Some(Vec::new());
                    changed = true;
                } else if let Some(bi) = bound_idx {
                    let el = &mut self.elements[bi];
                    el.original_text = Some(raw.clone());
                    el.font_size = Some(item.fs.unwrap_or(el.font_size.unwrap_or(font_size)));
                    el.font_family = Some(el.font_family.unwrap_or(font_family));
                    el.line_height = Some(line_height(el.font_family.unwrap_or(font_family)));
                    if item.text_color.is_some() || item.color.is_some() {
                        el.stroke_color = item
                            .text_color
                            .as_deref()
                            .or(item.color.as_deref())
                            .map(normalize_color)
                            .unwrap_or_else(|| el.stroke_color.clone());
                    }
                    changed = true;
                } else {
                    self.attach_arrow_label(idx, raw, font_size, font_family, &text_color)?;
                    changed = true;
                }
            } else if let Some(bi) = bound_idx {
                if item.fs.is_some() || item.font.is_some() || item.text_color.is_some() {
                    let el = &mut self.elements[bi];
                    if let Some(fs) = item.fs {
                        el.font_size = Some(fs);
                    }
                    if item.font.is_some() {
                        el.font_family = Some(font_family);
                    }
                    if let Some(color) = &item.text_color {
                        el.stroke_color = normalize_color(color);
                    }
                    changed = true;
                }
            }
            return Ok(changed);
        }

        // 形状内文字
        if let Some(raw) = &item.text {
            if raw.is_empty() {
                if let Some(bi) = bound_idx {
                    self.elements.remove(bi);
                    changed = true;
                }
                self.elements[idx].bound_elements = Some(
                    self.elements[idx]
                        .bound_elements
                        .clone()
                        .unwrap_or_default()
                        .into_iter()
                        .filter(|b| b.kind != "text")
                        .collect(),
                );
            } else if let Some(bi) = bound_idx {
                let el = &mut self.elements[bi];
                el.original_text = Some(raw.clone());
                el.font_size = Some(item.fs.unwrap_or(el.font_size.unwrap_or(font_size)));
                el.font_family = Some(el.font_family.unwrap_or(font_family));
                el.line_height = Some(line_height(el.font_family.unwrap_or(font_family)));
                if item.text_color.is_some() || item.color.is_some() {
                    el.stroke_color = item
                        .text_color
                        .as_deref()
                        .or(item.color.as_deref())
                        .map(normalize_color)
                        .unwrap_or_else(|| el.stroke_color.clone());
                }
                changed = true;
            } else {
                let color = item
                    .text_color
                    .as_deref()
                    .map(normalize_color)
                    .unwrap_or_else(|| DEFAULT_STROKE.to_string());
                self.attach_bound_text(idx, raw, font_size, font_family, &color)?;
                changed = true;
            }
        } else if let Some(bi) = bound_idx {
            if item.fs.is_some() || item.font.is_some() || item.text_color.is_some() {
                let el = &mut self.elements[bi];
                if let Some(fs) = item.fs {
                    el.font_size = Some(fs);
                }
                if item.font.is_some() {
                    el.font_family = Some(font_family);
                }
                if let Some(color) = &item.text_color {
                    el.stroke_color = normalize_color(color);
                }
                changed = true;
            }
        }
        Ok(changed)
    }

    fn update_item(&mut self, key: &str, item: &ItemSpec) -> Result<bool, String> {
        ensure_no_unknown(&item.extra, &format!("更新 {}", key))?;
        let idx = self
            .elements
            .iter()
            .position(|e| {
                e.id == key
                    || e.layer_name.as_deref() == Some(key)
                    || (e.is_frame() && e.name.as_deref() == Some(key))
            })
            .ok_or_else(|| format!("未找到元素: {}", key))?;

        let mut changed = false;
        if let Some(pos) = item.at {
            let (x, y) = pos.value();
            let el = &mut self.elements[idx];
            if el.x != x || el.y != y {
                el.x = x;
                el.y = y;
                changed = true;
            }
        }
        if let Some(x) = item.x {
            if self.elements[idx].x != x {
                self.elements[idx].x = x;
                changed = true;
            }
        }
        if let Some(y) = item.y {
            if self.elements[idx].y != y {
                self.elements[idx].y = y;
                changed = true;
            }
        }
        if let Some(size) = item.size {
            let (w, h) = size.value();
            let el = &mut self.elements[idx];
            if el.width.max(1.0) != w.max(1.0) || el.height.max(1.0) != h.max(1.0) {
                el.width = w;
                el.height = h;
                changed = true;
            }
        }
        if let Some(w) = item.w {
            if self.elements[idx].width != w {
                self.elements[idx].width = w;
                changed = true;
            }
        }
        if let Some(h) = item.h {
            if self.elements[idx].height != h {
                self.elements[idx].height = h;
                changed = true;
            }
        }

        changed |= self.update_style(idx, item);
        changed |= self.update_meta(idx, item)?;
        changed |= self.update_text(idx, item)?;

        if changed {
            let id = self.elements[idx].id.clone();
            self.dirty.insert(id);
            self.elements[idx].touch();
        }
        Ok(changed)
    }

    fn finish(mut self, mut base: SceneFile) -> SceneFile {
        let elements = std::mem::take(&mut self.elements);
        let dirty = std::mem::take(&mut self.dirty);
        let (mut frames, others): (Vec<Element>, Vec<Element>) =
            elements.into_iter().partition(|e| e.is_frame());
        frames.extend(others);
        let mut elements = order_with_bound_text(frames);
        for (i, el) in elements.iter_mut().enumerate() {
            el.index = Some(seq_index(i));
        }
        rebuild_bindings(&mut elements);
        relayout_bound_arrows(&mut elements, &dirty);
        sync_bound_text_positions(&mut elements, &dirty);
        sync_bound_flags(&mut elements);
        base.elements = elements;
        let mut names = base.group_names();
        for (k, v) in &self.group_names {
            names.insert(k.clone(), v.clone());
        }
        base.set_group_names(&names);
        base.normalize();
        base
    }
}

pub fn compile_scene(spec: &SceneSpec) -> Result<(SceneFile, Vec<String>), String> {
    ensure_no_unknown(&spec.extra, "场景")?;
    let mut compiler = Compiler::new_for_spec(spec)?;

    if let Some(frame) = &spec.frame {
        let idx = compiler.add_frame_from_spec(frame)?;
        let frame_id = compiler.elements[idx].id.clone();
        compiler.default_frame = Some(frame_id);
        if spec.layout.is_none() {
            let f = &compiler.elements[idx];
            compiler.origin = (f.x + 20.0, f.y + 50.0);
        }
    }

    for item in &spec.nodes {
        if normalize_kind(item.kind.as_deref())? == "frame" {
            compiler.add_item(item)?;
        }
    }
    for item in &spec.nodes {
        if normalize_kind(item.kind.as_deref())? == "frame" {
            continue;
        }
        compiler.add_item(item)?;
    }
    for edge in &spec.edges {
        compiler.add_edge(edge)?;
    }

    let base = SceneFile {
        app_state: json!({
            "gridSize": spec.grid.unwrap_or(20.0),
            "gridStep": 5,
            "viewBackgroundColor": color_or(spec.background.as_deref(), "#ffffff"),
            "groupNames": {},
            "collapsedLayerGroups": {}
        }),
        ..Default::default()
    };
    let warnings = compiler.warnings.clone();
    Ok((compiler.finish(base), warnings))
}

pub fn apply_patch(scene: &mut SceneFile, patch: &ScenePatch) -> Result<PatchReport, String> {
    ensure_no_unknown(&patch.extra, "patch")?;
    let mut compiler = Compiler::from_scene(scene);

    for key in &patch.remove {
        let count = compiler.remove_by_key(key)?;
        compiler.removed += count;
    }
    for (key, item) in &patch.update {
        if compiler.update_item(key, item)? {
            compiler.updated += 1;
        }
    }
    for item in &patch.add {
        compiler.add_item(item)?;
        compiler.added += 1;
    }
    for edge in &patch.edges {
        compiler.add_edge(edge)?;
        compiler.added += 1;
    }

    let warnings = compiler.warnings.clone();
    let (added, updated, removed) = (compiler.added, compiler.updated, compiler.removed);
    let base = scene.clone();
    let next = compiler.finish(base);
    *scene = next;
    Ok(PatchReport {
        added,
        updated,
        removed,
        warnings,
    })
}

fn is_no_frame(key: &str) -> bool {
    matches!(
        key.trim().to_ascii_lowercase().as_str(),
        "" | "none" | "-" | "off" | "no-frame"
    )
}

fn normalize_kind(raw: Option<&str>) -> Result<&'static str, String> {
    let value = raw.unwrap_or("rectangle").trim().to_ascii_lowercase();
    Ok(match value.as_str() {
        "rect" | "rectangle" | "box" | "room" => "rectangle",
        "diamond" | "rhombus" | "decision" => "diamond",
        "ellipse" | "circle" | "oval" => "ellipse",
        "text" | "label" | "note" => "text",
        "arrow" | "link" | "connection" => "arrow",
        "line" | "polyline" | "path" => "line",
        "frame" | "area" | "zone" => "frame",
        other => return Err(format!("不支持的元素类型: {}", other)),
    })
}

fn resolve_font(font: Option<&FontSpec>) -> Result<u32, String> {
    match font {
        None => Ok(DEFAULT_FONT_FAMILY),
        Some(FontSpec::Number(n)) => Ok(*n),
        Some(FontSpec::Name(name)) => match name.trim().to_ascii_lowercase().as_str() {
            "excalifont" | "excali" | "hand" | "handwritten" => Ok(5),
            "helvetica" | "sans" | "sans-serif" => Ok(2),
            "virgil" => Ok(1),
            "cascadia" | "mono" | "monospace" => Ok(3),
            "nunito" => Ok(6),
            "lilita" | "lilita one" => Ok(7),
            "comic" | "comic shanns" => Ok(8),
            other => Err(format!(
                "未知字体: {}（可用 excalifont/helvetica/virgil/cascadia/nunito）",
                other
            )),
        },
    }
}

fn parse_heads(heads: Option<&str>, kind: &str) -> (Option<&'static str>, Option<&'static str>) {
    match heads.map(|s| s.to_ascii_lowercase()) {
        Some(v) if v == "both" || v == "all" => (Some("arrow"), Some("arrow")),
        Some(v) if v == "start" => (Some("arrow"), None),
        Some(v) if v == "none" || v == "no" => (None, None),
        Some(v) if v == "end" || v == "arrow" => (None, Some("arrow")),
        _ => {
            if kind == "arrow" {
                (None, Some("arrow"))
            } else {
                (None, None)
            }
        }
    }
}

fn default_size(kind: &str) -> (f64, f64) {
    match kind {
        "diamond" => (160.0, 120.0),
        "ellipse" => (160.0, 120.0),
        _ => (160.0, 100.0),
    }
}

fn round_up_10(v: f64) -> f64 {
    ((v / 10.0).ceil() * 10.0).max(20.0)
}

fn auto_shape_size(kind: &str, text_width: f64, text_height: f64) -> (f64, f64) {
    match kind {
        "ellipse" => (
            round_up_10((text_width + 10.0) * 1.42),
            round_up_10((text_height + 10.0) * 1.42),
        ),
        "diamond" => (
            round_up_10((text_width + 10.0) * 2.0),
            round_up_10((text_height + 10.0) * 2.0),
        ),
        _ => (
            round_up_10(text_width + 20.0),
            round_up_10(text_height + 20.0),
        ),
    }
}

fn shape_anchor(el: &Element, toward: (f64, f64)) -> (f64, f64) {
    let (cx, cy) = el.center();
    let dx = toward.0 - cx;
    let dy = toward.1 - cy;
    if dx.abs() < 0.0001 && dy.abs() < 0.0001 {
        return (el.x + el.width, el.y + el.height / 2.0);
    }
    let a = (el.width / 2.0).abs().max(0.0001);
    let b = (el.height / 2.0).abs().max(0.0001);
    let t = match el.kind.as_str() {
        "ellipse" => 1.0 / ((dx / a).powi(2) + (dy / b).powi(2)).sqrt(),
        "diamond" => 1.0 / ((dx.abs() / a) + (dy.abs() / b)),
        _ => {
            let tx = if dx.abs() > 0.0001 {
                a / dx.abs()
            } else {
                f64::INFINITY
            };
            let ty = if dy.abs() > 0.0001 {
                b / dy.abs()
            } else {
                f64::INFINITY
            };
            tx.min(ty)
        }
    };
    (cx + dx * t, cy + dy * t)
}

fn set_points(el: &mut Element, points: &[(f64, f64)]) {
    let min_x = points.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
    let min_y = points.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
    let max_x = points.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max);
    let max_y = points.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max);
    el.x = min_x;
    el.y = min_y;
    el.width = (max_x - min_x).max(0.0);
    el.height = (max_y - min_y).max(0.0);
    el.points = Some(points.iter().map(|p| [p.0 - min_x, p.1 - min_y]).collect());
}

fn linear_midpoint(el: &Element) -> (f64, f64) {
    let points = match &el.points {
        Some(points) if points.len() >= 2 => points,
        _ => return el.center(),
    };
    let global = |p: &[f64; 2]| (el.x + p[0], el.y + p[1]);
    if points.len() % 2 == 1 {
        global(&points[points.len() / 2])
    } else {
        let i = points.len() / 2 - 1;
        let a = global(&points[i]);
        let b = global(&points[i + 1]);
        ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0)
    }
}

fn order_with_bound_text(elements: Vec<Element>) -> Vec<Element> {
    let id_to_idx: HashMap<String, usize> = elements
        .iter()
        .enumerate()
        .map(|(i, e)| (e.id.clone(), i))
        .collect();
    let mut taken = vec![false; elements.len()];
    let mut out = Vec::with_capacity(elements.len());
    for i in 0..elements.len() {
        if taken[i] {
            continue;
        }
        taken[i] = true;
        let text_ids: Vec<String> = elements[i]
            .bound_elements
            .as_ref()
            .map(|list| {
                list.iter()
                    .filter(|b| b.kind == "text")
                    .map(|b| b.id.clone())
                    .collect()
            })
            .unwrap_or_default();
        out.push(elements[i].clone());
        for tid in text_ids {
            if let Some(&ti) = id_to_idx.get(&tid) {
                if !taken[ti] {
                    taken[ti] = true;
                    out.push(elements[ti].clone());
                }
            }
        }
    }
    out
}

pub fn rebuild_bindings(elements: &mut [Element]) {
    let ids: HashSet<String> = elements.iter().map(|e| e.id.clone()).collect();
    let frame_ids: HashSet<String> = elements
        .iter()
        .filter(|e| e.is_frame())
        .map(|e| e.id.clone())
        .collect();

    for el in elements.iter_mut() {
        if let Some(cid) = el.container_id.clone() {
            if !ids.contains(&cid) {
                el.container_id = None;
            }
        }
        if let Some(fid) = el.frame_id.clone() {
            if !frame_ids.contains(&fid) {
                el.frame_id = None;
            }
        }
        if el.is_linear() {
            for binding in [&mut el.start_binding, &mut el.end_binding] {
                if binding.is_null() {
                    continue;
                }
                match serde_json::from_value::<FixedPointBinding>(binding.clone()) {
                    Ok(parsed) if ids.contains(&parsed.element_id) => {}
                    _ => *binding = Value::Null,
                }
            }
        }
    }

    let mut map: HashMap<String, Vec<BoundElement>> = HashMap::new();
    for el in elements.iter() {
        if let Some(cid) = &el.container_id {
            map.entry(cid.clone()).or_default().push(BoundElement {
                id: el.id.clone(),
                kind: "text".to_string(),
            });
        }
    }
    for el in elements.iter() {
        if !el.is_linear() {
            continue;
        }
        for binding in [&el.start_binding, &el.end_binding] {
            if let Ok(parsed) = serde_json::from_value::<FixedPointBinding>(binding.clone()) {
                let list = map.entry(parsed.element_id).or_default();
                if !list.iter().any(|b| b.kind == "arrow" && b.id == el.id) {
                    list.push(BoundElement {
                        id: el.id.clone(),
                        kind: "arrow".to_string(),
                    });
                }
            }
        }
    }
    for el in elements.iter_mut() {
        let mut list = map.remove(&el.id).unwrap_or_default();
        list.dedup();
        el.bound_elements = Some(list);
    }
}

fn relayout_bound_arrows(elements: &mut [Element], dirty: &HashSet<String>) {
    let id_to_idx: HashMap<String, usize> = elements
        .iter()
        .enumerate()
        .map(|(i, e)| (e.id.clone(), i))
        .collect();
    for i in 0..elements.len() {
        if !elements[i].is_linear() {
            continue;
        }
        let start = serde_json::from_value::<FixedPointBinding>(elements[i].start_binding.clone())
            .ok()
            .and_then(|b| id_to_idx.get(&b.element_id).map(|&si| (b, si)));
        let end = serde_json::from_value::<FixedPointBinding>(elements[i].end_binding.clone())
            .ok()
            .and_then(|b| id_to_idx.get(&b.element_id).map(|&si| (b, si)));
        let arrow_dirty = dirty.contains(&elements[i].id);
        let start_dirty = start
            .as_ref()
            .map(|(b, _)| dirty.contains(&b.element_id))
            .unwrap_or(false);
        let end_dirty = end
            .as_ref()
            .map(|(b, _)| dirty.contains(&b.element_id))
            .unwrap_or(false);
        if !arrow_dirty && !start_dirty && !end_dirty {
            continue;
        }

        let mut points: Vec<(f64, f64)> = match &elements[i].points {
            Some(points) if points.len() >= 2 => points
                .iter()
                .map(|p| (elements[i].x + p[0], elements[i].y + p[1]))
                .collect(),
            _ => continue,
        };
        let mut changed = false;
        if let Some((binding, si)) = start {
            let shape = &elements[si];
            let p = (
                shape.x + binding.fixed_point[0] * shape.width,
                shape.y + binding.fixed_point[1] * shape.height,
            );
            if (points[0].0 - p.0).abs() > 0.01 || (points[0].1 - p.1).abs() > 0.01 {
                points[0] = p;
                changed = true;
            }
        }
        if let Some((binding, si)) = end {
            let shape = &elements[si];
            let p = (
                shape.x + binding.fixed_point[0] * shape.width,
                shape.y + binding.fixed_point[1] * shape.height,
            );
            let last = points.len() - 1;
            if (points[last].0 - p.0).abs() > 0.01 || (points[last].1 - p.1).abs() > 0.01 {
                points[last] = p;
                changed = true;
            }
        }
        if changed {
            set_points(&mut elements[i], &points);
            elements[i].touch();
        }
    }
}

fn sync_bound_text_positions(elements: &mut [Element], dirty: &HashSet<String>) {
    let id_to_idx: HashMap<String, usize> = elements
        .iter()
        .enumerate()
        .map(|(i, e)| (e.id.clone(), i))
        .collect();
    for i in 0..elements.len() {
        let container_id = match &elements[i].container_id {
            Some(id) => id.clone(),
            None => continue,
        };
        if !dirty.contains(&elements[i].id) && !dirty.contains(&container_id) {
            continue;
        }
        let container_idx = match id_to_idx.get(&container_id) {
            Some(&idx) => idx,
            None => continue,
        };
        let container = elements[container_idx].clone();
        let text_el = elements[i].clone();
        let font_size = text_el.font_size.unwrap_or(DEFAULT_FONT_SIZE);
        let font_family = text_el.font_family.unwrap_or(DEFAULT_FONT_FAMILY);
        let original = text_el
            .original_text
            .clone()
            .or_else(|| text_el.text.clone())
            .unwrap_or_default();
        if original.is_empty() {
            continue;
        }
        let max_w = bound_text_max_width(&container.kind, container.width, font_size);
        let wrapped = wrap_text(&original, max_w, font_size, font_family);
        let (tw, th) = measure_text(&wrapped, font_size, font_family);

        let (tx, ty) = if container.is_linear() {
            let mid = linear_midpoint(&container);
            (mid.0 - tw / 2.0, mid.1 - th / 2.0)
        } else {
            let max_h = bound_text_max_height(&container.kind, container.height, th);
            let (cx, cy) = container_coords(
                &container.kind,
                container.x,
                container.y,
                container.width,
                container.height,
            );
            let align = text_el
                .text_align
                .clone()
                .unwrap_or_else(|| "center".to_string());
            let valign = text_el
                .vertical_align
                .clone()
                .unwrap_or_else(|| "middle".to_string());
            let x = match align.as_str() {
                "left" => cx,
                "right" => cx + max_w - tw,
                _ => cx + (max_w - tw) / 2.0,
            };
            let y = match valign.as_str() {
                "top" => cy,
                "bottom" => cy + max_h - th,
                _ => cy + (max_h - th) / 2.0,
            };
            (x, y)
        };

        let target = &mut elements[i];
        let mut changed = false;
        if target.text.as_deref() != Some(wrapped.as_str()) {
            target.text = Some(wrapped);
            changed = true;
        }
        if (target.width - tw).abs() > 0.01 {
            target.width = tw;
            changed = true;
        }
        if (target.height - th).abs() > 0.01 {
            target.height = th;
            changed = true;
        }
        if (target.x - tx).abs() > 0.01 {
            target.x = tx;
            changed = true;
        }
        if (target.y - ty).abs() > 0.01 {
            target.y = ty;
            changed = true;
        }
        if target.text_align.is_none() {
            target.text_align = Some("center".to_string());
            changed = true;
        }
        if target.vertical_align.is_none() {
            target.vertical_align = Some("middle".to_string());
            changed = true;
        }
        if changed {
            target.touch();
        }
    }
}

fn sync_bound_flags(elements: &mut [Element]) {
    let id_to_idx: HashMap<String, usize> = elements
        .iter()
        .enumerate()
        .map(|(i, e)| (e.id.clone(), i))
        .collect();
    let mut updates: Vec<(usize, Option<bool>, bool)> = Vec::new();
    for (i, el) in elements.iter().enumerate() {
        if let Some(cid) = &el.container_id {
            if let Some(&ci) = id_to_idx.get(cid) {
                updates.push((i, elements[ci].hidden, elements[ci].locked));
            }
        }
    }
    for (i, hidden, locked) in updates {
        elements[i].hidden = hidden;
        elements[i].locked = locked;
    }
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
    Some((min_x, min_y, max_x, max_y))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_spec() -> SceneSpec {
        serde_json::from_value(json!({
            "frame": {"name": "遗迹一层", "w": 1600, "h": 1000},
            "nodes": [
                {"name": "入口", "type": "rect", "at": [100, 100], "w": 160, "h": 80, "text": "入口", "fill": "blue", "group": "入口区"},
                {"name": "大厅", "type": "ellipse", "at": [400, 100], "w": 240, "h": 180, "text": "大厅", "frame": "遗迹一层"},
                {"name": "宝库", "type": "diamond", "at": [800, 120], "text": "宝库"}
            ],
            "edges": [
                {"name": "门", "from": "入口", "to": "大厅", "text": "木门"},
                {"from": "大厅", "to": "宝库", "heads": "both"}
            ]
        }))
        .unwrap()
    }

    #[test]
    fn compiles_connected_scene() {
        let (scene, warnings) = compile_scene(&sample_spec()).unwrap();
        assert!(warnings.is_empty());
        let entrance = scene.find("入口").unwrap();
        assert_eq!(entrance.kind, "rectangle");
        assert_eq!(entrance.group_ids.len(), 1);
        assert_eq!(entrance.frame_id.as_deref(), Some("遗迹一层"));
        assert!(entrance.bound_text_id().is_some());

        let hall = scene.find("大厅").unwrap();
        assert_eq!(hall.frame_id.as_deref(), Some("遗迹一层"));

        let arrow = scene.find("门").unwrap();
        assert_eq!(arrow.kind, "arrow");
        assert!(arrow.start_binding.is_object());
        assert!(arrow.end_binding.is_object());
        assert!(arrow.bound_text_id().is_some());

        let bound = hall
            .bound_elements
            .as_ref()
            .unwrap()
            .iter()
            .any(|b| b.kind == "arrow" && b.id == "门");
        assert!(bound);

        // 索引严格递增
        let mut prev = String::new();
        for el in &scene.elements {
            let idx = el.index.clone().unwrap();
            assert!(idx > prev, "{} <= {}", idx, prev);
            prev = idx;
        }

        // 绑定文字紧跟容器
        let pos = scene.find_index("入口").unwrap();
        let text_id = scene.elements[pos].bound_text_id().unwrap().to_string();
        assert_eq!(scene.elements[pos + 1].id, text_id);

        // groupNames 写入 appState
        let gid = &entrance.group_ids[0];
        let names = scene.group_names();
        assert_eq!(names.get(gid).map(String::as_str), Some("入口区"));
    }

    #[test]
    fn group_names_are_scoped_by_frame() {
        let spec: SceneSpec = serde_json::from_value(json!({
            "nodes": [
                {"name": "1F", "type": "frame", "at": [0, 0], "w": 800, "h": 600},
                {"name": "2F", "type": "frame", "at": [2000, 0], "w": 800, "h": 600},
                {"name": "A", "type": "rect", "at": [10, 10], "w": 50, "h": 50, "group": "楼梯", "frame": "1F"},
                {"name": "B", "type": "rect", "at": [2010, 10], "w": 50, "h": 50, "group": "楼梯", "frame": "2F"}
            ]
        }))
        .unwrap();
        let (scene, _) = compile_scene(&spec).unwrap();
        let a = scene.find("A").unwrap();
        let b = scene.find("B").unwrap();
        assert_ne!(a.group_ids, b.group_ids);
        let names = scene.group_names();
        assert_eq!(names.get(&a.group_ids[0]).map(String::as_str), Some("楼梯"));
        assert_eq!(names.get(&b.group_ids[0]).map(String::as_str), Some("楼梯"));
    }

    #[test]
    fn group_object_decouples_id_and_display_name() {
        let spec: SceneSpec = serde_json::from_value(json!({
            "nodes": [
                {
                    "name": "A",
                    "type": "rect",
                    "at": [10, 10],
                    "w": 50,
                    "h": 50,
                    "group": [
                        {"name": "厨房", "id": "酒吧-kitchen"},
                        {"name": "酒吧", "id": "酒吧"}
                    ]
                }
            ]
        }))
        .unwrap();
        let (scene, _) = compile_scene(&spec).unwrap();
        let a = scene.find("A").unwrap();
        assert_eq!(
            a.group_ids,
            vec!["group-酒吧-kitchen".to_string(), "group-酒吧".to_string()]
        );
        let names = scene.group_names();
        assert_eq!(
            names.get("group-酒吧-kitchen").map(String::as_str),
            Some("厨房")
        );
        assert_eq!(names.get("group-酒吧").map(String::as_str), Some("酒吧"));
    }

    #[test]
    fn patch_keeps_unrelated_bound_text_untouched() {
        let (mut scene, _) = compile_scene(&sample_spec()).unwrap();
        let hall_idx = scene.find_index("大厅").unwrap();
        let text_id = scene.elements[hall_idx]
            .bound_text_id()
            .unwrap()
            .to_string();
        let text_idx = scene.find_index(&text_id).unwrap();
        scene.elements[text_idx].x = 12345.0;
        scene.elements[text_idx].width = 999.0;

        let patch: ScenePatch =
            serde_json::from_value(json!({"update": {"入口": {"fill": "yellow"}}})).unwrap();
        apply_patch(&mut scene, &patch).unwrap();

        let text_idx = scene.find_index(&text_id).unwrap();
        assert_eq!(scene.elements[text_idx].x, 12345.0);
        assert_eq!(scene.elements[text_idx].width, 999.0);
    }

    #[test]
    fn patch_add_remove_update() {
        let (mut scene, _) = compile_scene(&sample_spec()).unwrap();
        let patch: ScenePatch = serde_json::from_value(json!({
            "remove": ["宝库"],
            "update": {"大厅": {"text": "中央大厅", "fill": "yellow"}},
            "add": [{"name": "密室", "type": "rect", "text": "密室"}],
            "edges": [{"name": "暗门", "from": "大厅", "to": "密室", "text": "暗门"}]
        }))
        .unwrap();
        let report = apply_patch(&mut scene, &patch).unwrap();
        assert_eq!(report.removed, 2); // 宝库 + 其绑定文字
        assert_eq!(report.added, 2); // 密室 + 连线
        let hall_text_id = scene
            .find("大厅")
            .unwrap()
            .bound_text_id()
            .unwrap()
            .to_string();
        let hall_text = scene.find(&hall_text_id).unwrap();
        assert_eq!(hall_text.original_text.as_deref(), Some("中央大厅"));
        assert!(scene.find("密室").is_some());
        assert!(scene.find("暗门").is_some());
        // 被删除箭头的两端绑定应被清理
        let dangling = scene.elements.iter().filter(|e| e.is_linear()).any(|e| {
            let s = serde_json::from_value::<FixedPointBinding>(e.start_binding.clone()).ok();
            let t = serde_json::from_value::<FixedPointBinding>(e.end_binding.clone()).ok();
            s.map(|b| scene.find(&b.element_id).is_none())
                .unwrap_or(false)
                || t.map(|b| scene.find(&b.element_id).is_none())
                    .unwrap_or(false)
        });
        assert!(!dangling);
    }
}
