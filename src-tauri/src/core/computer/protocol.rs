//! Map a model `cua` call onto the Windows helper request and its reply.

pub(super) use super::prepare::split_call;

use std::collections::{HashMap, HashSet};

use base64::Engine;
use serde_json::{json, Value};

use super::consent::{ask_app, ask_system_input, denied, load_always, save_always, AppPermit};
use crate::core::tools::context::ToolContext;
use crate::core::tools::error::ToolError;

#[derive(Clone)]
pub(super) struct Frame {
    pub(super) width: f64,
    pub(super) height: f64,
    pub(super) image: Option<(f64, f64)>,
}

pub struct Desktop {
    frames: HashMap<(String, String), Frame>,
    admitted: HashSet<String>,
    session_grants: HashMap<String, HashSet<String>>,
    session_denies: HashMap<String, HashSet<String>>,
    always: HashSet<String>,
    system_input: HashMap<String, bool>,
}

pub enum Outcome {
    Text(String),
    Launch(String),
}

impl Desktop {
    pub fn new() -> Self {
        Self {
            frames: HashMap::new(),
            admitted: HashSet::new(),
            session_grants: HashMap::new(),
            session_denies: HashMap::new(),
            always: load_always(),
            system_input: HashMap::new(),
        }
    }

    /// Drop handles that belonged to a closed helper connection.
    pub fn reset_connection(&mut self) {
        self.frames.clear();
        self.admitted.clear();
    }

    pub fn ensure_admitted(&self, method: &str, params: &Value) -> Result<(), ToolError> {
        let Some(handle) = params["appHandle"].as_str() else {
            return Ok(());
        };
        if self.admitted.contains(handle) || method == "getApp" {
            return Ok(());
        }
        Err(ToolError::new(
            "APP_ACCESS_REQUIRED: Select the application with getApp before reading or controlling it",
        ))
    }

    /// Keep `useSystemInput` only after this session allows real mouse and keyboard input.
    pub fn authorize_input(
        &mut self,
        ctx: Option<&ToolContext>,
        method: &str,
        mut params: Value,
    ) -> Result<Value, ToolError> {
        let wants = params["useSystemInput"] == true
            && matches!(
                method,
                "mouseMove" | "toggleMouse" | "click" | "drag" | "pressKey" | "sendKeyEvent"
            );
        if let Some(object) = params.as_object_mut() {
            object.remove("useSystemInput");
        }
        if !wants || params["direction"] == "up" {
            return Ok(params);
        }
        let Some(ctx) = ctx else {
            return Err(ToolError::new(
                "SYSTEM_INPUT_DENIED: System mouse and keyboard input needs a user session",
            ));
        };
        let session = ctx.root_session_id().to_string();
        let allowed = if let Some(known) = self.system_input.get(&session).copied() {
            known
        } else if ctx.subagent_depth > 0 {
            false
        } else {
            let allowed = ask_system_input(ctx)?;
            self.system_input.insert(session, allowed);
            allowed
        };
        if !allowed {
            return Err(ToolError::new(
                "SYSTEM_INPUT_DENIED: System mouse and keyboard input is off for this session",
            ));
        }
        params["useSystemInput"] = json!(true);
        Ok(params)
    }

    pub fn prepare(&self, method: &str, params: &Value) -> Result<Value, ToolError> {
        super::prepare::native_params(self, method, params)
    }

    pub(super) fn frame(&self, app: &str, window: &str) -> Option<&Frame> {
        self.frames
            .get(&(app.to_string(), window.to_string()))
            .filter(|frame| frame.width > 0.0 && frame.height > 0.0)
    }

    #[cfg(test)]
    pub(super) fn insert_frame(
        &mut self,
        app: &str,
        window: &str,
        width: f64,
        height: f64,
        image: Option<(f64, f64)>,
    ) {
        self.frames.insert(
            (app.into(), window.into()),
            Frame {
                width,
                height,
                image,
            },
        );
    }

    pub fn finish(
        &mut self,
        ctx: Option<&ToolContext>,
        method: &str,
        params: &Value,
        mut result: Value,
    ) -> Result<Outcome, ToolError> {
        match method {
            "getApp" => self.finish_app(ctx, result),
            "launchApp" => Ok(Outcome::Text(app_summary(&result).to_string())),
            "listApps" | "findApps" => {
                if let Some(rows) = result.as_array_mut() {
                    for row in rows {
                        if let Some(object) = row.as_object_mut() {
                            object.remove("pid");
                        }
                    }
                }
                Ok(Outcome::Text(result.to_string()))
            }
            "getCapabilities" => {
                result["platform"] = json!("windows");
                result["systemInput"] = json!(true);
                result["methods"] = json!([
                    "getCapabilities",
                    "listApps",
                    "findApps",
                    "getApp",
                    "launchApp",
                    "activate",
                    "show",
                    "listWindows",
                    "getState",
                    "listActions",
                    "getActionSchema",
                    "performAction",
                    "invoke",
                    "mouseMove",
                    "toggleMouse",
                    "click",
                    "setValue",
                    "selectText",
                    "typeText",
                    "paste",
                    "pressKey",
                    "sendKeyEvent",
                    "scroll",
                    "drag",
                    "screenshot"
                ]);
                result["appLevelAccessibility"] = json!(false);
                result["keyboard"] = json!(["window"]);
                result["browser"] = json!(false);
                result["coordinateSpace"] = json!("screenshot-pixels");
                Ok(Outcome::Text(result.to_string()))
            }
            "listWindows" => {
                let app = params["appHandle"].as_str().unwrap_or_default().to_string();
                self.observe_windows(Some(app.as_str()), &result);
                Ok(Outcome::Text(result.to_string()))
            }
            "getState" => {
                let app = result["appHandle"].as_str().unwrap_or_default().to_string();
                let windows = result.get("windows").cloned().unwrap_or(Value::Null);
                self.observe_windows(Some(app.as_str()), &windows);
                Ok(Outcome::Text(result.to_string()))
            }
            "screenshot" => self.finish_screenshot(params, result),
            "activate" => {
                if let Some(object) = result.as_object_mut() {
                    object.remove("windowId");
                }
                Ok(Outcome::Text(result.to_string()))
            }
            _ => Ok(Outcome::Text(result.to_string())),
        }
    }

    fn finish_app(
        &mut self,
        ctx: Option<&ToolContext>,
        result: Value,
    ) -> Result<Outcome, ToolError> {
        let handle = text(&result, "appHandle")?;
        let name = result["name"].as_str().unwrap_or("application").to_string();
        let auth = result["authorization"]["id"]
            .as_str()
            .unwrap_or("")
            .to_string();
        self.consent(ctx, &handle, &auth, &name)?;
        if result["running"] == true {
            Ok(Outcome::Text(app_summary(&result).to_string()))
        } else {
            Ok(Outcome::Launch(handle))
        }
    }

    fn consent(
        &mut self,
        ctx: Option<&ToolContext>,
        handle: &str,
        auth: &str,
        name: &str,
    ) -> Result<(), ToolError> {
        let key = if auth.is_empty() {
            format!("handle:{handle}")
        } else {
            auth.to_string()
        };
        if self.always.contains(&key) {
            self.admitted.insert(handle.to_string());
            return Ok(());
        }
        let Some(ctx) = ctx else {
            return Err(ToolError::new(
                "APP_APPROVAL_UNAVAILABLE: Application approval needs a user session",
            ));
        };
        let session = ctx.root_session_id().to_string();
        if self
            .session_grants
            .get(&session)
            .is_some_and(|set| set.contains(&key))
        {
            self.admitted.insert(handle.to_string());
            return Ok(());
        }
        if self
            .session_denies
            .get(&session)
            .is_some_and(|set| set.contains(&key))
        {
            return Err(denied(name));
        }
        if ctx.subagent_depth > 0 {
            return Err(ToolError::new(
                "APP_APPROVAL_UNAVAILABLE: Ask the root conversation to approve this application",
            ));
        }
        match ask_app(ctx, name)? {
            Some(AppPermit::Once) => {
                self.session_grants.entry(session).or_default().insert(key);
            }
            Some(AppPermit::Always) if !auth.is_empty() => {
                self.always.insert(key);
                save_always(&self.always);
            }
            Some(AppPermit::Always) => {
                self.session_grants.entry(session).or_default().insert(key);
            }
            _ => {
                self.session_denies.entry(session).or_default().insert(key);
                return Err(denied(name));
            }
        }
        self.admitted.insert(handle.to_string());
        Ok(())
    }

    fn finish_screenshot(
        &mut self,
        params: &Value,
        mut result: Value,
    ) -> Result<Outcome, ToolError> {
        let encoded = result
            .as_object_mut()
            .and_then(|object| object.remove("data"))
            .and_then(|value| value.as_str().map(str::to_owned))
            .ok_or_else(|| ToolError::new("NATIVE_PROTOCOL: Screenshot is missing image data"))?;
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(encoded)
            .map_err(|err| ToolError::new(format!("NATIVE_PROTOCOL: Invalid screenshot: {err}")))?;
        let dir = crate::core::tools::memory::user_data_dir()
            .join("computer")
            .join("captures");
        std::fs::create_dir_all(&dir).map_err(|err| ToolError::new(err.to_string()))?;
        let path = dir.join(format!("shot-{}.png", uuid::Uuid::new_v4()));
        std::fs::write(&path, bytes).map_err(|err| ToolError::new(err.to_string()))?;
        let app = params["appHandle"]
            .as_str()
            .or_else(|| result["appHandle"].as_str())
            .unwrap_or_default()
            .to_string();
        let window = text(&result, "windowId")?;
        let bounds = &result["bounds"];
        let width = number(bounds, "width").unwrap_or(0.0);
        let height = number(bounds, "height").unwrap_or(0.0);
        let image = (
            result["pixelWidth"].as_f64().unwrap_or(width),
            result["pixelHeight"].as_f64().unwrap_or(height),
        );
        if !app.is_empty() && width > 0.0 && height > 0.0 {
            self.frames.insert(
                (app, window),
                Frame {
                    width,
                    height,
                    image: Some(image),
                },
            );
        }
        result["coordinateSpace"] = json!("screenshot-pixels");
        let shown = format!(
            "![image](path:{})",
            path.to_string_lossy().replace('\\', "/")
        );
        Ok(Outcome::Text(format!("{result}\n{shown}")))
    }

    fn observe_windows(&mut self, app: Option<&str>, windows: &Value) {
        let Some(rows) = windows.as_array() else {
            return;
        };
        let app = app.map(str::to_owned).or_else(|| {
            rows.first()
                .and_then(|row| row["appHandle"].as_str())
                .map(str::to_owned)
        });
        let Some(app) = app else {
            return;
        };
        let mut seen = HashSet::new();
        for row in rows {
            let Some(window) = row["windowId"].as_str() else {
                continue;
            };
            seen.insert(window.to_string());
            let width = number(&row["bounds"], "width").unwrap_or(0.0);
            let height = number(&row["bounds"], "height").unwrap_or(0.0);
            if width <= 0.0 || height <= 0.0 {
                continue;
            }
            let key = (app.clone(), window.to_string());
            let image = self.frames.get(&key).and_then(|frame| {
                if frame.width == width && frame.height == height {
                    frame.image
                } else {
                    None
                }
            });
            self.frames.insert(
                key,
                Frame {
                    width,
                    height,
                    image,
                },
            );
        }
        self.frames
            .retain(|(owner, window), _| owner != &app || seen.contains(window));
    }
}

/// The banner is for actions the person can see take the screen: raising a window, launching an app, or the real mouse and keyboard.
pub(super) fn uses_foreground(method: &str, params: &Value) -> bool {
    method == "activate"
        || method == "launchApp"
        || (params["useSystemInput"] == true
            && matches!(
                method,
                "mouseMove" | "toggleMouse" | "click" | "drag" | "pressKey" | "sendKeyEvent"
            ))
}

fn app_summary(result: &Value) -> Value {
    json!({
        "appHandle": result["appHandle"],
        "name": result["name"],
        "running": result["running"],
    })
}

pub(super) fn text(value: &Value, key: &str) -> Result<String, ToolError> {
    value[key]
        .as_str()
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| ToolError::new(format!("INVALID_ARGUMENT: {key} is required")))
}

pub(super) fn number(value: &Value, key: &str) -> Option<f64> {
    value[key].as_f64()
}

#[cfg(test)]
mod tests {
    use super::uses_foreground;
    use serde_json::json;

    #[test]
    fn banner_follows_foreground_actions_only() {
        assert!(!uses_foreground("screenshot", &json!({})));
        assert!(!uses_foreground("getState", &json!({})));
        assert!(!uses_foreground("invoke", &json!({})));
        assert!(!uses_foreground("show", &json!({})));
        assert!(!uses_foreground("click", &json!({})));
        assert!(uses_foreground("click", &json!({"useSystemInput": true})));
        assert!(uses_foreground(
            "pressKey",
            &json!({"useSystemInput": true})
        ));
        assert!(uses_foreground("activate", &json!({})));
        assert!(uses_foreground("launchApp", &json!({})));
    }
}
