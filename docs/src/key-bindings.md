---
title: Key Bindings and Shortcuts - CodeCraft
description: Customize CodeCraft's keyboard shortcuts. Rebind actions, create key sequences, and set context-specific bindings.
---

# Key bindings

CodeCraft's key binding system is fully customizable. You can rebind any action, create key sequences, and define context-specific bindings.

## Predefined Keymaps

If you're used to a specific editor's defaults, you can change your `base_keymap` through the settings window ({#kb codecraft::OpenSettings}) or directly through your `settings.json` file ({#kb codecraft::OpenSettingsFile}).
We currently support:

- CodeCraft (default)
- VS Code
- Atom
- Emacs (Beta)
- JetBrains
- Sublime Text
- TextMate
- Cursor
- None (disables _all_ key bindings, including those for the mouse)

This setting can also be changed via the command palette through the {#action codecraft::ToggleBaseKeymapSelector} action.

You can also enable `vim_mode` or `helix_mode`, which add modal bindings.
For more information, see the documentation for [Vim mode](./vim.md) and [Helix mode](./helix.md).

## Keymap Editor

You can access the keymap editor through the {#kb codecraft::OpenKeymap} action or by running {#action codecraft::OpenKeymap} action from the [command palette](./command-palette.md). You can easily add or change a keybind for an action with the `Change Keybinding` or `Add Keybinding` button on the command palette's left bottom corner.

In there, you can see all of the existing actions in CodeCraft as well as the associated keybindings set to them by default.

You can also customize them right from there, either by clicking on the pencil icon that appears when you hover over a particular action, by double-clicking on the action row, or by pressing the `enter` key.

Anything that you end up doing on the keymap editor also gets reflected on the `keymap.json` file.

## User Keymaps

The keymap file is stored in the following locations for each platform:

- macOS/Linux: `~/.config/codecraft/keymap.json`
- Windows: `~\AppData\Roaming\CodeCraft/keymap.json`

You can open the keymap with the {#action codecraft::OpenKeymapFile} action from the command palette.

This file contains a JSON array of objects with `"bindings"`.
If no `"context"` is set, the bindings are always active.
If it is set, the binding is only active when the [context matches](#contexts).

Within each binding section, a [key sequence](#keybinding-syntax) is mapped to [an action](#actions).
If conflicts are detected, they are resolved as [described below](#precedence).

If you are using a non-QWERTY, Latin-character keyboard, you may want to set `use_key_equivalents` to `true`. See [Non-QWERTY keyboards](#non-qwerty-keyboards) for more information.

For example:

```json [keymap]
[
  {
    "bindings": {
      "ctrl-right": "editor::SelectLargerSyntaxNode",
      "ctrl-left": "editor::SelectSmallerSyntaxNode"
    }
  },
  {
    "context": "ProjectPanel && not_editing",
    "bindings": {
      "o": "project_panel::Open"
    }
  }
]
```

You can see all of CodeCraft's default bindings for each platform in the default keymaps files:

- [macOS](https://github.com/zed-industries/zed/blob/main/assets/keymaps/default-macos.json)
- [Windows](https://github.com/zed-industries/zed/blob/main/assets/keymaps/default-windows.json)
- [Linux](https://github.com/zed-industries/zed/blob/main/assets/keymaps/default-linux.json).

If you want to debug problems with custom keymaps, you can use {#action dev::OpenKeyContextView} from the command palette.
Please file [an issue](https://github.com/zed-industries/zed) if you run into something you think should work but isn't.

### Keybinding Syntax

CodeCraft has the ability to match against not just a single keypress, but a sequence of keys typed in order. Each key in the `"bindings"` map is a sequence of keypresses separated with a space.

Each keypress is a sequence of modifiers followed by a key. The modifiers are:

- `ctrl-` The control key
- `cmd-`, `win-` or `super-` for the platform modifier (Command on macOS, Windows key on Windows, and the Super key on Linux).
- `alt-` for alt (option on macOS)
- `shift-` The shift key
- `fn-` The function key
- `secondary-` Equivalent to `cmd` when CodeCraft is running on macOS and `ctrl` when on Windows and Linux

The keys can be any single Unicode codepoint that your keyboard generates (for example `a`, `0`, `£` or `ç`), or any named key (`tab`, `f1`, `shift`, or `cmd`). If you are using a non-Latin layout (e.g. Cyrillic), you can bind either to the Cyrillic character or the Latin character that key generates with `cmd` pressed.

A few examples:

```json [keymap]
{
  "bindings": {
    "cmd-k cmd-s": "codecraft::OpenKeymap", // matches ⌘-k then ⌘-s
    "space e": "editor::ShowCompletions", // type space then e
    "ç": "editor::ShowCompletions", // matches ⌥-c
    "shift shift": "file_finder::Toggle" // matches pressing and releasing shift twice
  }
}
```

The `shift-` modifier can only be used in combination with a letter to indicate the uppercase version. For example, `shift-g` matches typing `G`. Although on many keyboards shift is used to type punctuation characters like `(`, the keypress is not considered to be modified, and so `shift-(` does not match.

The `alt-` modifier can be used on many layouts to generate a different key. For example, on a macOS US keyboard, the combination `alt-c` types `ç`. You can match against either in your keymap file, though by convention, CodeCraft spells this combination as `alt-c`.

It is possible to match against typing a modifier key on its own. For example, `shift shift` can be used to implement JetBrains' 'Search Everywhere' shortcut. In this case, the binding happens on key release instead of on keypress.

### Mouse {#mouse}

Clicks, drags and scrolling can have bindings, too. They're written in place of a key:

- `click`: a click with the left mouse button
- `drag`: moving the mouse with the left button held
- `middledrag`: moving the mouse with the middle button held
- `scroll`: the mouse wheel, or scrolling on a touchpad

These are the actions for them, with their default bindings on Linux and Windows. On macOS, `cmd` takes the place of `ctrl`, except that both of them zoom.

| Action                                           | Context  | Default binding                                            |
| ------------------------------------------------ | -------- | ---------------------------------------------------------- |
| {#action mouse::PanCanvas}                       | `Canvas` | `alt-drag`, `middledrag`, `alt-scroll`, `alt-shift-scroll` |
| {#action mouse::ZoomCanvas}                      | `Canvas` | `ctrl-scroll`                                              |
| {#action mouse::AddCursor}                       | `Editor` | `ctrl-click`                                               |
| {#action mouse::AddSelection}                    | `Editor` | `ctrl-drag`                                                |
| {#action mouse::SelectColumns}                   | `Editor` | `alt-shift-drag`                                           |
| {#action mouse::ExtendColumns}                   | `Editor` | `ctrl-shift-drag`                                          |
| {#action mouse::GoToDefinition}                  | `Editor` | `alt-click`                                                |
| {#action mouse::GoToTypeDefinition}              | `Editor` | `alt-shift-click`                                          |
| {#action mouse::GoToDefinitionInAnotherView}     | `Editor` | `ctrl-alt-click`                                           |
| {#action mouse::GoToTypeDefinitionInAnotherView} | `Editor` | `ctrl-alt-shift-click`                                     |

The last four also open links in the text.

To change them in the keymap editor, search for `mouse`, edit the binding of an action, and make the gesture in the box that records keystrokes. `click` and `drag` need a modifier, because without one they always place the cursor, select text or move a window. Gestures can't be part of a sequence, and they can only be bound to these actions.

For example, this swaps `ctrl-click` and `alt-click`:

```json [keymap]
[
  {
    "context": "Editor",
    "bindings": {
      "ctrl-click": "mouse::GoToDefinition",
      "alt-click": "mouse::AddCursor"
    }
  }
]
```

A drag or scroll that's bound for the canvas doesn't reach the file under the mouse. With `alt-drag` for {#action mouse::PanCanvas}, binding it to {#action mouse::AddSelection} has no effect in the windows on the canvas.

### Contexts

If a binding group has a `"context"` key, it will be matched against the currently active contexts in CodeCraft.

CodeCraft's contexts make up a tree, with the root being `Workspace`. Workspaces contain the Canvas, Panes and Panels, and Panes contain Editors, etc. The easiest way to see what contexts are active at a given moment is the key context view, which you can get to with the {#action dev::OpenKeyContextView} command in the command palette.

For example:

```
# in an editor, it might look like this:
Workspace os=macos keyboard_layout=com.apple.keylayout.QWERTY
  Pane
    Editor mode=full extension=md vim_mode=insert

# in the project panel
Workspace os=macos
  Dock
    ProjectPanel not_editing
```

Context expressions can contain the following syntax:

- `X && Y`, `X || Y` to and/or two conditions
- `!X` to check that a condition is false
- `(X)` for grouping
- `X > Y` to match if an ancestor in the tree matches X and this layer matches Y.

For example:

- `"context": "Editor"` - matches any editor (including inline inputs)
- `"context": "Editor && mode == full"` - matches the main editors used for editing code
- `"context": "!Editor && !Terminal"` - matches anywhere except where an Editor or Terminal is focused
- `"context": "os == macos > Editor"` - matches any editor on macOS.

It's worth noting that attributes are only available on the node they are defined on. This means that if you want to (for example) only enable a keybinding on Linux in vim normal mode, you need to do `os == linux > vim_mode == normal`.

> Note: Before CodeCraft v0.197.x, the `!` operator only looked at one node at a time, and `>` meant "parent" not "ancestor". This meant that `!Editor` would match the context `Workspace > Pane > Editor`, because (confusingly) the Pane matches `!Editor`, and that `os == macos > Editor` did not match the context `Workspace > Pane > Editor` because of the intermediate `Pane` node.

If you're using Vim mode, we have information on how [vim modes influence the context](./vim.md#selecting-the-correct-context). Helix mode is built on top of Vim mode and uses the same contexts.

### Actions

Almost all of CodeCraft's functionality is exposed as actions.
Although there is no explicitly documented list, you can find most of them by searching in the command palette, by looking in the default keymaps for [macOS](https://github.com/zed-industries/zed/blob/main/assets/keymaps/default-macos.json), [Windows](https://github.com/zed-industries/zed/blob/main/assets/keymaps/default-windows.json) or [Linux](https://github.com/zed-industries/zed/blob/main/assets/keymaps/default-linux.json), or by using CodeCraft's autocomplete in your keymap file.

Most actions do not require any arguments, and so you can bind them as strings: `"ctrl-a": "language_selector::Toggle"`. Some require a single argument and must be bound as an array: `"cmd-1": ["workspace::ActivatePane", 0]`. Some actions require multiple arguments and are bound as an array of a string and an object: `"ctrl-a": ["pane::DeploySearch", { "replace_enabled": true }]`.

### Precedence

When multiple keybindings have the same keystroke and are active at the same time, precedence is resolved in two ways:

- Bindings that match on lower nodes in the context tree win. This means that if you have a binding with a context of `Editor`, it will take precedence over a binding with a context of `Workspace`. Bindings with no context match at the lowest level in the tree.
- If there are multiple bindings that match at the same level in the tree, then the binding defined later takes precedence. As user keybindings are loaded after system keybindings, this allows user bindings to take precedence over built-in keybindings.

The other kind of conflict that arises is when you have two bindings, one of which is a prefix of the other. For example, if you have `"ctrl-w":"editor::DeleteToNextWordEnd"` and `"ctrl-w left":"editor::DeleteToEndOfLine"`.

When this happens, and both bindings are active in the current context, CodeCraft will wait for 1 second after you type `ctrl-w` to see if you're about to type `left`. If you don't type anything, or if you type a different key, then `DeleteToNextWordEnd` will be triggered. If you do, then `DeleteToEndOfLine` will be triggered.

CodeCraft can also wait before inserting printable text when it might begin a multi-stroke binding. For example, with a `j k` binding, typing `j` waits briefly for `k`; otherwise, `j` is inserted after the timeout.

Whenever multi-stroke input is pending, an indicator with the pending keystrokes is shown in the status bar. Hovering it lists the bindings that could still match. If the input has a timeout, the indicator also shows a countdown, and hovering pauses the timeout so you can read the bindings. The timeout resumes with the same remaining duration when the pointer leaves. Without a timeout, the pending keystrokes are shown without a countdown. The indicator can be hidden with `{"status_bar": {"pending_keystrokes_indicator": false}}`. Vim and Helix modes continue to use their existing pending-key indicator instead.

While a key sequence (chord) is pending, press {#kb which_key::ShowPendingBindings}
to open the indicator's binding list without moving focus. The list updates as
you continue typing and stays open until the chord completes or is cleared.
While it is open, the timeout stays paused, even if the pointer moves away.

The {#action which_key::ShowPendingBindings} action only works while a chord is
pending, and only when bound to a single keystroke. While a chord is pending,
it takes precedence over longer bindings that use the same keystroke, such as
`ctrl-b alt-/` or `alt-/ x`. To use those bindings mid-chord, rebind or disable
the shortcut.

Your chords that start with `alt-/`, such as `alt-/ x`, time out like any chord
whose first keystroke is also bound. You can override or disable the default
binding using the normal [keybinding precedence](#precedence); only disabling it
removes that timeout. For example, add this to your `keymap.json` to move the
shortcut to `alt-h`:

```json [keymap]
[
  {
    "context": "Workspace",
    "use_key_equivalents": true,
    "bindings": {
      "alt-/": null,
      "alt-h": "which_key::ShowPendingBindings"
    }
  }
]
```

To also use the larger which-key menu, open the Settings Editor and search for
`Show Which-key Menu`. The pending keystrokes indicator remains visible when the
menu is enabled, and hovering it still pauses the timeout, but its binding list
popover is disabled. Or add this to your settings.json:

```json [settings]
{
  "which_key": {
    "enabled": true
  }
}
```

Set `which_key.delay_ms` to change how long CodeCraft waits before opening the menu.

### Non-QWERTY keyboards

CodeCraft's support for non-QWERTY keyboards is still a work in progress.

If your keyboard can type the full ASCII range (DVORAK, COLEMAK, etc.), then shortcuts should work as you expect.

Otherwise, read on...

#### macOS

On Cyrillic, Hebrew, Armenian, and other keyboards that are mostly non-ASCII, macOS automatically maps keys to the ASCII range when `cmd` is held. CodeCraft takes this a step further, and it can always match key-presses against either the ASCII layout or the real layout, regardless of modifiers and the `use_key_equivalents` setting. For example, in Thai, pressing `ctrl-ๆ` will match bindings associated with `ctrl-q` or `ctrl-ๆ`.

On keyboards that support extended Latin alphabets (French AZERTY, German QWERTZ, etc.), it is often not possible to type the entire ASCII range without `option`. This introduces an ambiguity: `option-2` produces `@`. To ensure that all the built-in keyboard shortcuts can still be typed on these keyboards, we move key bindings around. For example, shortcuts bound to `@` on QWERTY are moved to `"` on a Spanish layout. This mapping is based on the macOS system defaults and can be seen by running {#action dev::OpenKeyContextView} from the command palette.

If you are defining shortcuts in your personal keymap, you can opt into the key equivalent mapping by setting `use_key_equivalents` to `true` in your keymap:

```json [keymap]
[
  {
    "use_key_equivalents": true,
    "bindings": {
      "ctrl->": "editor::Indent" // parsed as ctrl-: when a German QWERTZ keyboard is active
    }
  }
]
```

### Linux

Since v0.196.0, on Linux, if the key that you type doesn't produce an ASCII character, then we use the QWERTY-layout equivalent key for keyboard shortcuts. This means that many shortcuts can be typed on many layouts.

We do not yet remap shortcuts so every built-in shortcut is typeable on every layout. If your layout cannot type some ASCII characters, you may need custom key bindings. We plan to improve this.

## Tips and tricks

### Disabling a binding

If you'd like a given binding to do nothing in a given context, you can use
`null` as the action. This is useful if you hit the key binding by accident and
want to disable it, or if you want to type the character that would be typed by
the sequence, or if you want to disable multikey bindings starting with that key.

```json [keymap]
[
  {
    "context": "Workspace",
    "bindings": {
      "cmd-r": null // cmd-r will do nothing when the Workspace context is active
    }
  }
]
```

A `null` binding follows the same precedence rules as normal actions, so it disables all bindings that would match further up in the tree too. If you'd like a binding that matches further up in the tree to take precedence over a lower binding, you need to rebind it to the action you want in the context you want.

This is useful for preventing CodeCraft from falling back to a default key binding when the action you specified is conditional and propagates. For example, `buffer_search::DeployReplace` only triggers when the search bar is not in view. If the search bar is in view, it would propagate and trigger the default action set for that key binding, such as opening the right dock. To prevent this from happening:

```json [keymap]
[
  {
    "context": "Workspace",
    "bindings": {
      "cmd-r": null // cmd-r will do nothing when the search bar is in view
    }
  },
  {
    "context": "Workspace",
    "bindings": {
      "cmd-r": "buffer_search::DeployReplace" // cmd-r will deploy replace when the search bar is not in view
    }
  }
]
```

### Remapping keys

A common request is to be able to map from a single keystroke to a sequence. You can do this with the `workspace::SendKeystrokes` action.

```json [keymap]
[
  {
    "bindings": {
      // Move down four times
      "alt-down": ["workspace::SendKeystrokes", "down down down down"],
      // Expand the selection (editor::SelectLargerSyntaxNode);
      // copy to the clipboard; and then undo the selection expansion.
      "cmd-alt-c": [
        "workspace::SendKeystrokes",
        "ctrl-shift-right ctrl-shift-right ctrl-shift-right cmd-c ctrl-shift-left ctrl-shift-left ctrl-shift-left"
      ]
    }
  },
  {
    "context": "Editor && vim_mode == insert",
    "bindings": {
      "j k": ["workspace::SendKeystrokes", "escape"]
    }
  }
]
```

There are some limitations to this, notably:

- Any asynchronous operation will not happen until after all your key bindings have been dispatched. For example, this means that while you can use a binding to open a file (as in the `cmd-alt-r` example), you cannot send further keystrokes and hope to have them interpreted by the new view.
- Other examples of asynchronous things are: opening the command palette, communicating with a language server, changing the language of a buffer, anything that hits the network.
- There is a limit of 100 simulated keys at a time.

The argument to `SendKeystrokes` is a space-separated list of keystrokes (using the same syntax as above). Due to the way that keystrokes are parsed, any segment that is not recognized as a keypress will be sent verbatim to the currently focused input field.

If the argument to `SendKeystrokes` contains the binding used to trigger it, it will use the next-highest-precedence definition of that binding. This allows you to extend the default behavior of a key binding.

### Forward keys to terminal

If you're on Linux or Windows, you might find yourself wanting to forward key combinations to a [Terminal Thread](./ai/terminal-threads.md) instead of them being handled by CodeCraft.

For example, `ctrl-n` creates a new file in CodeCraft on Linux. If you want to send `ctrl-n` to the terminal when it's focused, add the following to your keymap:

```json [keymap]
{
  "context": "Terminal",
  "bindings": {
    "ctrl-n": ["terminal::SendKeystroke", "ctrl-n"]
  }
}
```

### Subword Navigation

CodeCraft exposes word and subword motions as separate actions. Word motions stop at whitespace and punctuation boundaries, while subword motions also stop inside identifiers such as `camelCase`, `PascalCase`, and `snake_case`.

The JetBrains base keymap uses editor-local `alt-left` / `alt-right` and `shift-alt-left` / `shift-alt-right` for subword navigation to match JetBrains-style CamelHump navigation. If you use another base keymap and want that behavior, add this to your `keymap.json`:

```json [keymap]
[
  {
    "context": "Editor",
    "bindings": {
      "alt-left": "editor::MoveToPreviousSubwordStart",
      "alt-right": "editor::MoveToNextSubwordEnd",
      "shift-alt-left": "editor::SelectToPreviousSubwordStart",
      "shift-alt-right": "editor::SelectToNextSubwordEnd"
    }
  }
]
```

If you use the JetBrains base keymap and want `alt-left` / `alt-right` to keep moving between tabs in editors, add this override:

```json [keymap]
[
  {
    "context": "Editor",
    "bindings": {
      "alt-left": "pane::ActivatePreviousItem",
      "alt-right": "pane::ActivateNextItem"
    }
  }
]
```
