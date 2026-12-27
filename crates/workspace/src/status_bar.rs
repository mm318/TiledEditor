use crate::{ItemHandle, MultiWorkspace, Pane, ToggleWorkspaceSidebar, dock::PanelButtons};
use anyhow::{Context as _, Result};
use gpui::{
    AnyView, App, Context, Decorations, Entity, FocusHandle, Focusable, IntoElement, KeyDownEvent,
    ParentElement, Render, Role, SharedString, Styled, Subscription, WeakEntity, Window,
};
use settings::{SettingsContent, update_settings_file};
use std::sync::Arc;
use theme::{CLIENT_SIDE_DECORATION_BORDER, CLIENT_SIDE_DECORATION_ROUNDING};
use ui::{ContextMenu, Divider, IconPosition, Indicator, Tooltip, prelude::*, right_click_menu};
use util::ResultExt as _;

/// Describes how a status-bar item can be hidden by the user.
///
/// Every [`StatusItemView`] must either provide this (so that the user gets a
/// "Hide Button" entry in the right-click menu) or explicitly return `None`
/// to opt out. Returning `None` should be reserved for items that are
/// already conditional on some other setting exposed elsewhere (e.g., the
/// activity indicator, which disappears on its own once there's no work to
/// display).
#[derive(Clone)]
pub struct HideStatusItem {
    hide: Arc<dyn Fn(&mut SettingsContent) + Send + Sync>,
}

impl HideStatusItem {
    pub fn new(hide: impl Fn(&mut SettingsContent) + Send + Sync + 'static) -> Self {
        Self {
            hide: Arc::new(hide),
        }
    }

    /// Persists the hide by updating the user settings file.
    pub fn apply(&self, cx: &App) {
        let hide = self.hide.clone();
        let fs = <dyn fs::Fs>::global(cx);
        update_settings_file(fs, cx, move |settings, _cx| (hide)(settings));
    }
}

pub trait StatusItemView: Render {
    /// Event callback that is triggered when the active pane item changes.
    fn set_active_pane_item(
        &mut self,
        active_pane_item: Option<&dyn crate::ItemHandle>,
        window: &mut Window,
        cx: &mut Context<Self>,
    );

    /// Returns metadata describing how this item can be hidden from the
    /// status bar by writing to the user settings file.
    ///
    /// Implementors that return `None` must be inherently conditional on
    /// another user-exposed setting; otherwise, they should return `Some` so
    /// that the status bar can show a "Hide Button" entry in its
    /// right-click menu.
    fn hide_setting(&self, cx: &App) -> Option<HideStatusItem>;
}

trait StatusItemViewHandle: Send {
    fn to_any(&self) -> AnyView;
    fn set_active_pane_item(
        &self,
        active_pane_item: Option<&dyn ItemHandle>,
        window: &mut Window,
        cx: &mut App,
    );
    fn hide_setting(&self, cx: &App) -> Option<HideStatusItem>;
}

#[derive(Default)]
struct SidebarStatus {
    open: bool,
    has_notifications: bool,
    show_toggle: bool,
    rounded_corner: bool,
}

/// The buttons that are at the bottom of the threads sidebar while that's open.
struct SidebarButtons {
    panel_buttons: Entity<PanelButtons>,
    multi_workspace: Option<WeakEntity<MultiWorkspace>>,
}

impl SidebarButtons {
    fn status(&self, window: &Window, cx: &App) -> SidebarStatus {
        self.multi_workspace
            .as_ref()
            .and_then(|mw| mw.upgrade())
            .map(|mw| {
                let mw = mw.read(cx);
                let enabled = mw.multi_workspace_enabled(cx);
                SidebarStatus {
                    open: mw.sidebar_visible(cx),
                    has_notifications: mw.sidebar_has_notifications(cx),
                    show_toggle: enabled,
                    rounded_corner: mw.rounds_status_bar_corner(window, cx)
                        && mw.workspace().read(cx).status_bar_in_corner(cx),
                }
            })
            .unwrap_or_default()
    }
}

pub struct StatusBar {
    left_items: Vec<Box<dyn StatusItemViewHandle>>,
    right_items: Vec<Box<dyn StatusItemViewHandle>>,
    active_pane: WeakEntity<Pane>,
    sidebar_buttons: SidebarButtons,
    focus_handle: FocusHandle,
    _observe_active_pane: Subscription,
}

impl Focusable for StatusBar {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for StatusBar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let sidebar = self.sidebar_buttons.status(window, cx);

        h_flex()
            .id("status-bar")
            .debug_selector(|| "status-bar".into())
            .track_focus(&self.focus_handle)
            .key_context("StatusBar")
            // Expose the status bar as an ARIA toolbar so assistive technology
            // announces it as a toolbar and region navigation can reach its
            // controls. The controls inside form a tab group: region navigation
            // lands on the first control (per the ARIA toolbar pattern), Tab
            // steps through them, and arrow keys move between them once focus is
            // inside.
            .role(Role::Toolbar)
            .aria_label("Status bar")
            .tab_group()
            .on_key_down(cx.listener(|status_bar, event, window, cx| {
                move_item_focus(&status_bar.focus_handle, event, window, cx);
            }))
            .w_full()
            .justify_between()
            .gap(DynamicSpacing::Base08.rems(cx))
            .p(DynamicSpacing::Base04.rems(cx))
            .bg(cx.theme().colors().status_bar_background)
            .border_t_1()
            .border_color(cx.theme().colors().border)
            // The project panel above has a border on the same side.
            .border_l_1()
            .map(|el| {
                match window.window_decorations() {
                    Decorations::Server => el,
                    Decorations::Client { .. } => el
                        .when(sidebar.rounded_corner, |el| {
                            el.rounded_br(CLIENT_SIDE_DECORATION_ROUNDING)
                        })
                        // Goes over the border of the window, to avoid a transparent gap in the
                        // rounded corner.
                        .mb(-CLIENT_SIDE_DECORATION_BORDER)
                        .pb(DynamicSpacing::Base04.px(cx) + CLIENT_SIDE_DECORATION_BORDER),
                }
            })
            .child(self.render_left_tools(&sidebar, cx))
            .child(self.render_right_tools(cx))
    }
}

impl StatusBar {
    fn render_left_tools(
        &self,
        sidebar: &SidebarStatus,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        h_flex()
            .gap_1()
            .min_w_0()
            .overflow_x_hidden()
            .when(!sidebar.open, |this| {
                this.child(self.render_sidebar_buttons(sidebar, cx))
            })
            .children(self.left_items.iter().enumerate().map(|(index, item)| {
                render_hideable_item("status-bar-left", index, item.as_ref(), cx)
            }))
    }

    fn render_right_tools(&self, cx: &mut Context<Self>) -> impl IntoElement {
        h_flex()
            .flex_shrink_0()
            .gap_1()
            .overflow_x_hidden()
            .children(
                self.right_items
                    .iter()
                    .enumerate()
                    .rev()
                    .map(|(index, item)| {
                        render_hideable_item("status-bar-right", index, item.as_ref(), cx)
                    }),
            )
    }

    fn render_sidebar_buttons(
        &self,
        sidebar: &SidebarStatus,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let has_notifications = sidebar.has_notifications;
        let indicator_border = cx.theme().colors().status_bar_background;

        h_flex()
            .flex_none()
            .gap_1()
            .when(sidebar.show_toggle, |this| {
                this.child(
                    IconButton::new(
                        "toggle-workspace-sidebar",
                        IconName::ThreadsSidebarLeftClosed,
                    )
                    .icon_size(IconSize::Small)
                    .tab_index(0isize)
                    .aria_label("Open threads sidebar")
                    .when(has_notifications, |this| {
                        this.indicator(Indicator::dot().color(Color::Accent))
                            .indicator_border_color(Some(indicator_border))
                    })
                    .tooltip(move |_, cx| {
                        Tooltip::for_action("Open Threads Sidebar", &ToggleWorkspaceSidebar, cx)
                    })
                    .on_click(move |_, window, cx| {
                        if let Some(multi_workspace) = window.root::<MultiWorkspace>().flatten() {
                            multi_workspace.update(cx, |multi_workspace, cx| {
                                multi_workspace.toggle_sidebar(window, cx);
                            });
                        }
                    }),
                )
            })
            .child(self.sidebar_buttons.panel_buttons.clone())
            .when(sidebar.show_toggle, |this| {
                this.child(Divider::vertical().color(ui::DividerColor::Border))
            })
    }
}

fn render_hideable_item(
    side: &'static str,
    index: usize,
    item: &dyn StatusItemViewHandle,
    cx: &App,
) -> impl IntoElement {
    let view = item.to_any();
    let Some(hide) = item.hide_setting(cx) else {
        return view.into_any_element();
    };

    let menu_id: SharedString = format!("{side}-item-menu-{index}").into();
    right_click_menu(menu_id)
        .trigger(move |_is_active, _window, _cx| view)
        .menu(move |window, cx| {
            let hide = hide.clone();
            ContextMenu::build(window, cx, move |menu, _window, _cx| {
                add_hide_button_entry(menu, hide)
            })
        })
        .into_any_element()
}

/// Appends a "Hide Button" entry aligned with surrounding toggleable entries.
pub fn add_hide_button_entry(menu: ContextMenu, hide: HideStatusItem) -> ContextMenu {
    menu.toggleable_entry(
        "Hide Button",
        false,
        IconPosition::Start,
        None,
        move |_window, cx| hide.apply(cx),
    )
}

impl StatusBar {
    pub(crate) fn new(
        active_pane: &Entity<Pane>,
        panel_buttons: Entity<PanelButtons>,
        multi_workspace: Option<WeakEntity<MultiWorkspace>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            left_items: Default::default(),
            right_items: Default::default(),
            active_pane: active_pane.downgrade(),
            sidebar_buttons: SidebarButtons {
                panel_buttons,
                multi_workspace,
            },
            focus_handle: cx.focus_handle(),
            _observe_active_pane: Self::observe_active_pane(active_pane, window, cx),
        }
    }

    fn observe_active_pane(
        pane: &Entity<Pane>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Subscription {
        cx.observe_in(pane, window, |this, _, window, cx| {
            this.update_active_pane_item(window, cx)
        })
    }

    pub(crate) fn set_multi_workspace(
        &mut self,
        multi_workspace: WeakEntity<MultiWorkspace>,
        cx: &mut Context<Self>,
    ) {
        self.sidebar_buttons.multi_workspace = Some(multi_workspace);
        cx.notify();
    }

    pub fn add_left_item<T>(&mut self, item: Entity<T>, window: &mut Window, cx: &mut Context<Self>)
    where
        T: 'static + StatusItemView,
    {
        item.set_active_pane_item(self.active_pane_item(cx).as_deref(), window, cx);

        self.left_items.push(Box::new(item));
        cx.notify();
    }

    pub fn item_of_type<T: StatusItemView>(&self) -> Option<Entity<T>> {
        self.left_items
            .iter()
            .chain(self.right_items.iter())
            .find_map(|item| item.to_any().downcast().ok())
    }

    pub fn add_right_item<T>(
        &mut self,
        item: Entity<T>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) where
        T: 'static + StatusItemView,
    {
        item.set_active_pane_item(self.active_pane_item(cx).as_deref(), window, cx);

        self.right_items.push(Box::new(item));
        cx.notify();
    }

    pub fn set_active_pane(
        &mut self,
        active_pane: &Entity<Pane>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.active_pane = active_pane.downgrade();
        self._observe_active_pane = Self::observe_active_pane(active_pane, window, cx);
        // A click on one of the items can change the active pane, and it can't be updated again
        // before that's handled.
        cx.defer_in(window, |this, window, cx| {
            this.update_active_pane_item(window, cx)
        });
    }

    fn active_pane_item(&self, cx: &App) -> Option<Box<dyn ItemHandle>> {
        self.active_pane.upgrade()?.read(cx).active_item()
    }

    fn update_active_pane_item(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let active_pane_item = self.active_pane_item(cx);
        for item in self.left_items.iter().chain(&self.right_items) {
            item.set_active_pane_item(active_pane_item.as_deref(), window, cx);
        }
    }
}

/// Moves focus between the interactive controls within a toolbar in
/// response to arrow keys. Navigation is clamped to the toolbar so
/// arrows move between items and stop at the ends (ARIA toolbar semantics);
/// Tab is still used to leave the toolbar.
fn move_item_focus<T: 'static>(
    toolbar: &FocusHandle,
    event: &KeyDownEvent,
    window: &mut Window,
    cx: &mut Context<T>,
) {
    if event.keystroke.modifiers.modified() {
        return;
    }
    let previous = window.focused(cx);
    match event.keystroke.key.as_str() {
        "right" => window.focus_next(cx),
        "left" => window.focus_prev(cx),
        _ => return,
    }
    cx.stop_propagation();
    let landed_in_toolbar = window
        .focused(cx)
        .is_some_and(|handle| toolbar.contains(&handle, window));
    if !landed_in_toolbar && let Some(previous) = previous {
        window.focus(&previous, cx);
    }
    cx.notify();
}

/// Items about the file of a window on the canvas, which are in the window's title bar.
pub struct WindowTitleItems {
    items: Vec<Box<dyn StatusItemViewHandle>>,
    pane: WeakEntity<Pane>,
    focus_handle: FocusHandle,
}

impl WindowTitleItems {
    pub(crate) fn new(pane: &Entity<Pane>, cx: &mut Context<Self>) -> Self {
        Self {
            items: Vec::new(),
            pane: pane.downgrade(),
            focus_handle: cx.focus_handle(),
        }
    }

    pub fn add_item<T>(&mut self, item: Entity<T>, window: &mut Window, cx: &mut Context<Self>)
    where
        T: 'static + StatusItemView,
    {
        let active_item = self
            .pane
            .upgrade()
            .and_then(|pane| pane.read(cx).active_item());
        item.set_active_pane_item(active_item.as_deref(), window, cx);
        self.items.push(Box::new(item));
        cx.notify();
    }

    pub(crate) fn set_active_item(
        &mut self,
        active_item: Option<&dyn ItemHandle>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        for item in &self.items {
            item.set_active_pane_item(active_item, window, cx);
        }
    }

    /// Activates the window that the items are in, without waiting for the focus to change as the
    /// click might be over by then.
    fn activate_window(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Result<()> {
        let pane = self.pane.upgrade().context("window was closed")?;
        let workspace = pane.update(cx, |pane, cx| {
            if !pane.has_focus(window, cx) {
                pane.focus_active_item(window, cx);
            }
            pane.workspace.clone()
        });
        workspace.update(cx, |workspace, cx| {
            workspace.set_active_pane(&pane, window, cx);
        })
    }
}

impl Focusable for WindowTitleItems {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for WindowTitleItems {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        h_flex()
            .id("window-title-items")
            .debug_selector(|| "window-title-items".into())
            .track_focus(&self.focus_handle)
            .key_context("StatusBar")
            .role(Role::Toolbar)
            .aria_label("File information")
            .tab_group()
            .on_key_down(cx.listener(|this, event, window, cx| {
                move_item_focus(&this.focus_handle, event, window, cx);
            }))
            // The items, for instance to choose the language, are about the active window.
            .capture_any_mouse_down(cx.listener(|this, _, window, cx| {
                this.activate_window(window, cx).log_err();
            }))
            .min_w_0()
            .overflow_x_hidden()
            .children(self.items.iter().map(|item| item.to_any()))
    }
}

impl<T: StatusItemView> StatusItemViewHandle for Entity<T> {
    fn to_any(&self) -> AnyView {
        self.clone().into()
    }

    fn set_active_pane_item(
        &self,
        active_pane_item: Option<&dyn ItemHandle>,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.update(cx, |this, cx| {
            this.set_active_pane_item(active_pane_item, window, cx)
        });
    }

    fn hide_setting(&self, cx: &App) -> Option<HideStatusItem> {
        self.read(cx).hide_setting(cx)
    }
}

impl From<&dyn StatusItemViewHandle> for AnyView {
    fn from(val: &dyn StatusItemViewHandle) -> Self {
        val.to_any()
    }
}
