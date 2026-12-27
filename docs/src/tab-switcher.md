---
title: Tab Switcher
description: "The Tab Switcher provides a quick way to navigate between the files on the canvas and other tabs, sorted by recent usage."
---

# Tab Switcher

The Tab Switcher provides a quick way to navigate between the files on the
[canvas](./canvas.md) and the other open tabs in CodeCraft. It lists them by recent
usage, making it easy to jump back to whatever you were just working on.

## Quick Switching

When the Tab Switcher is opened using {#kb tab_switcher::Toggle}, instead of
running the {#action tab_switcher::Toggle} from the command palette, it'll stay
active as long as the <kbd class="keybinding">ctrl</kbd> key is held down.

While holding down <kbd class="keybinding">ctrl</kbd>, each subsequent <kbd
class="keybinding">tab</kbd> press cycles to the next item (<kbd
class="keybinding">shift</kbd> to cycle backwards) and, when <kbd
class="keybinding">ctrl</kbd> is released, the selected item is confirmed and
the switcher is closed.

## Opening the Tab Switcher

The Tab Switcher can also be opened with either {#action tab_switcher::Toggle} ({#kb tab_switcher::Toggle})
or {#action tab_switcher::ToggleAll} ({#kb tab_switcher::ToggleAll}).

While the Tab Switcher is open, you can:

- Press {#kb menu::SelectNext} to move to the next item in the list
- Press {#kb menu::SelectPrevious} to move to the previous item
- Press {#kb menu::Confirm} to confirm the selected item and close the switcher
- Press {#kb menu::Cancel} to close the switcher and return to where you were
- Press {#kb tab_switcher::CloseSelectedItem} to close the selected file or tab

As you navigate through the list, CodeCraft shows the selected item.

## Action Reference

| Action                                    | Description                                 |
| ----------------------------------------- | ------------------------------------------- |
| {#action tab_switcher::Toggle}            | Open the Tab Switcher                       |
| {#action tab_switcher::ToggleAll}         | Open the Tab Switcher with a search field   |
| {#action tab_switcher::CloseSelectedItem} | Close the selected item in the Tab Switcher |
