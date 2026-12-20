//! Generate images via `POST /v1/images/generations` (`gpt-image-2`).

use std::path::PathBuf;

use serde_json::{json, Value};
use tauri::Manager;

use crate::core::ai::image_gen::{
    decode_image_source, generate_images_blocking, normalize_count, normalize_quality,
    normalize_size, ImageGenRequest, DEFAULT_IMAGE_MODEL,
};
use crate::core::chat::limits::truncate_chars;
use crate::core::tools::context::{Tool, ToolContext};
use crate::core::tools::error::ToolError;
use crate::services::settings_store;

pub(crate) mod batch;
pub(super) struct GenerateImageTool;

impl Tool for GenerateImageTool {
    fn name(&self) -> &str {
        "generate_image"
    }

    fn description(&self) -> &str {
        "Generate an image from a text prompt using the configured image model (default gpt-image-2). \
When a reference image is attached (composer image or a style template example), this becomes image-to-image via Images edits. \
Saves PNG files locally. The chat UI renders them; do not repeat the image in your reply. \
`n` greater than 1 issues that many separate image requests (hosts typically allow only one image per call). \
For different images (e.g. four seasonal cat wallpapers), use ONE call with prompts, one object per scene. Use prompt for a single scene. \
Use when the user asks to draw, illustrate, design, or generate a picture. \
Requires a provider configured under Settings → Image whose Base URL is the Images API (official example: https://api.openai.com/v1), not a chat provider."
    }

    fn parameters_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "prompt": {
                    "type": "string",
                    "description": "Detailed description of the image to generate. Include subject, composition, style, lighting, and any on-image text."
                },
                "prompts": {
                    "type":"array","minItems":1,"maxItems":10,
                    "description":"One image per entry, sharing style, quality and reference. Omit n and top-level prompt.",
                    "items":{"type":"object","properties":{
                        "prompt":{"type":"string","minLength":1},
                        "size":{"type":"string","description":"Optional per-image WxH override"}
                    },"required":["prompt"]}
                },
                "style":{"type":"string","description":"Optional common visual style for all prompts."},
                "size": {
                    "type": "string",
                    "description": "Width x height, e.g. 1024x1024, 1024x1536, 1536x1024, or auto. Default 1024x1024."
                },
                "quality": {
                    "type": "string",
                    "enum": ["auto", "low", "medium", "high"],
                    "description": "Rendering quality. Default auto."
                },
                "n": {
                    "type": "integer",
                    "minimum": 1,
                    "maximum": 4,
                    "description": "How many images to generate (1–4). Default 1."
                },
                "image": {
                    "type": "string",
                    "description": "Optional local path or path: URI of a reference image for image-to-image. Image mode already supplies composer attachments and style-template examples; only set this to override."
                }
            },
            "required": []
        })
    }

    fn read_only(&self) -> bool {
        false
    }

    fn execute(&self, ctx: &ToolContext, args: Value) -> Result<String, ToolError> {
        ctx.ensure_not_cancelled()?;
        let options = crate::core::tools::image_mode::image_mode_options(ctx.root_session_id());
        let jobs = batch::jobs(&args, options.as_ref())?;
        let mut sources: Vec<String> = Vec::new();
        if let Some(path) = args["image"]
            .as_str()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            sources.push(path.to_string());
        }

        if let Some(options) = options {
            for src in options.reference_images {
                if !sources.iter().any(|item| item == &src) {
                    sources.push(src);
                }
            }
        }
        sources.truncate(4);

        let mut reference_images = Vec::new();
        for src in &sources {
            match decode_image_source(src) {
                Ok(bytes) => reference_images.push(bytes),
                Err(error) => tracing::warn!(error = %error, "skipping reference image"),
            }
        }
        if !sources.is_empty() && reference_images.is_empty() {
            return Err(ToolError::new(
                "could not read any reference image for image-to-image",
            ));
        }

        let app = ctx
            .app_handle
            .clone()
            .ok_or_else(|| ToolError::new("app handle unavailable"))?;
        let settings = settings_store::get_settings(&app).map_err(|error| ToolError::new(error))?;
        let model = if settings.image_model.trim().is_empty() {
            DEFAULT_IMAGE_MODEL.to_string()
        } else {
            settings.image_model.trim().to_string()
        };
        if args.get("prompts").is_some() {
            return batch::run(ctx, jobs, model, reference_images, settings);
        }
        let request = jobs[0].request(&model, reference_images);
        let images = crate::runtime::isolated::run_isolated({
            let req = request.clone();
            move || generate_images_blocking(&settings, &req)
        })
        .map_err(ToolError::new)?;
        ctx.ensure_not_cancelled()?;
        let (mut lines, structured) = save_images(&app, Some(ctx), &request, images)?;
        lines.push(format!("```anya-images\n{structured}\n```"));
        Ok(lines.join("\n"))
    }
}

fn save_images(
    app: &tauri::AppHandle,
    context: Option<&ToolContext>,
    request: &ImageGenRequest,
    images: Vec<crate::core::ai::image_gen::GeneratedImage>,
) -> Result<(Vec<String>, Value), ToolError> {
    let model = &request.model;
    let prompt = &request.prompt;
    let reference_count = request.reference_images.len();
    if images.is_empty() {
        return Err(ToolError::new("image provider returned no images"));
    }

    let durable_dir = durable_output_dir(&app)?;
    std::fs::create_dir_all(&durable_dir).map_err(|e| ToolError::new(e.to_string()))?;
    let workspace_dir = context.and_then(workspace_output_dir);

    let size_norm = &request.size;
    let quality_norm = &request.quality;
    let mut lines = vec![format!(
        "Generated {} image{} with {model} ({}, {}){}.",
        images.len(),
        if images.len() == 1 { "" } else { "s" },
        size_norm,
        quality_norm,
        if reference_count == 0 {
            String::new()
        } else {
            format!(
                " from {reference_count} reference image{}",
                if reference_count == 1 { "" } else { "s" }
            )
        }
    )];
    // Image mode exposes only the generator. Deliver its own outputs through
    // the normal authorized sharing tool without exposing a general file tool.
    let phone = context.filter(|ctx| {
        crate::core::tools::image_mode::is_image_mode(ctx.root_session_id())
            && crate::core::chat::session_origin::shared_session_origin_store()
                .recipient(&ctx.assistant_message_id)
                .is_some()
    });
    let mut structured_images = Vec::with_capacity(images.len());
    for (index, image) in images.iter().enumerate() {
        let stem = unique_stem(index);
        let file_name = format!("{stem}.{}", image.extension);
        let durable_path = durable_dir.join(&file_name);
        std::fs::write(&durable_path, &image.bytes)
            .map_err(|e| ToolError::new(format!("failed to save image: {e}")))?;
        let display = durable_path.display().to_string();
        if let Some(workspace_dir) = workspace_dir.as_ref() {
            if let Err(error) = std::fs::create_dir_all(workspace_dir)
                .and_then(|_| std::fs::copy(&durable_path, workspace_dir.join(&file_name)))
            {
                tracing::warn!("could not copy generated image into workspace: {error}");
            } else {
                lines.push(format!(
                    "Workspace copy: {}",
                    workspace_dir.join(&file_name).display()
                ));
            }
        }
        if let Some(ctx) = phone {
            ctx.ensure_not_cancelled()?;
            let result = app
                .try_state::<crate::app_state::AppState>()
                .ok_or_else(|| ToolError::new("Phone sharing unavailable"))
                .and_then(|state| {
                    state.core.tools().registry().execute(
                        ctx,
                        "share_to_companion",
                        json!({"path": display}),
                    )
                });
            match result {
                    Ok(_) => lines.push(format!("Delivered {file_name} to the requesting phone.")),
                    Err(error) => lines.push(format!(
                        "Image saved, but phone delivery failed for {file_name}: {error}. Report this in the final reply."
                    )),
                }
        }
        let alt = image
            .revised_prompt
            .as_deref()
            .unwrap_or(&prompt)
            .replace(['\n', '\r'], " ");
        let alt = truncate_chars(&alt, 120);
        lines.push(format!("Saved: {display}"));
        lines.push(format!("![{alt}](path:{display})"));
        let revised = image
            .revised_prompt
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty() && *value != prompt.trim())
            .map(|value| value.to_string());
        if let Some(revised) = revised.as_deref() {
            lines.push(format!("Revised prompt: {}", truncate_chars(revised, 400)));
        }
        structured_images.push(json!({
            "path": display,
            "revised_prompt": revised,
        }));
    }
    if phone.is_some() {
        lines.push("Summarize the image and its delivery status. Do not regenerate it.".into());
    } else {
        lines.push(
            "The chat already displays this image. Write a short text caption only. Do not paste the markdown image, the file path, or base64, and do not call generate_image again for this request."
                .into(),
        );
    }
    // Machine-readable trailer for the UI; markdown above stays for the model.
    let structured = json!({
        "version": 1,
        "model": model,
        "size": size_norm,
        "quality": quality_norm,
        "images": structured_images,
    });
    Ok((lines, structured))
}

// Accept inline PNGs only. Mask transparency marks the editable pixels.
fn composite_region(original: &[u8], mask: &[u8], result: &[u8]) -> Result<Vec<u8>, String> {
    let decode = |bytes: &[u8]| {
        image::load_from_memory(bytes)
            .map_err(|e| e.to_string())
            .map(|img| img.into_rgba8())
    };
    let mut base = decode(original)?;
    let mask = decode(mask)?;
    let mut edited = decode(result)?;
    if edited.dimensions() != base.dimensions() {
        edited = image::imageops::resize(
            &edited,
            base.width(),
            base.height(),
            image::imageops::FilterType::Lanczos3,
        );
    }
    for ((dst, src), m) in base.pixels_mut().zip(edited.pixels()).zip(mask.pixels()) {
        let keep = m[3] as u32;
        for c in 0..4 {
            dst[c] = ((dst[c] as u32 * keep + src[c] as u32 * (255 - keep) + 127) / 255) as u8;
        }
    }
    let mut out = std::io::Cursor::new(Vec::new());
    base.write_to(&mut out, image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    Ok(out.into_inner())
}

#[test]
fn region_mask_preserves_opaque_and_replaces_transparent_pixels() {
    let png = |alpha: [u8; 3], value: u8| {
        let img = image::RgbaImage::from_fn(3, 1, |x, _| {
            image::Rgba([value, value, value, alpha[x as usize]])
        });
        let mut out = std::io::Cursor::new(Vec::new());
        img.write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    };
    let bytes = composite_region(
        &png([255; 3], 0),
        &png([255, 128, 0], 0),
        &png([255; 3], 255),
    )
    .unwrap();
    let image = image::load_from_memory(&bytes).unwrap().into_rgba8();
    assert_eq!(
        image.pixels().map(|p| p[0]).collect::<Vec<_>>(),
        [0, 127, 255]
    );
}

fn region_png(data: &str) -> Result<Vec<u8>, String> {
    if !data.starts_with("data:image/png;base64,") {
        return Err("Expected an inline PNG".into());
    }
    decode_image_source(data)
}

#[tauri::command]
pub(crate) async fn edit_image_region(
    app: tauri::AppHandle,
    original: String,
    mask: String,
    instruction: String,
    compatibility: bool,
) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let settings = settings_store::get_settings(&app)?;
        let original = region_png(&original)?;
        let mask = region_png(&mask)?;
        let dimensions = |bytes: &[u8]| {
            image::ImageReader::new(std::io::Cursor::new(bytes))
                .with_guessed_format()
                .map_err(|e| e.to_string())?
                .into_dimensions()
                .map_err(|e| e.to_string())
        };
        let (w, h) = dimensions(&original)?;
        if dimensions(&mask)? != (w, h) || instruction.trim().is_empty() {
            return Err("Invalid mask dimensions or empty instruction".into());
        }
        let request = ImageGenRequest {
            model: settings.image_model.clone(),
            prompt: format!(
                "Edit only the selected area. Preserve framing, geometry and all other details. {}",
                instruction.trim()
            ),
            size: normalize_size(&format!("{w}x{h}")),
            reference_images: vec![original],
            mask: (!compatibility).then_some(mask.clone()),
            ..Default::default()
        };
        let mut images = generate_images_blocking(&settings, &request)?;
        images.truncate(1);
        for output in &mut images {
            output.bytes = composite_region(&request.reference_images[0], &mask, &output.bytes)?;
            output.extension = "png".into();
        }
        let (_, data) = save_images(&app, None, &request, images).map_err(|e| e.to_string())?;
        Ok(format!(
            "path:{}",
            data["images"][0]["path"]
                .as_str()
                .ok_or("No image returned")?
        ))
    })
    .await
    .map_err(|e| e.to_string())?
}

fn durable_output_dir(app: &tauri::AppHandle) -> Result<PathBuf, ToolError> {
    let root = app
        .path()
        .app_data_dir()
        .map_err(|e| ToolError::new(format!("app data dir unavailable: {e}")))?;
    Ok(root.join("generated"))
}

fn workspace_output_dir(ctx: &ToolContext) -> Option<PathBuf> {
    if ctx.request_context.workspace.is_none() {
        return None;
    }
    let root = &ctx.workspace_root;
    if root.as_os_str().is_empty() || !root.is_dir() {
        return None;
    }
    Some(root.join(".anya").join("generated"))
}

fn unique_stem(index: usize) -> String {
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let id = uuid::Uuid::new_v4().simple().to_string();
    format!("{stamp}-{}-{index}", &id[..8])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::tools::context::ToolContext;
    use crate::runtime::conversation::ConversationManager;

    struct NullEventBus;
    impl crate::core::event::EventBus for NullEventBus {
        fn emit(&self, _: crate::core::event::BusEvent) {}
    }

    #[test]
    fn quick_ask_without_workspace_does_not_output_to_workspace_dir() {
        let ctx = ToolContext {
            workspace_root: std::env::temp_dir(),
            request_context: Default::default(),
            session_id: "quick-ask-session".into(),
            assistant_message_id: "assistant".into(),
            conversation: std::sync::Arc::new(ConversationManager::new(
                std::env::temp_dir().join("test-chat.db"),
            )),
            event_bus: std::sync::Arc::new(NullEventBus),
            tasks: std::sync::Arc::new(std::sync::Mutex::new(Vec::new())),
            ask_store: std::sync::Arc::new(crate::core::tools::context::AskStore::new()),
            path_permission_store: std::sync::Arc::new(
                crate::core::tools::context::PathPermissionStore::new(),
            ),
            registry: None,
            provider: None,
            subagent_depth: 0,
            max_subagent_depth: 1,
            subagent_id: None,
            parent_activity_id: None,
            app_handle: None,
            cancelled: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
        };
        assert!(workspace_output_dir(&ctx).is_none());
    }

    #[test]
    fn bound_workspace_outputs_to_anya_generated() {
        let temp_dir = std::env::temp_dir();
        let mut request_context: crate::core::runtime::RequestContext = Default::default();
        request_context.set_workspace("test-ws".into(), &temp_dir);

        let ctx = ToolContext {
            workspace_root: temp_dir.clone(),
            request_context,
            session_id: "bound-session".into(),
            assistant_message_id: "assistant".into(),
            conversation: std::sync::Arc::new(ConversationManager::new(
                temp_dir.join("test-chat-2.db"),
            )),
            event_bus: std::sync::Arc::new(NullEventBus),
            tasks: std::sync::Arc::new(std::sync::Mutex::new(Vec::new())),
            ask_store: std::sync::Arc::new(crate::core::tools::context::AskStore::new()),
            path_permission_store: std::sync::Arc::new(
                crate::core::tools::context::PathPermissionStore::new(),
            ),
            registry: None,
            provider: None,
            subagent_depth: 0,
            max_subagent_depth: 1,
            subagent_id: None,
            parent_activity_id: None,
            app_handle: None,
            cancelled: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
        };
        assert_eq!(
            workspace_output_dir(&ctx),
            Some(temp_dir.join(".anya").join("generated"))
        );
    }
}
