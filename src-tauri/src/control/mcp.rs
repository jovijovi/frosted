use crate::config::{normalize_hex, FrostTexture, SettingsPatch};
use crate::control::protocol::{
    all_texture_id_strings, all_texture_ids, parse_language_str, preset_palette_descriptors,
    validate_appearance_patch, BoundsRequest, ControlRequest, ControlResponse, MonitorSelector,
    ScreenAnchor, VisibilityAction,
};
use crate::control::transport::TransportError;
use crate::control::ControlBackend;
use crate::tray::PALETTE_TRAY_PRESETS;
use serde_json::{json, Map, Value};
use std::io::{BufRead, Write};

const SUPPORTED_PROTOCOL_VERSIONS: &[&str] = &["2025-03-26", "2024-11-05"];
const DEFAULT_PROTOCOL_VERSION: &str = "2025-03-26";

fn negotiate_protocol_version(requested: Option<&str>) -> &'static str {
    if let Some(req) = requested {
        for &supported in SUPPORTED_PROTOCOL_VERSIONS {
            if supported == req {
                return supported;
            }
        }
    }
    DEFAULT_PROTOCOL_VERSION
}

fn reject_unknown_keys(obj: &Map<String, Value>, allowed: &[&str]) -> Result<(), String> {
    let unknown: Vec<&str> = obj
        .keys()
        .map(String::as_str)
        .filter(|k| !allowed.contains(k))
        .collect();
    if !unknown.is_empty() {
        return Err(format!(
            "unexpected argument(s): {} (allowed: {})",
            unknown.join(", "),
            if allowed.is_empty() {
                "none".to_string()
            } else {
                allowed.join(", ")
            }
        ));
    }
    Ok(())
}

fn parse_optional_bool(obj: &Map<String, Value>, key: &str) -> Result<Option<bool>, String> {
    match obj.get(key) {
        None => Ok(None),
        Some(v) => v
            .as_bool()
            .map(Some)
            .ok_or_else(|| format!("'{key}' must be a boolean")),
    }
}

fn tools_schema() -> Value {
    let textures: Vec<&str> = all_texture_ids();
    let anchors: Vec<&str> = ScreenAnchor::ALL
        .into_iter()
        .map(ScreenAnchor::id_str)
        .collect();
    let palettes_hint: String = PALETTE_TRAY_PRESETS
        .iter()
        .map(|p| format!("{} ({})", p.en, p.hex))
        .collect::<Vec<_>>()
        .join(", ");

    json!([
        {
            "name": "frosted_get_state",
            "description": "Read Frosted's live running status, window visibility, current appearance settings, active backdrop blur strategy, available monitors (physical coordinates + logical sizes + scale factors), and built-in texture/palette presets. Does not launch Frosted if stopped.",
            "inputSchema": {
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }
        },
        {
            "name": "frosted_set_visibility",
            "description": "Show, hide, or toggle the Frosted desktop glass overlay window. By default, 'show' and 'toggle' automatically launch Frosted if it is not yet running.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "action": {
                        "type": "string",
                        "enum": ["show", "hide", "toggle"],
                        "description": "Visibility action to perform."
                    },
                    "auto_launch": {
                        "type": "boolean",
                        "description": "Optional override for auto-launching Frosted when not running (default: true for show/toggle, false for hide)."
                    }
                },
                "required": ["action"],
                "additionalProperties": false
            }
        },
        {
            "name": "frosted_set_appearance",
            "description": format!("Update Frosted's visual appearance in real time. Built-in palette presets: {palettes_hint}."),
            "inputSchema": {
                "type": "object",
                "properties": {
                    "texture": {
                        "type": "string",
                        "enum": textures,
                        "description": "Built-in architectural or privacy glass texture ID."
                    },
                    "blur_strength": {
                        "type": "integer",
                        "minimum": 0,
                        "maximum": 100,
                        "description": "Frost and native backdrop blur intensity from 0 to 100."
                    },
                    "opacity": {
                        "type": "number",
                        "minimum": 0.05,
                        "maximum": 1.0,
                        "description": "Glass surface opacity from 0.05 to 1.0."
                    },
                    "tint_hex": {
                        "type": "string",
                        "description": "Glass tint color as #RGB or #RRGGBB hex string (e.g. #F8FAFC, #1E293B)."
                    },
                    "always_on_top": {
                        "type": "boolean",
                        "description": "Keep the frosted pane floating above other desktop windows."
                    },
                    "fullscreen": {
                        "type": "boolean",
                        "description": "Enter or exit borderless fullscreen coverage."
                    },
                    "language": {
                        "type": "string",
                        "enum": ["auto", "zh", "en"],
                        "description": "Interface language preference."
                    },
                    "auto_launch": {
                        "type": "boolean",
                        "description": "Whether to launch Frosted automatically if not running (default: true)."
                    }
                },
                "additionalProperties": false
            }
        },
        {
            "name": "frosted_set_bounds",
            "description": "Move and/or resize the Frosted overlay window using either semantic monitor alignment (recommended, handles multi-monitor HiDPI automatically), monitor width/height ratios, or explicit physical coordinates + logical sizes. Automatically exits fullscreen if active and enforces the 128x128 minimum size.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "monitor": {
                        "oneOf": [
                            { "type": "integer", "minimum": 0 },
                            { "type": "string" }
                        ],
                        "description": "Target monitor: 0-based index from frosted_get_state, 'primary', or monitor name substring (e.g. 'DP-1')."
                    },
                    "align": {
                        "type": "string",
                        "enum": anchors,
                        "description": "Semantic placement within the target monitor (e.g. 'right_half', 'bottom_right', 'center', 'full')."
                    },
                    "x": {
                        "type": "integer",
                        "description": "Explicit physical screen X coordinate (matching monitors[].x)."
                    },
                    "y": {
                        "type": "integer",
                        "description": "Explicit physical screen Y coordinate (matching monitors[].y)."
                    },
                    "width": {
                        "type": "integer",
                        "minimum": 128,
                        "description": "Target logical width in density-independent pixels (min 128)."
                    },
                    "height": {
                        "type": "integer",
                        "minimum": 128,
                        "description": "Target logical height in density-independent pixels (min 128)."
                    },
                    "width_ratio": {
                        "type": "number",
                        "exclusiveMinimum": 0.0,
                        "maximum": 1.0,
                        "description": "Fraction of target monitor width in (0.0, 1.0]."
                    },
                    "height_ratio": {
                        "type": "number",
                        "exclusiveMinimum": 0.0,
                        "maximum": 1.0,
                        "description": "Fraction of target monitor height in (0.0, 1.0]."
                    },
                    "auto_launch": {
                        "type": "boolean",
                        "description": "Whether to launch Frosted automatically if not running (default: true)."
                    }
                },
                "additionalProperties": false
            }
        },
        {
            "name": "frosted_reset_appearance",
            "description": "Reset Frosted's glass appearance (texture, blur intensity, opacity, tint, always-on-top) back to defaults while preserving current window bounds, language, and Linux blur mode.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "auto_launch": {
                        "type": "boolean",
                        "description": "Whether to launch Frosted automatically if not running (default: true)."
                    }
                },
                "additionalProperties": false
            }
        },
        {
            "name": "frosted_quit",
            "description": "Save current settings and exit the running Frosted desktop application. Use frosted_set_visibility(action='hide') instead if you only want to hide the glass temporarily.",
            "inputSchema": {
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }
        }
    ])
}

fn tool_ok(payload: Value) -> Value {
    let text = serde_json::to_string_pretty(&payload).unwrap_or_else(|_| "{}".into());
    json!({
        "content": [{ "type": "text", "text": text }],
        "isError": false
    })
}

fn tool_err(message: impl Into<String>) -> Value {
    json!({
        "content": [{ "type": "text", "text": message.into() }],
        "isError": true
    })
}

fn send_and_format(
    backend: &dyn ControlBackend,
    request: &ControlRequest,
    auto_launch: bool,
) -> Value {
    match backend.send(request, auto_launch) {
        Ok(ControlResponse::Ok { data }) => {
            tool_ok(serde_json::to_value(data).unwrap_or_else(|_| json!({})))
        }
        Ok(ControlResponse::Err { code, message }) => tool_err(format!("{code}: {message}")),
        Err(err) => tool_err(err.to_string()),
    }
}

fn handle_tool_call(
    backend: &dyn ControlBackend,
    name: &str,
    args: &Value,
) -> Result<Value, String> {
    let empty_obj = json!({});
    let obj = if args.is_null() {
        empty_obj.as_object().expect("empty obj")
    } else if let Some(map) = args.as_object() {
        map
    } else {
        return Ok(tool_err("tool arguments must be a JSON object"));
    };

    match name {
        "frosted_get_state" => {
            if let Err(e) = reject_unknown_keys(obj, &[]) {
                return Ok(tool_err(e));
            }
            match backend.send(&ControlRequest::GetState, false) {
                Ok(ControlResponse::Ok { data }) => Ok(tool_ok(
                    serde_json::to_value(data.with_presets()).unwrap_or_else(|_| json!({})),
                )),
                Ok(ControlResponse::Err { code, message }) => {
                    Ok(tool_err(format!("{code}: {message}")))
                }
                Err(TransportError::NotRunning(_)) => Ok(tool_ok(json!({
                    "running": false,
                    "available_textures": all_texture_id_strings(),
                    "preset_palettes": preset_palette_descriptors(),
                    "notes": ["Frosted is not currently running. Call frosted_set_visibility(action='show'), frosted_set_bounds, or frosted_set_appearance to auto-launch it."]
                }))),
                Err(err) => Ok(tool_err(err.to_string())),
            }
        }

        "frosted_set_visibility" => {
            if let Err(e) = reject_unknown_keys(obj, &["action", "auto_launch"]) {
                return Ok(tool_err(e));
            }
            let Some(action_raw) = obj.get("action").and_then(Value::as_str) else {
                return Ok(tool_err(
                    "missing required string parameter 'action' (show|hide|toggle)",
                ));
            };
            let action = match action_raw {
                "show" => VisibilityAction::Show,
                "hide" => VisibilityAction::Hide,
                "toggle" => VisibilityAction::Toggle,
                other => {
                    return Ok(tool_err(format!(
                        "invalid action '{other}': expected show, hide, or toggle"
                    )));
                }
            };
            let req = ControlRequest::SetVisibility { action };
            let auto_launch = match parse_optional_bool(obj, "auto_launch") {
                Ok(Some(v)) => v,
                Ok(None) => req.supports_default_auto_launch(),
                Err(e) => return Ok(tool_err(e)),
            };

            if action == VisibilityAction::Hide && !auto_launch {
                return match backend.send(&req, false) {
                    Ok(ControlResponse::Ok { data }) => Ok(tool_ok(
                        serde_json::to_value(data).unwrap_or_else(|_| json!({})),
                    )),
                    Ok(ControlResponse::Err { code, message }) => {
                        Ok(tool_err(format!("{code}: {message}")))
                    }
                    Err(TransportError::NotRunning(_)) => Ok(tool_ok(json!({
                        "running": false,
                        "visible": false,
                        "notes": ["Frosted is already not running."]
                    }))),
                    Err(err) => Ok(tool_err(err.to_string())),
                };
            }

            Ok(send_and_format(backend, &req, auto_launch))
        }

        "frosted_set_appearance" => {
            if let Err(e) = reject_unknown_keys(
                obj,
                &[
                    "texture",
                    "blur_strength",
                    "opacity",
                    "tint_hex",
                    "always_on_top",
                    "fullscreen",
                    "language",
                    "auto_launch",
                ],
            ) {
                return Ok(tool_err(e));
            }
            let mut patch = SettingsPatch::default();
            let mut any = false;

            if let Some(v) = obj.get("texture") {
                let Some(s) = v.as_str() else {
                    return Ok(tool_err("'texture' must be a string"));
                };
                let Some(tex) = FrostTexture::from_id_str(&s.trim().to_ascii_lowercase()) else {
                    return Ok(tool_err(format!(
                        "unknown texture '{s}'. Valid textures: {}",
                        all_texture_ids().join(", ")
                    )));
                };
                patch.texture = Some(tex);
                any = true;
            }
            if let Some(v) = obj.get("blur_strength") {
                let Some(n) = v.as_u64() else {
                    return Ok(tool_err("'blur_strength' must be an integer 0..100"));
                };
                if n > 100 {
                    return Ok(tool_err(format!("blur_strength must be 0..100, got {n}")));
                }
                patch.blur_strength = Some(n as u8);
                any = true;
            }
            if let Some(v) = obj.get("opacity") {
                let Some(n) = v.as_f64() else {
                    return Ok(tool_err("'opacity' must be a number in 0.05..1.0"));
                };
                patch.opacity = Some(n as f32);
                any = true;
            }
            if let Some(v) = obj.get("tint_hex") {
                let Some(s) = v.as_str() else {
                    return Ok(tool_err("'tint_hex' must be a hex color string"));
                };
                let Some(norm) = normalize_hex(s) else {
                    return Ok(tool_err(format!(
                        "invalid tint_hex '{s}': expected #RGB or #RRGGBB"
                    )));
                };
                patch.tint_hex = Some(norm);
                any = true;
            }
            if let Some(v) = obj.get("always_on_top") {
                let Some(b) = v.as_bool() else {
                    return Ok(tool_err("'always_on_top' must be a boolean"));
                };
                patch.always_on_top = Some(b);
                any = true;
            }
            if let Some(v) = obj.get("fullscreen") {
                let Some(b) = v.as_bool() else {
                    return Ok(tool_err("'fullscreen' must be a boolean"));
                };
                patch.fullscreen = Some(b);
                any = true;
            }
            if let Some(v) = obj.get("language") {
                let Some(s) = v.as_str() else {
                    return Ok(tool_err("'language' must be one of auto|zh|en"));
                };
                match parse_language_str(s) {
                    Ok(lang) => patch.language = Some(lang),
                    Err(e) => return Ok(tool_err(e)),
                }
                any = true;
            }

            if !any {
                return Ok(tool_err(
                    "frosted_set_appearance requires at least one appearance property",
                ));
            }
            if let Err(e) = validate_appearance_patch(&patch) {
                return Ok(tool_err(e));
            }

            let req = ControlRequest::SetAppearance { patch };
            let auto_launch = match parse_optional_bool(obj, "auto_launch") {
                Ok(Some(v)) => v,
                Ok(None) => req.supports_default_auto_launch(),
                Err(e) => return Ok(tool_err(e)),
            };
            Ok(send_and_format(backend, &req, auto_launch))
        }

        "frosted_set_bounds" => {
            if let Err(e) = reject_unknown_keys(
                obj,
                &[
                    "x",
                    "y",
                    "width",
                    "height",
                    "width_ratio",
                    "height_ratio",
                    "monitor",
                    "align",
                    "auto_launch",
                ],
            ) {
                return Ok(tool_err(e));
            }
            let mut bounds = BoundsRequest::default();

            if let Some(v) = obj.get("x") {
                let Some(n) = v.as_i64().and_then(|i| i32::try_from(i).ok()) else {
                    return Ok(tool_err("'x' must be a 32-bit integer"));
                };
                bounds.x = Some(n);
            }
            if let Some(v) = obj.get("y") {
                let Some(n) = v.as_i64().and_then(|i| i32::try_from(i).ok()) else {
                    return Ok(tool_err("'y' must be a 32-bit integer"));
                };
                bounds.y = Some(n);
            }
            if let Some(v) = obj.get("width") {
                let Some(n) = v.as_u64().and_then(|u| u32::try_from(u).ok()) else {
                    return Ok(tool_err("'width' must be a positive integer"));
                };
                bounds.width = Some(n);
            }
            if let Some(v) = obj.get("height") {
                let Some(n) = v.as_u64().and_then(|u| u32::try_from(u).ok()) else {
                    return Ok(tool_err("'height' must be a positive integer"));
                };
                bounds.height = Some(n);
            }
            if let Some(v) = obj.get("width_ratio") {
                let Some(n) = v.as_f64() else {
                    return Ok(tool_err("'width_ratio' must be a number in (0.0, 1.0]"));
                };
                let r = n as f32;
                if !r.is_finite() || r <= 0.0 || r > 1.0 {
                    return Ok(tool_err(format!("width_ratio must be in (0.0, 1.0], got {r}")));
                }
                bounds.width_ratio = Some(r);
            }
            if let Some(v) = obj.get("height_ratio") {
                let Some(n) = v.as_f64() else {
                    return Ok(tool_err("'height_ratio' must be a number in (0.0, 1.0]"));
                };
                let r = n as f32;
                if !r.is_finite() || r <= 0.0 || r > 1.0 {
                    return Ok(tool_err(format!(
                        "height_ratio must be in (0.0, 1.0], got {r}"
                    )));
                }
                bounds.height_ratio = Some(r);
            }
            if let Some(v) = obj.get("monitor") {
                if let Some(idx) = v.as_u64() {
                    bounds.monitor = Some(MonitorSelector::Index(idx as usize));
                } else if let Some(name) = v.as_str() {
                    bounds.monitor = Some(MonitorSelector::Name(name.to_string()));
                } else {
                    return Ok(tool_err("'monitor' must be a 0-based integer or string name"));
                }
            }
            if let Some(v) = obj.get("align") {
                let Some(s) = v.as_str() else {
                    return Ok(tool_err("'align' must be a string"));
                };
                let Some(anchor) = ScreenAnchor::from_str_flexible(s) else {
                    let allowed: Vec<&str> = ScreenAnchor::ALL
                        .into_iter()
                        .map(ScreenAnchor::id_str)
                        .collect();
                    return Ok(tool_err(format!(
                        "invalid align '{s}'. Valid anchors: {}",
                        allowed.join(", ")
                    )));
                };
                bounds.align = Some(anchor);
            }

            if bounds.is_empty() {
                return Ok(tool_err(
                    "frosted_set_bounds requires at least one of x, y, width, height, width_ratio, height_ratio, monitor, or align",
                ));
            }

            let req = ControlRequest::SetBounds { bounds };
            let auto_launch = match parse_optional_bool(obj, "auto_launch") {
                Ok(Some(v)) => v,
                Ok(None) => req.supports_default_auto_launch(),
                Err(e) => return Ok(tool_err(e)),
            };
            Ok(send_and_format(backend, &req, auto_launch))
        }

        "frosted_reset_appearance" => {
            if let Err(e) = reject_unknown_keys(obj, &["auto_launch"]) {
                return Ok(tool_err(e));
            }
            let req = ControlRequest::ResetAppearance;
            let auto_launch = match parse_optional_bool(obj, "auto_launch") {
                Ok(Some(v)) => v,
                Ok(None) => req.supports_default_auto_launch(),
                Err(e) => return Ok(tool_err(e)),
            };
            Ok(send_and_format(backend, &req, auto_launch))
        }

        "frosted_quit" => {
            if let Err(e) = reject_unknown_keys(obj, &[]) {
                return Ok(tool_err(e));
            }
            match backend.send(&ControlRequest::Quit, false) {
                Ok(ControlResponse::Ok { data }) => Ok(tool_ok(
                    serde_json::to_value(data).unwrap_or_else(|_| json!({})),
                )),
                Ok(ControlResponse::Err { code, message }) => {
                    Ok(tool_err(format!("{code}: {message}")))
                }
                Err(TransportError::NotRunning(_)) => Ok(tool_ok(json!({
                    "running": false,
                    "notes": ["Frosted is not currently running."]
                }))),
                Err(err) => Ok(tool_err(err.to_string())),
            }
        }

        unknown => Err(format!("unknown tool: {unknown}")),
    }
}

fn jsonrpc_ok(id: Value, result: Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": result
    })
}

fn jsonrpc_err(id: Value, code: i32, message: impl Into<String>) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": {
            "code": code,
            "message": message.into()
        }
    })
}

fn handle_jsonrpc_message(backend: &dyn ControlBackend, raw_line: &str) -> Option<Value> {
    let parsed: Value = match serde_json::from_str(raw_line) {
        Ok(v) => v,
        Err(err) => {
            return Some(jsonrpc_err(
                Value::Null,
                -32700,
                format!("parse error: {err}"),
            ));
        }
    };

    let Some(obj) = parsed.as_object() else {
        return Some(jsonrpc_err(
            Value::Null,
            -32600,
            "invalid request: expected JSON object",
        ));
    };

    let response_id = obj.get("id").cloned().unwrap_or(Value::Null);
    if obj.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return Some(jsonrpc_err(
            response_id,
            -32600,
            "invalid request: missing or unsupported 'jsonrpc' (expected \"2.0\")",
        ));
    }

    let Some(method) = obj.get("method").and_then(Value::as_str) else {
        return Some(jsonrpc_err(
            response_id,
            -32600,
            "invalid request: missing string 'method'",
        ));
    };

    // JSON-RPC notifications omit `id` and must never receive a response.
    let id = obj.get("id")?.clone();
    let params = obj.get("params").cloned().unwrap_or(Value::Null);

    match method {
        "initialize" => {
            let requested = params.get("protocolVersion").and_then(Value::as_str);
            let version = negotiate_protocol_version(requested);
            Some(jsonrpc_ok(
                id,
                json!({
                    "protocolVersion": version,
                    "capabilities": {
                        "tools": {}
                    },
                    "serverInfo": {
                        "name": "frosted",
                        "version": env!("CARGO_PKG_VERSION")
                    }
                }),
            ))
        }
        "ping" => Some(jsonrpc_ok(id, json!({}))),
        "tools/list" => Some(jsonrpc_ok(id, json!({ "tools": tools_schema() }))),
        "tools/call" => {
            let Some(name) = params.get("name").and_then(Value::as_str) else {
                return Some(jsonrpc_err(id, -32602, "missing 'params.name'"));
            };
            let arguments = params.get("arguments").cloned().unwrap_or(Value::Null);
            match handle_tool_call(backend, name, &arguments) {
                Ok(result) => Some(jsonrpc_ok(id, result)),
                Err(unknown_msg) => Some(jsonrpc_err(id, -32602, unknown_msg)),
            }
        }
        other => Some(jsonrpc_err(
            id,
            -32601,
            format!("method not found: {other}"),
        )),
    }
}

/// Runs the newline-delimited JSON-RPC 2.0 MCP server loop until EOF.
pub fn serve_stdio<R: BufRead, W: Write>(
    backend: &dyn ControlBackend,
    mut reader: R,
    mut writer: W,
) -> i32 {
    let mut line = String::new();
    loop {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) => return 0,
            Ok(_) => {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                if let Some(reply) = handle_jsonrpc_message(backend, trimmed) {
                    if let Ok(compact) = serde_json::to_string(&reply) {
                        if writeln!(writer, "{compact}").is_err() || writer.flush().is_err() {
                            return 0;
                        }
                    }
                }
            }
            Err(err) => {
                eprintln!("frosted mcp read error: {err}");
                return 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backdrop::policy::{BackdropStrategy, GnomeExtensionState, MonitorRect};
    use crate::backdrop::BackdropInfo;
    use crate::config::{AppSettings, ResolvedLanguage};
    use crate::control::protocol::{ControlSnapshot, MonitorInfo};
    use std::cell::RefCell;
    use std::io::Cursor;

    struct FakeBackend {
        seen: RefCell<Vec<(ControlRequest, bool)>>,
        running: bool,
    }

    impl ControlBackend for FakeBackend {
        fn send(
            &self,
            request: &ControlRequest,
            auto_launch: bool,
        ) -> Result<ControlResponse, TransportError> {
            self.seen.borrow_mut().push((request.clone(), auto_launch));
            if !self.running && !auto_launch {
                return Err(TransportError::NotRunning("not running".into()));
            }
            let snapshot = ControlSnapshot {
                running: true,
                visible: true,
                position_supported: true,
                position_applied: None,
                window_rect: None,
                settings: AppSettings::default(),
                backdrop: BackdropInfo {
                    has_native_compositor_blur: true,
                    supports_gnome_extension: false,
                    gnome_extension_state: GnomeExtensionState::NotInstalled,
                    gnome_extension_update_available: false,
                    strategy: BackdropStrategy::Native,
                },
                effective_language: ResolvedLanguage::En,
                monitors: vec![MonitorInfo::from_rect(
                    0,
                    Some("DP-1".into()),
                    MonitorRect {
                        x: 0,
                        y: 0,
                        width: 1920,
                        height: 1080,
                        scale_factor: 1.0,
                    },
                    true,
                )],
                notes: vec![],
                available_textures: None,
                preset_palettes: None,
            };
            Ok(ControlResponse::ok(snapshot))
        }
    }

    #[test]
    fn full_mcp_session_handshake_tools_list_and_calls() {
        let input = [
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"test","version":"1.0"}}}"#,
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
            r#"{"jsonrpc":"2.0","id":2,"method":"ping"}"#,
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/list"}"#,
            r##"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"frosted_set_appearance","arguments":{"texture":"cathedral","blur_strength":85,"tint_hex":"#1e293b"}}}"##,
            r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"frosted_set_bounds","arguments":{"monitor":0,"align":"right_half","width_ratio":0.5}}}"#,
        ]
        .join("\n")
            + "\n";

        let backend = FakeBackend {
            seen: RefCell::new(vec![]),
            running: true,
        };
        let mut out = Vec::new();
        let exit = serve_stdio(&backend, Cursor::new(input.as_bytes()), &mut out);
        assert_eq!(exit, 0);

        let lines: Vec<Value> = String::from_utf8(out)
            .expect("utf8")
            .lines()
            .map(|l| serde_json::from_str(l).expect("valid ndjson line"))
            .collect();

        assert_eq!(lines.len(), 5);
        assert_eq!(lines[0]["id"], 1);
        assert_eq!(lines[0]["result"]["protocolVersion"], "2025-03-26");
        assert_eq!(lines[0]["result"]["serverInfo"]["name"], "frosted");

        assert_eq!(lines[1]["id"], 2);
        assert_eq!(lines[1]["result"], json!({}));

        let tools = lines[2]["result"]["tools"].as_array().expect("tools array");
        assert_eq!(tools.len(), 6);
        let appearance_tool = tools
            .iter()
            .find(|t| t["name"] == "frosted_set_appearance")
            .expect("appearance tool");
        let texture_enum = appearance_tool["inputSchema"]["properties"]["texture"]["enum"]
            .as_array()
            .expect("texture enum");
        assert_eq!(texture_enum.len(), FrostTexture::ALL.len());

        assert_eq!(lines[3]["result"]["isError"], false);
        assert_eq!(lines[4]["result"]["isError"], false);

        // Verify flat consistent snapshot shape in tool response.
        let body: Value =
            serde_json::from_str(lines[4]["result"]["content"][0]["text"].as_str().unwrap())
                .expect("flat json");
        assert_eq!(body["running"], true);

        let seen = backend.seen.borrow();
        assert_eq!(seen.len(), 2);
        assert!(matches!(
            &seen[0].0,
            ControlRequest::SetAppearance { patch }
                if patch.texture == Some(FrostTexture::Cathedral)
                    && patch.blur_strength == Some(85)
                    && patch.tint_hex.as_deref() == Some("#1E293B")
        ));
        assert!(matches!(
            &seen[1].0,
            ControlRequest::SetBounds { bounds }
                if bounds.monitor == Some(MonitorSelector::Index(0))
                    && bounds.align == Some(ScreenAnchor::RightHalf)
                    && bounds.width_ratio == Some(0.5)
        ));
    }

    #[test]
    fn get_state_when_not_running_returns_clean_not_running_payload() {
        let input = r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"frosted_get_state","arguments":{}}}"#.to_string() + "\n";
        let backend = FakeBackend {
            seen: RefCell::new(vec![]),
            running: false,
        };
        let mut out = Vec::new();
        serve_stdio(&backend, Cursor::new(input.as_bytes()), &mut out);

        let line: Value =
            serde_json::from_str(String::from_utf8(out).unwrap().trim()).expect("valid json");
        assert_eq!(line["result"]["isError"], false);
        let body: Value =
            serde_json::from_str(line["result"]["content"][0]["text"].as_str().unwrap())
                .expect("inner json");
        assert_eq!(body["running"], false);
        assert_eq!(body["available_textures"].as_array().unwrap().len(), 12);
    }

    #[test]
    fn enforces_jsonrpc_errors_unknown_properties_and_strict_booleans() {
        let input = [
            r#"{not valid json"#,
            r#"{"jsonrpc":"2.0","id":1}"#,
            r#"{"jsonrpc":"1.0","id":2,"method":"ping"}"#,
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"frosted_set_appearance","arguments":{"tint_hex":"nope"}}}"#,
            r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"frosted_set_visibility","arguments":{"action":"show","auto_launch":"false"}}}"#,
            r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"frosted_get_state","arguments":{"extra":1}}}"#,
            r#"{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"frosted_unknown","arguments":{}}}"#,
            r#"{"jsonrpc":"2.0","id":7,"method":"bogus/method"}"#,
        ]
        .join("\n")
            + "\n";
        let backend = FakeBackend {
            seen: RefCell::new(vec![]),
            running: true,
        };
        let mut out = Vec::new();
        serve_stdio(&backend, Cursor::new(input.as_bytes()), &mut out);

        let lines: Vec<Value> = String::from_utf8(out)
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(lines[0]["error"]["code"], -32700);
        assert_eq!(lines[1]["error"]["code"], -32600);
        assert_eq!(lines[2]["error"]["code"], -32600);
        assert_eq!(lines[3]["result"]["isError"], true);
        assert_eq!(lines[4]["result"]["isError"], true);
        assert_eq!(lines[5]["result"]["isError"], true);
        assert_eq!(lines[6]["error"]["code"], -32602);
        assert_eq!(lines[7]["error"]["code"], -32601);
        assert!(backend.seen.borrow().is_empty());
    }
}
