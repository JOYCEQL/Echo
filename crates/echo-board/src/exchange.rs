use super::*;
use base64::{Engine as _, engine::general_purpose::STANDARD};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PictureData {
    pub mime: String,
    pub encoded: String,
}
impl PictureData {
    pub fn new(mime: &str, bytes: &[u8]) -> Self {
        Self {
            mime: mime.into(),
            encoded: STANDARD.encode(bytes),
        }
    }
    pub fn bytes(&self) -> Result<Vec<u8>, String> {
        STANDARD.decode(&self.encoded).map_err(|e| e.to_string())
    }
    pub fn data_url(&self) -> String {
        format!("data:{};base64,{}", self.mime, self.encoded)
    }
}

// The interchange boundary is Excalidraw's documented scene v2 schema.
// Echo keeps paint order in a vector. External names never become vector indices.
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

#[derive(Deserialize)]
struct Document {
    #[serde(rename = "type")]
    format: String,
    version: u32,
    elements: Vec<Value>,
    #[serde(default)]
    files: HashMap<String, Value>,
}
fn field<'a>(v: &'a Value, key: &str) -> Result<&'a str, String> {
    v[key]
        .as_str()
        .ok_or_else(|| format!("Missing or invalid {key}"))
}
fn number(v: &Value, key: &str) -> Result<f32, String> {
    let n = v[key].as_f64().ok_or_else(|| format!("Invalid {key}"))?;
    if !n.is_finite() || n.abs() > 1e8 {
        return Err(format!("Out of range: {key}"));
    }
    Ok(n as f32)
}
fn rgb(s: &str) -> Result<u32, String> {
    let hex = s
        .strip_prefix('#')
        .filter(|v| v.len() == 6)
        .ok_or_else(|| format!("Unsupported color: {s}"))?;
    u32::from_str_radix(hex, 16).map_err(|e| e.to_string())
}
impl PictureData {
    pub fn validate(&self) -> Result<(), String> {
        if !matches!(
            self.mime.as_str(),
            "image/png" | "image/jpeg" | "image/webp" | "image/gif"
        ) || self.encoded.len() > 48 * 1024 * 1024
        {
            return Err("Unsupported image format or size".into());
        }
        let bytes = self.bytes()?;
        if bytes.is_empty() {
            return Err("Empty image".into());
        }
        Ok(())
    }
}
impl Scene {
    pub fn from_excalidraw(source: &str) -> Result<Self, String> {
        let doc: Document = serde_json::from_str(source).map_err(|e| e.to_string())?;
        if doc.format != "excalidraw" || doc.version != 2 {
            return Err("Expected Excalidraw scene v2".into());
        }
        let mut ids = HashMap::new();
        let mut groups = HashMap::new();
        let mut labels = HashMap::new();
        let mut names = std::collections::HashSet::new();
        let live = doc.elements.iter().filter(|v| v["isDeleted"] != true);
        for v in live.clone() {
            let name = field(v, "id")?;
            if !names.insert(name) {
                return Err(format!("Duplicate element ID: {name}"));
            }
            if v["type"] == "text"
                && let Some(owner) = v["containerId"].as_str()
            {
                if labels.insert(owner, v).is_some() {
                    return Err("Multiple labels on a single shape".into());
                }
            } else {
                ids.insert(name, ids.len() as u64 + 1);
            }
        }
        let key = |id: &str| {
            ids.get(id)
                .copied()
                .ok_or_else(|| format!("Missing shape: {id}"))
        };
        let mut scene = Scene::default();
        let mut media = HashMap::new();
        for v in live {
            let name = field(v, "id")?;
            if !ids.contains_key(name) {
                continue;
            }
            let kind = match field(v, "type")? {
                "rectangle" if v["customData"]["echoKind"] == "sticky" => Sticky,
                "rectangle" => Rectangle,
                "ellipse" => Ellipse,
                "diamond" => Diamond,
                "text" => Text,
                "line" => Line,
                "arrow" => Arrow,
                "freedraw" => Pen,
                "image" => Picture,
                "frame" => Frame,
                "stickynote" => Sticky,
                t => return Err(format!("Unsupported Excalidraw element: {t}")),
            };
            let origin = [number(v, "x")?, number(v, "y")?];
            let size = [number(v, "width")?, number(v, "height")?];
            let mut item = Item::new(kind, origin, add(origin, size));
            item.anchor = Some(key(name)?);
            item.angle = number(v, "angle")?;
            item.width = number(v, "strokeWidth")?;
            if let Some(fill) = v.get("fillStyle") {
                item.style.pattern =
                    serde_json::from_value(fill.clone()).map_err(|e| e.to_string())?;
            }
            if let Some(rough) = v.get("roughness") {
                item.style.rough =
                    serde_json::from_value(rough.clone()).map_err(|e| e.to_string())?;
            }
            if let Some(alpha) = v.get("opacity") {
                item.style.opacity =
                    serde_json::from_value(alpha.clone()).map_err(|e| e.to_string())?;
            }
            if let Some(seed) = v["seed"].as_i64() {
                item.seed = seed as u32;
            }
            item.locked = v["locked"] == true;
            item.style.rounded = !v["roundness"].is_null();
            if matches!(kind, Arrow | Line) {
                item.style.route = if v["elbowed"] == true {
                    Route::Elbow
                } else if item.style.rounded {
                    Route::Curve
                } else {
                    Route::Straight
                };
                if kind == Arrow {
                    for (n, attr) in ["startArrowhead", "endArrowhead"].iter().enumerate() {
                        if let Some(t) = v.get(*attr) {
                            item.style.tips[n] =
                                serde_json::from_value(t.clone()).map_err(|e| e.to_string())?;
                        }
                    }
                }
            }
            if let Some(pressure) = v["simulatePressure"].as_bool() {
                item.style.pressure = pressure;
            }
            if let Some(style) = v.get("strokeStyle") {
                item.stroke =
                    serde_json::from_value(style.clone()).map_err(|err| err.to_string())?;
            }
            if matches!(kind, Line | Arrow | Pen) {
                let mut path: Vec<Point> =
                    serde_json::from_value(v["points"].clone()).map_err(|e| e.to_string())?;
                let pivot = add(origin, scale(size, 0.5));
                for p in &mut path {
                    *p = rotate(add(*p, origin), pivot, item.angle);
                }
                item.points = path;
                item.angle = 0.;
            }
            if let Some(frame) = v["frameId"].as_str() {
                item.frame = Some(key(frame)?);
            }
            if let Some(list) = v["groupIds"].as_array() {
                for group in list {
                    let n = ids.len() as u64 + groups.len() as u64 + 1;
                    item.groups.push(
                        *groups
                            .entry(group.as_str().ok_or("Invalid group ID")?)
                            .or_insert(n),
                    );
                }
            }
            if kind == Arrow {
                for (side, k) in ["startBinding", "endBinding"].iter().enumerate() {
                    if !v[*k].is_null() {
                        item.links[side] = Some(key(field(&v[*k], "elementId")?)?);
                    }
                }
            }
            if kind == Picture {
                let id = field(v, "fileId")?;
                if !media.contains_key(id) {
                    let file = doc
                        .files
                        .get(id)
                        .ok_or_else(|| format!("Missing image {id}"))?;
                    let mime = field(file, "mimeType")?;
                    let encoded = field(file, "dataURL")?
                        .strip_prefix(&format!("data:{mime};base64,"))
                        .ok_or("Invalid image encoding")?;
                    let pic = PictureData {
                        mime: mime.into(),
                        encoded: encoded.into(),
                    };
                    media.insert(id, Arc::new(pic));
                }
                item.picture = Some(media[id].clone());
            }
            if kind != Picture {
                let stroke = field(v, "strokeColor")?;
                if stroke != "transparent" {
                    item.foreground = Some(rgb(stroke)?);
                }
                let bg = field(v, "backgroundColor")?;
                item.filled = bg != "transparent";
                if item.filled {
                    item.background = Some(rgb(bg)?);
                }
            }
            let label = if kind == Text {
                Some(v)
            } else {
                labels.remove(name)
            };
            if let Some(t) = label {
                item.text = field(t, "text")?.to_owned();
                item.font = number(t, "fontSize")?;
                if let Some(align) = t.get("textAlign") {
                    item.style.justify =
                        serde_json::from_value(align.clone()).map_err(|e| e.to_string())?;
                }
                match t["fontFamily"].as_u64() {
                    Some(1 | 5 | 7) => item.style.face = Face::Hand,
                    Some(3 | 8) => item.style.face = Face::Mono,
                    Some(6) => item.style.face = Face::Serif,
                    _ => {}
                }
            }
            if kind == Frame
                && let Some(title) = v["name"].as_str()
            {
                item.text = title.into();
            }
            scene.items.push(item);
        }
        if !labels.is_empty() {
            return Err("Missing text container".into());
        }
        scene.validate()?;
        Ok(scene)
    }
    pub fn to_excalidraw(&self) -> Result<String, String> {
        self.validate()?;
        let id = |i: usize| format!("echo-{i}");
        let keys: HashMap<_, _> = self
            .items
            .iter()
            .enumerate()
            .filter_map(|(i, v)| Some((v.anchor?, i)))
            .collect();
        let mut elements = Vec::new();
        let mut files = BTreeMap::new();
        let mut inbound: HashMap<usize, Vec<Value>> = HashMap::new();
        for (n, i) in self.items.iter().enumerate() {
            for key in i.links.iter().flatten() {
                inbound
                    .entry(keys[key])
                    .or_default()
                    .push(json!({"id":id(n),"type":"arrow"}));
            }
        }
        for (n, i) in self.items.iter().enumerate() {
            let [x, y, r, b] = i.bounds();
            let (w, h) = (r - x, b - y);
            let kind = match i.kind {
                Rectangle => "rectangle",
                Sticky => "rectangle",
                Ellipse => "ellipse",
                Diamond => "diamond",
                Frame => "frame",
                Pen => "freedraw",
                Arrow => "arrow",
                Line => "line",
                Text => "text",
                Picture => "image",
            };
            let color = format!("#{:06x}", i.color());
            let bg = if i.filled && i.kind.closed() {
                let mut rgb = i.fill_color();
                if i.fill_opacity() < 1. && i.style.pattern == Pattern::Solid {
                    let mix = |shift: u32| {
                        ((((rgb >> shift) & 255) as f32 * 0.14 + 219.3).round() as u32) << shift
                    };
                    rgb = mix(16) | mix(8) | mix(0);
                }
                format!("#{rgb:06x}")
            } else {
                "transparent".into()
            };
            let groups: Vec<_> = i.groups.iter().map(|g| format!("group-{g}")).collect();
            let mut e = json!({"type":kind,"id":id(n),"x":x,"y":y,"width":w,"height":h,"angle":i.angle,
                "strokeColor":color,"backgroundColor":bg,"strokeWidth":i.width,"strokeStyle":i.stroke,"fillStyle":i.style.pattern,"roughness":i.style.rough,
                "groupIds":groups,"frameId":i.frame.map(|k|id(keys[&k])),"opacity":i.style.opacity,"isDeleted":false,
                "boundElements":null,"version":1,"versionNonce":n+1,"seed":i.seed,"updated":1,"locked":i.locked,"link":null,"roundness":null});
            if i.style.rounded && matches!(i.kind, Rectangle | Sticky | Diamond) {
                e["roundness"] = json!({"type":3});
            }
            if i.kind == Sticky {
                e["customData"] = json!({"echoKind":"sticky"});
            }
            let mut children = inbound.remove(&n).unwrap_or_default();
            if matches!(i.kind, Line | Arrow | Pen) {
                let start = i.points[0];
                e["x"] = json!(start[0]);
                e["y"] = json!(start[1]);
                e["points"] = json!(i.points.iter().map(|p| sub(*p, start)).collect::<Vec<_>>());
                if i.kind == Pen {
                    e["simulatePressure"] = json!(i.style.pressure);
                    e["pressures"] = json!([]);
                } else {
                    if i.kind == Arrow {
                        e["startArrowhead"] = json!(i.style.tips[0]);
                        e["endArrowhead"] = json!(i.style.tips[1]);
                        e["elbowed"] = json!(i.style.route == Route::Elbow);
                    }
                    if i.style.route == Route::Curve {
                        e["roundness"] = json!({"type":2});
                    }
                    for (side, field) in ["startBinding", "endBinding"].iter().enumerate() {
                        if let Some(key) = i.links[side] {
                            let target = &self.items[keys[&key]];
                            let bounds = target.bounds();
                            let [l, t, r, b] = bounds;
                            let p = rotate(
                                i.points[side * (i.points.len() - 1)],
                                center(bounds),
                                -target.angle,
                            );
                            let fixed = [
                                ((p[0] - l) / (r - l).max(1.)).clamp(0., 1.),
                                ((p[1] - t) / (b - t).max(1.)).clamp(0., 1.),
                            ];
                            e[*field] = json!({"elementId":id(keys[&key]),"focus":0,"gap":6,"fixedPoint":fixed,"mode":"orbit"});
                        } else {
                            e[*field] = Value::Null;
                        }
                    }
                }
            }
            if let Some(pic) = &i.picture {
                use sha2::{Digest, Sha256};
                let file_id = format!("{:x}", Sha256::digest(pic.bytes()?))[..40].to_owned();
                files.insert(
                    file_id.clone(),
                    json!({"mimeType":pic.mime,"id":file_id,"dataURL":pic.data_url(),"created":1}),
                );
                e["fileId"] = json!(file_id);
                e["scale"] = json!([1, 1]);
                e["status"] = json!("saved");
            }
            let mut label = None;
            if i.kind == Frame {
                e["name"] = json!(i.text);
            } else if i.kind == Text || !i.text.is_empty() {
                let mut text = e.clone();
                text["type"] = json!("text");
                text["backgroundColor"] = json!("transparent");
                text["text"] = json!(i.text);
                text["originalText"] = json!(i.text);
                text["fontSize"] = json!(i.font);
                text["fontFamily"] = json!(match i.style.face {
                    Face::Hand => 5,
                    Face::Sans => 2,
                    Face::Serif => 6,
                    Face::Mono => 3,
                });
                text["lineHeight"] = json!(1.25);
                text["textAlign"] = json!(i.style.justify);
                text["verticalAlign"] = json!("top");
                text["containerId"] = Value::Null;
                if i.kind == Text {
                    e = text;
                } else {
                    let key = format!("label-{n}");
                    children.push(json!({"type":"text","id":key}));
                    text["id"] = json!(key);
                    text["containerId"] = json!(id(n));

                    text["verticalAlign"] = json!("middle");
                    let height = i.font * 1.25 * i.text.lines().count() as f32;
                    text["height"] = json!(height);
                    text["y"] = json!(y + (h - height) * 0.5);
                    label = Some(text);
                }
            }
            if !children.is_empty() {
                e["boundElements"] = json!(children);
            }
            elements.push(e);
            if let Some(text) = label {
                elements.push(text);
            }
        }
        serde_json::to_string(&json!({"type":"excalidraw","version":2,"source":"Echo","elements":elements,"files":files,"appState":{"viewBackgroundColor":"#ffffff","gridSize":null}})).map_err(|e|e.to_string())
    }
}
