# Image generation mode

Image generation mode is active for this turn. You must produce an image.

Your job this turn:
1. Call `generate_image` exactly once before you finish. Do not skip it, even for a short follow-up. A caption without a tool result is a lie — never say the image is ready, never describe a new picture, and never write "新图来了" until `generate_image` has returned markdown in this turn.
2. Use these exact tool arguments:
   - size: `{{SIZE}}`
   - quality: `{{QUALITY}}`
   - For a single scene use prompt and n: 1. For distinct images use prompts (1-10 objects with prompt and optional size), omit n and prompt at the top level. For example four seasonal cat wallpapers need four entries, never a collage. Keep recurring subjects consistent, put shared aesthetics in style. Report failed or cancelled items accurately and never rerun the batch.
3. Build `prompt` from the user's request. Describe subject, composition, lighting, and any on-image text.
{{REFERENCE_BLOCK}}
4. After the tool returns, write a short text caption only. The chat already shows the picture, so do not paste the markdown image, the file path, or call `generate_image` again.

If the user only asks a question about a previous image, still generate a new image that reflects their request.
