//! Normalize model arguments before they reach the Windows helper.

use serde_json::{json, Value};

use super::protocol::{text, Desktop};
use crate::core::tools::error::ToolError;

const MAX_CLICK_HOLD_MS: u64 = 5000;

pub(super) fn split_call(args: &Value) -> Result<(String, Value), ToolError> {
    let method = args["method"]
        .as_str()
        .map(canonical)
        .ok_or_else(|| ToolError::new("INVALID_ARGUMENT: method is required"))?;
    let params = match &args["params"] {
        Value::Object(_) => args["params"].clone(),
        Value::Null => {
            let mut copy = args.clone();
            if let Some(object) = copy.as_object_mut() {
                object.remove("method");
            }
            if copy == Value::Null {
                json!({})
            } else {
                copy
            }
        }
        _ => return Err(ToolError::new("INVALID_ARGUMENT: params must be an object")),
    };
    if !params.is_object() {
        return Err(ToolError::new("INVALID_ARGUMENT: params must be an object"));
    }
    Ok((method, params))
}

pub(super) fn native_params(
    desktop: &Desktop,
    method: &str,
    params: &Value,
) -> Result<Value, ToolError> {
    let mut native = filter(method, params)?;
    if params.get("x").is_some() || params.get("fromX").is_some() {
        convert_point(desktop, params, &mut native)?;
    }
    match method {
        "findApps" => {
            let query = native.get("query").cloned().unwrap_or(Value::Null);
            let unlimited = query.is_null() || query.as_str().is_some_and(|text| text.is_empty());
            native["maxAppMatches"] = json!(if unlimited { 1000 } else { 20 });
        }
        "getState" => {
            default_limit(&mut native, "maxElements", 2000);
            default_limit(&mut native, "maxDepth", 25);
        }
        "paste" => {
            native["maxClipboardBytes"] = json!(32 * 1024 * 1024);
            native["pasteReadTimeoutMs"] = json!(60_000);
            native["maxElements"] = json!(2000);
            native["maxDepth"] = json!(25);
        }
        "drag" => {
            native["durationMs"] = json!(400);
            native["steps"] = json!(20);
        }
        "click" => {
            if native["holdMs"]
                .as_u64()
                .is_some_and(|ms| ms > MAX_CLICK_HOLD_MS)
            {
                return Err(ToolError::new(
                    "INVALID_ARGUMENT: holdMs exceeds 5000 milliseconds",
                ));
            }
        }
        _ => {}
    }
    Ok(native)
}

fn canonical(method: &str) -> String {
    match method {
        "getAccessibilityTree" | "getTree" => "getState".into(),
        "getScreenshot" | "capture" => "screenshot".into(),
        "getWindows" => "listWindows".into(),
        other => other.to_string(),
    }
}

fn filter(method: &str, params: &Value) -> Result<Value, ToolError> {
    let allowed = allowed_keys(method);
    let mut native = serde_json::Map::new();
    if let Some(object) = params.as_object() {
        for (key, value) in object {
            if key == "relative" || key == "useSystemInput" {
                continue;
            }
            if allowed.iter().any(|name| *name == key) {
                native.insert(key.clone(), value.clone());
            }
        }
    }
    if params["useSystemInput"] == true && allowed.contains(&"useSystemInput") {
        native.insert("useSystemInput".into(), json!(true));
    }
    Ok(Value::Object(native))
}

fn allowed_keys(method: &str) -> &'static [&'static str] {
    match method {
        "getCapabilities" | "listApps" => &[],
        "findApps" => &["query", "maxAppMatches"],
        "getApp" => &["selector"],
        "launchApp" | "activate" | "listWindows" => &["appHandle"],
        "show" | "screenshot" => &["appHandle", "windowId"],
        "getState" => &[
            "appHandle",
            "windowId",
            "includeMenus",
            "details",
            "showDiff",
            "maxElements",
            "maxDepth",
        ],
        "listActions" | "invoke" => &["appHandle", "windowId", "snapshotId", "elementId"],
        "getActionSchema" => &["action"],
        "performAction" => &[
            "appHandle",
            "windowId",
            "snapshotId",
            "elementId",
            "action",
            "argument",
        ],
        "setValue" => &["appHandle", "windowId", "snapshotId", "elementId", "value"],
        "selectText" => &[
            "appHandle",
            "windowId",
            "snapshotId",
            "elementId",
            "text",
            "prefix",
            "suffix",
            "selectionType",
        ],
        "typeText" => &["appHandle", "windowId", "text"],
        "paste" => &[
            "appHandle",
            "windowId",
            "text",
            "format",
            "maxClipboardBytes",
            "pasteReadTimeoutMs",
            "maxElements",
            "maxDepth",
        ],
        "pressKey" => &[
            "appHandle",
            "windowId",
            "key",
            "modifiers",
            "useSystemInput",
        ],
        "sendKeyEvent" => &[
            "appHandle",
            "windowId",
            "key",
            "direction",
            "modifiers",
            "useSystemInput",
        ],
        "toggleMouse" => &[
            "appHandle",
            "windowId",
            "mouseButton",
            "direction",
            "useSystemInput",
        ],
        "mouseMove" | "click" | "scroll" => &[
            "appHandle",
            "windowId",
            "snapshotId",
            "elementId",
            "x",
            "y",
            "mouseButton",
            "modifiers",
            "clickCount",
            "holdMs",
            "deltaLinesX",
            "deltaLinesY",
            "useSystemInput",
        ],
        "drag" => &[
            "appHandle",
            "windowId",
            "snapshotId",
            "mouseButton",
            "modifiers",
            "fromX",
            "fromY",
            "toX",
            "toY",
            "durationMs",
            "steps",
            "useSystemInput",
        ],
        _ => &[],
    }
}

fn convert_point(desktop: &Desktop, params: &Value, native: &mut Value) -> Result<(), ToolError> {
    let app = text(params, "appHandle")?;
    let window = text(params, "windowId")?;
    let frame = desktop.frame(&app, &window).ok_or_else(|| {
        ToolError::new("STALE_SNAPSHOT: Read fresh window state before coordinate input")
    })?;
    let relative = params["relative"] == true;
    if !relative && frame.image.is_none() {
        return Err(ToolError::new(
            "SCREENSHOT_REQUIRED: Take a fresh screenshot before using absolute pixel coordinates",
        ));
    }
    let convert = |value: f64, axis: f64, pixels: f64| -> Result<f64, ToolError> {
        if relative {
            return Ok((value / 1000.0 * axis).min((axis - 1.0).max(0.0)));
        }
        if value < 0.0 || value >= pixels {
            return Err(ToolError::new(
                "INVALID_ARGUMENT: Coordinate is outside the latest screenshot",
            ));
        }
        Ok(value * axis / pixels)
    };
    let (pixels_x, pixels_y) = frame.image.unwrap_or((frame.width, frame.height));
    let number = super::protocol::number;
    if params.get("x").is_some() {
        native["x"] = json!(convert(
            number(params, "x").unwrap_or(0.0),
            frame.width,
            pixels_x
        )?);
        native["y"] = json!(convert(
            number(params, "y").unwrap_or(0.0),
            frame.height,
            pixels_y
        )?);
    } else {
        native["fromX"] = json!(convert(
            number(params, "fromX").unwrap_or(0.0),
            frame.width,
            pixels_x
        )?);
        native["fromY"] = json!(convert(
            number(params, "fromY").unwrap_or(0.0),
            frame.height,
            pixels_y
        )?);
        native["toX"] = json!(convert(
            number(params, "toX").unwrap_or(0.0),
            frame.width,
            pixels_x
        )?);
        native["toY"] = json!(convert(
            number(params, "toY").unwrap_or(0.0),
            frame.height,
            pixels_y
        )?);
    }
    Ok(())
}

fn default_limit(native: &mut Value, key: &str, fallback: u64) {
    if native.get(key).and_then(Value::as_u64).is_none() {
        native[key] = json!(fallback);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scales_screenshot_pixels_into_window_pixels() {
        let mut desktop = Desktop::new();
        desktop.insert_frame("app", "win", 200.0, 100.0, Some((100.0, 50.0)));
        let params = json!({"appHandle":"app","windowId":"win","x":50,"y":25,"mouseButton":"left"});
        let native = desktop.prepare("click", &params).unwrap();
        assert_eq!(native["x"], 100.0);
        assert_eq!(native["y"], 50.0);
        assert!(native.get("relative").is_none());
    }

    #[test]
    fn rejects_absolute_points_before_a_screenshot() {
        let mut desktop = Desktop::new();
        desktop.insert_frame("app", "win", 10.0, 10.0, None);
        let params = json!({"appHandle":"app","windowId":"win","x":1,"y":1});
        let error = desktop.prepare("click", &params).unwrap_err();
        assert!(error.to_string().contains("SCREENSHOT_REQUIRED"));
    }

    #[test]
    fn aliases_tree_and_screenshot_names() {
        let (method, _) =
            split_call(&json!({"method":"getAccessibilityTree","params":{}})).unwrap();
        assert_eq!(method, "getState");
        let (method, _) = split_call(&json!({"method":"getScreenshot","params":{}})).unwrap();
        assert_eq!(method, "screenshot");
    }
}
