---
title: The Canvas - CodeCraft
description: Files in CodeCraft are windows on a canvas that you can zoom and pan. Learn how to move around, arrange windows, and use the minimap.
---

# The Canvas

Files in CodeCraft don't open in tabs. Each file is a window on a canvas, which you can zoom and move around on. The canvas itself is the first tab and can't be closed. Anything that isn't a file, like search results, diagnostics, previews, or the extensions page, opens in a tab next to it.

A file has one window at most. Opening it again brings that window into view.

## Moving Around

| To...                | Do this                                                                                       |
| -------------------- | --------------------------------------------------------------------------------------------- |
| Zoom                 | `Ctrl` + mouse wheel, or pinch on a touchpad                                                  |
| Pan                  | `Alt` + drag, drag with the middle mouse button, `Alt` + mouse wheel, or a three-finger swipe |
| Pan on empty space   | Scroll                                                                                        |
| Zoom in or out       | {#kb canvas::ZoomIn} or {#kb canvas::ZoomOut}                                                 |
| Go back to 100%      | {#kb canvas::ResetZoom}                                                                       |
| See all windows      | {#kb canvas::ZoomToFit}                                                                       |
| Go to another window | {#kb tab_switcher::Toggle}, or click its file in the Project Panel                            |

Scrolling over a window scrolls its file, as in any other editor.

You can change what the mouse does in the [keymap](./key-bindings.md#mouse).

> **Note:** Desktop environments often use three-finger swipes themselves, for example to switch between virtual desktops. Turn that gesture off in the system settings to use it in CodeCraft.

## Arranging Windows

Drag a window by its header to move it, and drag its edges or corners to resize it. It lines up with the grid once you release it.

Windows never overlap. The one you're dragging pushes away those it runs into, and they return if you move on before releasing it. Press `Escape` to cancel.

New files open next to the active window. To choose the side, use {#action workspace::OpenAnotherView}. Double-click empty space to create a file there.

CodeCraft remembers the windows, their positions, and the part of the canvas in view for each project.

## The Minimap

The minimap below the [Project Panel](./project-panel.md) shows all windows, and which part of the canvas is in view. Click it to go somewhere else, or drag to look around. Scrolling on it pans the canvas, and it zooms in the same way as the canvas. This doesn't move the cursor out of the file you're editing.

## Title Bars and the Status Bar

The title bar of CodeCraft is in two halves, so that there's nothing above the tabs and the canvas:

- The left half is above the [Threads Sidebar](./ai/parallel-agents.md#threads-sidebar) and the [Agent Panel](./ai/agent-panel.md). It has the application menus and the button that adds a project. The open menus can cover the tabs.
- The right half is above the [Project Panel](./project-panel.md). It has the settings menu and the buttons of the application's window.

The title bar is only as wide as the application's window when the application menus are always open, with [`show_menus`](./reference/all-settings.md#title-bar) or in [accessible mode](./reference/all-settings.md#accessible-mode), and while there are system window tabs.

The title bar of a window on the canvas shows the position of the cursor and the language of the file on the right. Click them to go to another line, or to choose another language.

The status bar below the minimap is for the whole project. It has buttons for project search and project diagnostics.

## Watching an Agent

The window of the file that an agent is working on is marked, on the canvas and on the minimap. When you [follow the agent](./ai/agent-panel.md#following-the-agent), the canvas also moves to that file. Lines that an agent changed are highlighted in the window until you keep or reject them.
