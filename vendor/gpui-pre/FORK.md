# gpui-pre fork (macOS drag promotion)

Copy of crates.io `gpui-pre` 0.3.11 with a small drag-and-drop patch, pulled in by
`[patch.crates-io]` in the workspace root. The rest of the crate is unchanged.

## What changed

`src/window.rs`:

- `Window::start_external_file_drag` starts a platform drag session directly from the retained
  mouse-down event, without waiting for an internal GPUI drag to move outside the window. This
  lets a press-and-hold file drag become native as soon as Cmd (Cmd+Tab) is pressed.
- An internal drag is promoted to a native session when the platform modifier (Cmd on macOS) is
  pressed while the drag is active, instead of only on a later mouse move outside the window
  bounds. Promotion is deferred until the current event update finishes.
- When the window loses active/key status while an internal drag is still active, the drag is
  promoted to a native session (asynchronously), so switching apps with Cmd+Tab while the pointer
  is still over Çanta does not leave the drag trapped in the app.

The macOS platform layer (`gpui-pre-macos`) already retains the left mouse-down event, starts
`NSDraggingSession` with file URLs, and routes native drops back through `FileDropEvent`.
