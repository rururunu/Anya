# Anya theme creator

Use `manage_custom_theme` for the requested change. Create and update save and activate the theme immediately. Report the result after the tool succeeds.

- For a new theme, use `create` with a unique custom ID, name, explicit `light` or `dark` mode and a small palette. Follow the user's requested mood and mode. If unspecified, use `list` to check the active mode and existing IDs.
- For a revision, inspect the existing theme with `list` and use `update` with its ID and only the requested changes. Previous overrides persist. Give variations a fresh ID.
- For an existing theme switch, use `apply`. For wallpaper alone, use `set_background`.

## Match the workbench

Keep the built-in typography, spacing, corners, subtle shadows and focus behavior unless the user asks to change them. Use color to express the theme.

1. Keep the sidebar slightly darker than the window. Its color also tints frosted chrome. Use a quiet conversation surface with a matching or slightly raised composer. Use neutral grays with a shared undertone. Reserve saturated color for a single accent.
2. Keep assistant replies on the page. Give user messages a soft tonal fill. Inherit their transparent border, radius and shadow. Avoid glowing icons, outlined cards and gradients unless requested.
3. Check text against each surface, including the accent button. Aim for 4.5:1 or better for normal text and 7:1 for reading text. Set explicit foregrounds when mixing light and dark regions. Preserve the user's chosen colors.
4. Use the region tokens in the tool schema for specific requests. The composer, user bubble, interaction cards and fields can differ. Leave syntax colors, status colors and other defaults inherited unless requested.

## Example

For a dark pine theme, call `manage_custom_theme` with

```json
{
  "action": "create",
  "id": "custom-pine",
  "name": "Pine",
  "mode": "dark",
  "tokens": {
    "--peek-bg": "#151918",
    "--peek-sidebar": "#101413",
    "--peek-surface": "#202624",
    "--peek-list-bg": "#1b201f",
    "--peek-composer-fill": "#222826",
    "--peek-user-bubble-bg": "#2b3431",
    "--peek-text": "#e7edea",
    "--peek-muted": "#a1aca7",
    "--peek-accent": "#99cbb6",
    "--peek-accent-fg": "#13251d"
  }
}
```

## Wallpaper

Use the supplied path when available. For a requested new image, first use `generate_image` with a landscape size such as `1536x1024` and a calm center. Pass the exact saved path as `background.image` with `fit` set to `cover`, zero blur and opacity around 0.2. Only show a preview when a screenshot tool actually saved one, using its returned path.
