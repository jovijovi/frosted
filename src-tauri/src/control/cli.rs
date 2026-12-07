use crate::config::{normalize_hex, FrostTexture, SettingsPatch};
use crate::control::protocol::{
    all_texture_ids, parse_language_str, validate_appearance_patch, BoundsRequest, ControlRequest,
    ControlResponse, ControlSnapshot, MonitorSelector, ScreenAnchor, VisibilityAction,
};
use crate::control::transport::TransportError;
use crate::control::ControlBackend;
use serde_json::json;
use std::io::Write;

#[derive(Debug, Clone, PartialEq)]
pub enum CliAction {
    Help,
    Status,
    Monitors,
    Request(ControlRequest),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParsedCliCommand {
    pub json_output: bool,
    pub no_launch: bool,
    pub action: CliAction,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliUsageError(pub String);

pub fn ctl_usage_text() -> &'static str {
    "Usage: frosted ctl [--json] [--no-launch] <command> [options]\n\
\n\
Commands:\n\
  status                    Show Frosted running status, bounds, and appearance\n\
  monitors                  List available monitors with coordinates and scale factors\n\
  show                      Show and focus the frosted glass overlay\n\
  hide                      Hide the frosted glass overlay\n\
  toggle                    Toggle overlay visibility\n\
  set [options]             Update appearance settings:\n\
                              --texture <id>           (sandblasted, coarse_frost, reeded, privacy_grid,\n\
                                                        diagonal_weave, smooth, cathedral, raindrop,\n\
                                                        begonia, diamond_facet, ice_crackle, water_ripple)\n\
                              --blur <0..100>          Frost / blur intensity\n\
                              --opacity <0.05..1|5..100> Glass opacity\n\
                              --tint <#RGB|#RRGGBB>    Glass tint hex color\n\
                              --always-on-top <on|off> Keep overlay above other windows\n\
                              --fullscreen <on|off>    Toggle fullscreen mode\n\
                              --language <auto|zh|en>  UI language\n\
  bounds [options]          Position or resize the frosted glass overlay:\n\
                              --x <px>                 Physical screen X coordinate\n\
                              --y <px>                 Physical screen Y coordinate\n\
                              --width <px>             Logical width (min 128)\n\
                              --height <px>            Logical height (min 128)\n\
                              --width-ratio <0..1>     Fraction of monitor width (e.g. 0.5)\n\
                              --height-ratio <0..1>    Fraction of monitor height (e.g. 0.5)\n\
                              --monitor <idx|name>     Monitor index, 'primary', or name substring\n\
                              --align <anchor>         center, top-left, top-right, bottom-left,\n\
                                                       bottom-right, left-half, right-half,\n\
                                                       top-half, bottom-half, full\n\
  reset                     Reset appearance to defaults (keeps window bounds)\n\
  quit                      Save settings and exit the running Frosted instance\n\
\n\
Global Flags:\n\
  --json                    Print structured JSON output\n\
  --no-launch               Do not auto-launch Frosted if not currently running\n\
  -h, --help                Show this help message\n"
}

fn split_flag(arg: &str) -> (&str, Option<&str>) {
    if let Some((k, v)) = arg.split_once('=') {
        (k, Some(v))
    } else {
        (arg, None)
    }
}

fn next_value<'a>(
    flag: &str,
    inline: Option<&'a str>,
    args: &'a [String],
    idx: &mut usize,
) -> Result<&'a str, CliUsageError> {
    if let Some(v) = inline {
        return Ok(v);
    }
    *idx += 1;
    args.get(*idx)
        .map(String::as_str)
        .ok_or_else(|| CliUsageError(format!("missing value for {flag}")))
}

fn parse_bool_flag(flag: &str, raw: &str) -> Result<bool, CliUsageError> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "true" | "on" | "yes" | "1" => Ok(true),
        "false" | "off" | "no" | "0" => Ok(false),
        _ => Err(CliUsageError(format!(
            "invalid boolean for {flag}: '{raw}' (expected true|false|on|off)"
        ))),
    }
}

fn parse_opacity_flag(raw: &str) -> Result<f32, CliUsageError> {
    let val: f32 = raw.trim().parse().map_err(|_| {
        CliUsageError(format!(
            "invalid opacity '{raw}': expected 0.05..1.0 or 5..100"
        ))
    })?;
    if !val.is_finite() {
        return Err(CliUsageError("opacity must be a finite number".into()));
    }
    if (0.05..=1.0).contains(&val) {
        return Ok(val);
    }
    if (5.0..=100.0).contains(&val) {
        return Ok(val / 100.0);
    }
    Err(CliUsageError(format!(
        "opacity '{raw}' out of range: expected 0.05..1.0 or 5..100"
    )))
}

fn parse_ratio_flag(flag: &str, raw: &str) -> Result<f32, CliUsageError> {
    let val: f32 = raw
        .trim()
        .parse()
        .map_err(|_| CliUsageError(format!("invalid {flag} '{raw}': expected number in (0, 1]")))?;
    if !val.is_finite() || val <= 0.0 || val > 1.0 {
        return Err(CliUsageError(format!(
            "{flag} must be in (0.0, 1.0], got '{raw}'"
        )));
    }
    Ok(val)
}

pub fn parse_ctl_args(args: &[String]) -> Result<ParsedCliCommand, CliUsageError> {
    let mut json_output = false;
    let mut no_launch = false;
    let mut rest: Vec<String> = Vec::new();

    for arg in args {
        match arg.as_str() {
            "--json" => json_output = true,
            "--no-launch" => no_launch = true,
            _ => rest.push(arg.clone()),
        }
    }

    if rest.is_empty() || matches!(rest[0].as_str(), "help" | "-h" | "--help") {
        return Ok(ParsedCliCommand {
            json_output,
            no_launch,
            action: CliAction::Help,
        });
    }

    let sub = rest[0].as_str();
    let sub_args = &rest[1..];
    if sub_args.iter().any(|a| a == "-h" || a == "--help") {
        return Ok(ParsedCliCommand {
            json_output,
            no_launch,
            action: CliAction::Help,
        });
    }

    let action = match sub {
        "status" => {
            ensure_no_extra_args(sub, sub_args)?;
            CliAction::Status
        }
        "monitors" => {
            ensure_no_extra_args(sub, sub_args)?;
            CliAction::Monitors
        }
        "show" => {
            ensure_no_extra_args(sub, sub_args)?;
            CliAction::Request(ControlRequest::SetVisibility {
                action: VisibilityAction::Show,
            })
        }
        "hide" => {
            ensure_no_extra_args(sub, sub_args)?;
            CliAction::Request(ControlRequest::SetVisibility {
                action: VisibilityAction::Hide,
            })
        }
        "toggle" => {
            ensure_no_extra_args(sub, sub_args)?;
            CliAction::Request(ControlRequest::SetVisibility {
                action: VisibilityAction::Toggle,
            })
        }
        "reset" => {
            ensure_no_extra_args(sub, sub_args)?;
            CliAction::Request(ControlRequest::ResetAppearance)
        }
        "quit" => {
            ensure_no_extra_args(sub, sub_args)?;
            CliAction::Request(ControlRequest::Quit)
        }
        "set" => {
            let patch = parse_set_args(sub_args)?;
            CliAction::Request(ControlRequest::SetAppearance { patch })
        }
        "bounds" => {
            let bounds = parse_bounds_args(sub_args)?;
            CliAction::Request(ControlRequest::SetBounds { bounds })
        }
        unknown => {
            return Err(CliUsageError(format!(
                "unknown ctl subcommand '{unknown}' (run 'frosted ctl --help')"
            )));
        }
    };

    Ok(ParsedCliCommand {
        json_output,
        no_launch,
        action,
    })
}

fn ensure_no_extra_args(sub: &str, args: &[String]) -> Result<(), CliUsageError> {
    if let Some(first) = args.first() {
        return Err(CliUsageError(format!(
            "unexpected argument '{first}' for 'frosted ctl {sub}'"
        )));
    }
    Ok(())
}

fn parse_set_args(args: &[String]) -> Result<SettingsPatch, CliUsageError> {
    let mut patch = SettingsPatch::default();
    let mut any = false;
    let mut idx = 0;

    while idx < args.len() {
        let (flag, inline) = split_flag(&args[idx]);
        match flag {
            "--texture" => {
                let raw = next_value(flag, inline, args, &mut idx)?;
                let tex = FrostTexture::from_id_str(&raw.trim().to_ascii_lowercase()).ok_or_else(
                    || {
                        CliUsageError(format!(
                            "unknown texture '{raw}'. Available: {}",
                            all_texture_ids().join(", ")
                        ))
                    },
                )?;
                patch.texture = Some(tex);
                any = true;
            }
            "--blur" => {
                let raw = next_value(flag, inline, args, &mut idx)?;
                let v: u8 = raw
                    .trim()
                    .parse()
                    .map_err(|_| CliUsageError(format!("invalid blur '{raw}': expected 0..100")))?;
                if v > 100 {
                    return Err(CliUsageError(format!("blur must be 0..100, got {v}")));
                }
                patch.blur_strength = Some(v);
                any = true;
            }
            "--opacity" => {
                let raw = next_value(flag, inline, args, &mut idx)?;
                patch.opacity = Some(parse_opacity_flag(raw)?);
                any = true;
            }
            "--tint" => {
                let raw = next_value(flag, inline, args, &mut idx)?;
                let norm = normalize_hex(raw).ok_or_else(|| {
                    CliUsageError(format!(
                        "invalid tint color '{raw}': expected #RGB or #RRGGBB (e.g. #1E293B)"
                    ))
                })?;
                patch.tint_hex = Some(norm);
                any = true;
            }
            "--always-on-top" => {
                let raw = next_value(flag, inline, args, &mut idx)?;
                patch.always_on_top = Some(parse_bool_flag(flag, raw)?);
                any = true;
            }
            "--fullscreen" => {
                let raw = next_value(flag, inline, args, &mut idx)?;
                patch.fullscreen = Some(parse_bool_flag(flag, raw)?);
                any = true;
            }
            "--language" => {
                let raw = next_value(flag, inline, args, &mut idx)?;
                patch.language = Some(parse_language_str(raw).map_err(CliUsageError)?);
                any = true;
            }
            other => {
                return Err(CliUsageError(format!(
                    "unknown option '{other}' for 'frosted ctl set'"
                )));
            }
        }
        idx += 1;
    }

    if !any {
        return Err(CliUsageError(
            "'frosted ctl set' requires at least one option (e.g. --texture, --blur, --opacity, --tint)"
                .into(),
        ));
    }

    validate_appearance_patch(&patch).map_err(CliUsageError)?;
    Ok(patch)
}

fn parse_bounds_args(args: &[String]) -> Result<BoundsRequest, CliUsageError> {
    let mut bounds = BoundsRequest::default();
    let mut idx = 0;

    while idx < args.len() {
        let (flag, inline) = split_flag(&args[idx]);
        match flag {
            "--x" => {
                let raw = next_value(flag, inline, args, &mut idx)?;
                bounds.x = Some(raw.trim().parse::<i32>().map_err(|_| {
                    CliUsageError(format!("invalid --x '{raw}': expected integer pixels"))
                })?);
            }
            "--y" => {
                let raw = next_value(flag, inline, args, &mut idx)?;
                bounds.y = Some(raw.trim().parse::<i32>().map_err(|_| {
                    CliUsageError(format!("invalid --y '{raw}': expected integer pixels"))
                })?);
            }
            "--width" => {
                let raw = next_value(flag, inline, args, &mut idx)?;
                bounds.width = Some(raw.trim().parse::<u32>().map_err(|_| {
                    CliUsageError(format!("invalid --width '{raw}': expected positive integer"))
                })?);
            }
            "--height" => {
                let raw = next_value(flag, inline, args, &mut idx)?;
                bounds.height = Some(raw.trim().parse::<u32>().map_err(|_| {
                    CliUsageError(format!("invalid --height '{raw}': expected positive integer"))
                })?);
            }
            "--width-ratio" => {
                let raw = next_value(flag, inline, args, &mut idx)?;
                bounds.width_ratio = Some(parse_ratio_flag(flag, raw)?);
            }
            "--height-ratio" => {
                let raw = next_value(flag, inline, args, &mut idx)?;
                bounds.height_ratio = Some(parse_ratio_flag(flag, raw)?);
            }
            "--monitor" => {
                let raw = next_value(flag, inline, args, &mut idx)?;
                let trimmed = raw.trim();
                if let Ok(index) = trimmed.parse::<usize>() {
                    bounds.monitor = Some(MonitorSelector::Index(index));
                } else {
                    bounds.monitor = Some(MonitorSelector::Name(trimmed.to_string()));
                }
            }
            "--align" => {
                let raw = next_value(flag, inline, args, &mut idx)?;
                let anchor = ScreenAnchor::from_str_flexible(raw).ok_or_else(|| {
                    let allowed: Vec<&str> =
                        ScreenAnchor::ALL.into_iter().map(ScreenAnchor::id_str).collect();
                    CliUsageError(format!(
                        "invalid --align '{raw}'. Available: {}",
                        allowed.join(", ")
                    ))
                })?;
                bounds.align = Some(anchor);
            }
            other => {
                return Err(CliUsageError(format!(
                    "unknown option '{other}' for 'frosted ctl bounds'"
                )));
            }
        }
        idx += 1;
    }

    if bounds.is_empty() {
        return Err(CliUsageError(
            "'frosted ctl bounds' requires at least one of --x, --y, --width, --height, --width-ratio, --height-ratio, --monitor, --align"
                .into(),
        ));
    }

    Ok(bounds)
}

pub fn execute_with_backend<Out: Write, ErrOut: Write>(
    args: &[String],
    backend: &dyn ControlBackend,
    mut out: Out,
    mut err_out: ErrOut,
) -> i32 {
    let parsed = match parse_ctl_args(args) {
        Ok(cmd) => cmd,
        Err(CliUsageError(msg)) => {
            let _ = writeln!(err_out, "error: {msg}");
            return 2;
        }
    };

    match parsed.action {
        CliAction::Help => {
            let _ = write!(out, "{}", ctl_usage_text());
            0
        }
        CliAction::Status => match backend.send(&ControlRequest::GetState, false) {
            Ok(ControlResponse::Ok { data }) => {
                write_snapshot_output(&mut out, &data, parsed.json_output);
                0
            }
            Ok(ControlResponse::Err { code, message }) => {
                write_error_output(&mut out, &mut err_out, &code, &message, parsed.json_output);
                1
            }
            Err(TransportError::NotRunning(_)) => {
                if parsed.json_output {
                    let _ = writeln!(out, "{}", json!({ "running": false }));
                } else {
                    let _ = writeln!(out, "Frosted is not running.");
                }
                0
            }
            Err(err) => {
                write_error_output(
                    &mut out,
                    &mut err_out,
                    "transport_error",
                    &err.to_string(),
                    parsed.json_output,
                );
                1
            }
        },
        CliAction::Monitors => match backend.send(&ControlRequest::GetState, false) {
            Ok(ControlResponse::Ok { data }) => {
                if parsed.json_output {
                    let _ = writeln!(
                        out,
                        "{}",
                        serde_json::to_string_pretty(&data.monitors).unwrap_or_default()
                    );
                } else if data.monitors.is_empty() {
                    let _ = writeln!(out, "No monitors reported.");
                } else {
                    for m in &data.monitors {
                        let primary = if m.is_primary { " [primary]" } else { "" };
                        let name = m.name.as_deref().unwrap_or("<unnamed>");
                        let _ = writeln!(
                            out,
                            "[{}] {}{} — {}x{} phys ({}x{} logical @ {:.2}x) at ({}, {})",
                            m.index,
                            name,
                            primary,
                            m.width,
                            m.height,
                            m.logical_width,
                            m.logical_height,
                            m.scale_factor,
                            m.x,
                            m.y
                        );
                    }
                }
                0
            }
            Ok(ControlResponse::Err { code, message }) => {
                write_error_output(&mut out, &mut err_out, &code, &message, parsed.json_output);
                1
            }
            Err(TransportError::NotRunning(_)) => {
                write_error_output(
                    &mut out,
                    &mut err_out,
                    "not_running",
                    "Frosted is not running. Start Frosted or run 'frosted ctl show' first.",
                    parsed.json_output,
                );
                1
            }
            Err(err) => {
                write_error_output(
                    &mut out,
                    &mut err_out,
                    "transport_error",
                    &err.to_string(),
                    parsed.json_output,
                );
                1
            }
        },
        CliAction::Request(request) => {
            let auto_launch = request.supports_default_auto_launch() && !parsed.no_launch;
            match backend.send(&request, auto_launch) {
                Ok(ControlResponse::Ok { data }) => {
                    write_snapshot_output(&mut out, &data, parsed.json_output);
                    0
                }
                Ok(ControlResponse::Err { code, message }) => {
                    write_error_output(&mut out, &mut err_out, &code, &message, parsed.json_output);
                    1
                }
                Err(TransportError::NotRunning(_))
                    if matches!(
                        request,
                        ControlRequest::Quit
                            | ControlRequest::SetVisibility {
                                action: VisibilityAction::Hide
                            }
                    ) =>
                {
                    if parsed.json_output {
                        let _ = writeln!(
                            out,
                            "{}",
                            json!({ "running": false, "visible": false })
                        );
                    } else {
                        let _ = writeln!(out, "Frosted is not running.");
                    }
                    0
                }
                Err(err) => {
                    let code = match err {
                        TransportError::NotRunning(_) => "not_running",
                        TransportError::Timeout(_) => "timeout",
                        TransportError::InvalidResponse(_) => "invalid_response",
                        TransportError::Io(_) => "transport_error",
                    };
                    write_error_output(
                        &mut out,
                        &mut err_out,
                        code,
                        &err.to_string(),
                        parsed.json_output,
                    );
                    1
                }
            }
        }
    }
}

fn write_snapshot_output<Out: Write>(out: &mut Out, data: &ControlSnapshot, json_output: bool) {
    if json_output {
        let _ = writeln!(
            out,
            "{}",
            serde_json::to_string_pretty(data).unwrap_or_default()
        );
        return;
    }

    let s = &data.settings;
    let state_label = if !data.running {
        "stopped"
    } else if data.visible {
        "visible"
    } else {
        "hidden"
    };
    let rect_str = match data.window_rect {
        Some(r) => format!("{}x{} @ ({}, {})", r.width, r.height, r.x, r.y),
        None => format!("{}x{} logical", s.bounds.width, s.bounds.height),
    };
    let _ = writeln!(
        out,
        "Frosted [{}] · texture={} · blur={}% · opacity={:.0}% · tint={} · top={} · fullscreen={} · {}",
        state_label,
        s.texture.id_str(),
        s.blur_strength,
        s.opacity * 100.0,
        s.tint_hex,
        s.always_on_top,
        s.bounds.fullscreen,
        rect_str
    );
    for note in &data.notes {
        let _ = writeln!(out, "note: {note}");
    }
}

fn write_error_output<Out: Write, ErrOut: Write>(
    out: &mut Out,
    err_out: &mut ErrOut,
    code: &str,
    message: &str,
    json_output: bool,
) {
    if json_output {
        let _ = writeln!(
            out,
            "{}",
            json!({ "error": { "code": code, "message": message } })
        );
    } else {
        let _ = writeln!(err_out, "error ({code}): {message}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backdrop::policy::{BackdropStrategy, GnomeExtensionState, MonitorRect};
    use crate::backdrop::BackdropInfo;
    use crate::config::{AppSettings, Language, ResolvedLanguage};
    use crate::control::protocol::MonitorInfo;
    use std::cell::RefCell;

    struct MockBackend {
        calls: RefCell<Vec<(ControlRequest, bool)>>,
        reply: Result<ControlResponse, TransportError>,
    }

    impl ControlBackend for MockBackend {
        fn send(
            &self,
            request: &ControlRequest,
            auto_launch: bool,
        ) -> Result<ControlResponse, TransportError> {
            self.calls.borrow_mut().push((request.clone(), auto_launch));
            self.reply.clone()
        }
    }

    fn sample_snapshot() -> ControlSnapshot {
        ControlSnapshot {
            running: true,
            visible: true,
            position_supported: true,
            position_applied: None,
            window_rect: None,
            settings: AppSettings::default(),
            backdrop: BackdropInfo {
                has_native_compositor_blur: false,
                supports_gnome_extension: true,
                gnome_extension_state: GnomeExtensionState::Active,
                gnome_extension_update_available: false,
                strategy: BackdropStrategy::GnomeShellHost,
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
        }
        .with_presets()
    }

    fn vec_args(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn parses_set_command_with_percent_and_decimal_opacity() {
        let parsed = parse_ctl_args(&vec_args(&[
            "set",
            "--texture=cathedral",
            "--blur",
            "80",
            "--opacity",
            "60",
            "--tint",
            "#1e293b",
            "--always-on-top",
            "on",
            "--fullscreen",
            "false",
            "--language",
            "zh",
            "--json",
            "--no-launch",
        ]))
        .expect("parse set percent");

        assert!(parsed.json_output);
        assert!(parsed.no_launch);
        match parsed.action {
            CliAction::Request(ControlRequest::SetAppearance { patch }) => {
                assert_eq!(patch.texture, Some(FrostTexture::Cathedral));
                assert_eq!(patch.blur_strength, Some(80));
                assert!((patch.opacity.unwrap() - 0.60).abs() < 1e-6);
                assert_eq!(patch.tint_hex.as_deref(), Some("#1E293B"));
                assert_eq!(patch.always_on_top, Some(true));
                assert_eq!(patch.fullscreen, Some(false));
                assert_eq!(patch.language, Some(Language::Zh));
            }
            other => panic!("unexpected action: {other:?}"),
        }

        let parsed_dec =
            parse_ctl_args(&vec_args(&["set", "--opacity", "0.6"])).expect("parse set decimal");
        match parsed_dec.action {
            CliAction::Request(ControlRequest::SetAppearance { patch }) => {
                assert!((patch.opacity.unwrap() - 0.60).abs() < 1e-6);
            }
            other => panic!("unexpected action: {other:?}"),
        }
    }

    #[test]
    fn parses_all_remaining_subcommands_and_bounds_ratios() {
        assert_eq!(
            parse_ctl_args(&vec_args(&["status"])).unwrap().action,
            CliAction::Status
        );
        assert_eq!(
            parse_ctl_args(&vec_args(&["monitors"])).unwrap().action,
            CliAction::Monitors
        );
        assert_eq!(
            parse_ctl_args(&vec_args(&["hide"])).unwrap().action,
            CliAction::Request(ControlRequest::SetVisibility {
                action: VisibilityAction::Hide
            })
        );
        assert_eq!(
            parse_ctl_args(&vec_args(&["toggle"])).unwrap().action,
            CliAction::Request(ControlRequest::SetVisibility {
                action: VisibilityAction::Toggle
            })
        );
        assert_eq!(
            parse_ctl_args(&vec_args(&["reset"])).unwrap().action,
            CliAction::Request(ControlRequest::ResetAppearance)
        );
        assert_eq!(
            parse_ctl_args(&vec_args(&["quit"])).unwrap().action,
            CliAction::Request(ControlRequest::Quit)
        );

        let parsed = parse_ctl_args(&vec_args(&[
            "bounds",
            "--monitor",
            "1",
            "--align",
            "right-half",
            "--width-ratio",
            "0.4",
            "--height-ratio",
            "0.75",
        ]))
        .expect("parse bounds");

        match parsed.action {
            CliAction::Request(ControlRequest::SetBounds { bounds }) => {
                assert_eq!(bounds.monitor, Some(MonitorSelector::Index(1)));
                assert_eq!(bounds.align, Some(ScreenAnchor::RightHalf));
                assert!((bounds.width_ratio.unwrap() - 0.4).abs() < 1e-6);
                assert!((bounds.height_ratio.unwrap() - 0.75).abs() < 1e-6);
            }
            other => panic!("unexpected action: {other:?}"),
        }
    }

    #[test]
    fn rejects_invalid_texture_and_empty_set_with_exit_code_2() {
        let backend = MockBackend {
            calls: RefCell::new(vec![]),
            reply: Ok(ControlResponse::ok(sample_snapshot())),
        };
        let mut out = Vec::new();
        let mut err = Vec::new();
        let code = execute_with_backend(
            &vec_args(&["set", "--texture", "nonexistent"]),
            &backend,
            &mut out,
            &mut err,
        );
        assert_eq!(code, 2);
        assert!(String::from_utf8_lossy(&err).contains("unknown texture"));
        assert!(backend.calls.borrow().is_empty());

        let code2 = execute_with_backend(&vec_args(&["set"]), &backend, &mut out, &mut err);
        assert_eq!(code2, 2);
    }

    #[test]
    fn status_and_monitors_and_quit_when_not_running() {
        let backend = MockBackend {
            calls: RefCell::new(vec![]),
            reply: Err(TransportError::NotRunning("not running".into())),
        };
        let mut out = Vec::new();
        let mut err = Vec::new();
        let code = execute_with_backend(
            &vec_args(&["status", "--json"]),
            &backend,
            &mut out,
            &mut err,
        );
        assert_eq!(code, 0);
        let parsed: serde_json::Value =
            serde_json::from_slice(&out).expect("valid json status");
        assert_eq!(parsed["running"], false);
        assert!(!backend.calls.borrow()[0].1);

        out.clear();
        let quit_code =
            execute_with_backend(&vec_args(&["quit", "--json"]), &backend, &mut out, &mut err);
        assert_eq!(quit_code, 0);

        out.clear();
        let mon_code = execute_with_backend(
            &vec_args(&["monitors", "--json"]),
            &backend,
            &mut out,
            &mut err,
        );
        assert_eq!(mon_code, 1);
    }

    #[test]
    fn json_output_stays_flat_even_when_notes_are_present() {
        let mut snap = sample_snapshot();
        snap.position_supported = false;
        snap.position_applied = Some(false);
        snap.notes.push("native Wayland note".into());

        let backend = MockBackend {
            calls: RefCell::new(vec![]),
            reply: Ok(ControlResponse::ok(snap)),
        };
        let mut out = Vec::new();
        let mut err = Vec::new();
        let code = execute_with_backend(
            &vec_args(&["show", "--no-launch", "--json"]),
            &backend,
            &mut out,
            &mut err,
        );
        assert_eq!(code, 0);
        assert!(!backend.calls.borrow()[0].1);
        let parsed: serde_json::Value = serde_json::from_slice(&out).expect("flat json");
        assert_eq!(parsed["running"], true);
        assert_eq!(parsed["position_applied"], false);
        assert_eq!(parsed["notes"][0], "native Wayland note");
    }
}
