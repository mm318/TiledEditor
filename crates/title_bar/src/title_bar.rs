mod application_menu;

use crate::application_menu::{ApplicationMenu, keeps_menus_open, show_menus};
pub use platform_title_bar::{
    self, DraggedWindowTab, MergeAllWindows, MoveTabToNewWindow, PlatformTitleBar,
    ShowNextWindowTab, ShowPreviousWindowTab,
};
use platform_title_bar::{SystemWindowTabs, TitleBarHalf, TitleBarSettings};

#[cfg(not(target_os = "macos"))]
use crate::application_menu::{
    ActivateDirection, ActivateMenuLeft, ActivateMenuRight, OpenApplicationMenu,
};

use gpui::{
    Action, Anchor, AnyElement, AnyView, App, AvailableSpace, Context, Element, Entity,
    InteractiveElement, IntoElement, MouseButton, ParentElement, Render, Styled, Subscription,
    WeakEntity, Window, canvas, div, point, size,
};
use project::{Project, trusted_worktrees::TrustedWorktrees};
use recent_projects::add_project::AddProjectPopover;
use remote::RemoteConnectionOptions;
use settings::{Settings as _, SettingsStore};

use theme::ActiveTheme;
use ui::{
    ButtonLike, ContextMenu, IconWithIndicator, Indicator, PopoverMenu, TintColor, Tooltip,
    prelude::*, utils::platform_title_bar_height,
};
use util::ResultExt;
use workspace::{AccessibleMode, TitleBarPlace, ToggleWorktreeSecurity, Workspace};

use codecraft_actions::{OpenRecent, OpenRemote};

pub fn init(cx: &mut App) {
    platform_title_bar::PlatformTitleBar::init(cx);

    cx.observe_new(|workspace: &mut Workspace, window, cx| {
        let Some(window) = window else {
            return;
        };
        let window_tabs = cx.new(|_| SystemWindowTabs::new());
        workspace.set_window_tabs_item(AnyView::from(window_tabs), cx);
        workspace.set_title_bar_needs_window_width(needs_window_width);
        apply_title_bar_visibility(workspace, window, cx);

        cx.observe_global_in::<SettingsStore>(window, apply_title_bar_visibility)
            .detach();
        cx.observe_window_bounds(window, apply_title_bar_visibility)
            .detach();

        #[cfg(not(target_os = "macos"))]
        workspace.register_action(|workspace, action: &OpenApplicationMenu, window, cx| {
            if let Some(titlebar) = workspace
                .titlebar_item()
                .and_then(|item| item.downcast::<TitleBar>().ok())
            {
                titlebar.update(cx, |titlebar, cx| {
                    if let Some(ref menu) = titlebar.application_menu {
                        menu.update(cx, |menu, cx| menu.open_menu(action, window, cx));
                    }
                });
            }
        });

        #[cfg(not(target_os = "macos"))]
        workspace.register_action(|workspace, _: &ActivateMenuRight, window, cx| {
            if let Some(titlebar) = workspace
                .titlebar_item()
                .and_then(|item| item.downcast::<TitleBar>().ok())
            {
                titlebar.update(cx, |titlebar, cx| {
                    if let Some(ref menu) = titlebar.application_menu {
                        menu.update(cx, |menu, cx| {
                            menu.navigate_menus_in_direction(ActivateDirection::Right, window, cx)
                        });
                    }
                });
            }
        });

        #[cfg(not(target_os = "macos"))]
        workspace.register_action(|workspace, _: &ActivateMenuLeft, window, cx| {
            if let Some(titlebar) = workspace
                .titlebar_item()
                .and_then(|item| item.downcast::<TitleBar>().ok())
            {
                titlebar.update(cx, |titlebar, cx| {
                    if let Some(ref menu) = titlebar.application_menu {
                        menu.update(cx, |menu, cx| {
                            menu.navigate_menus_in_direction(ActivateDirection::Left, window, cx)
                        });
                    }
                });
            }
        });
    })
    .detach();
}

/// Whether the title bar can't be only over the panels, because something in it would cover the
/// tabs all the time.
fn needs_window_width(window: &Window, cx: &App) -> bool {
    keeps_menus_open(cx) || SystemWindowTabs::are_shown(window, cx)
}

fn apply_title_bar_visibility(
    workspace: &mut Workspace,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let visible = TitleBarSettings::is_title_bar_visible(window, cx);

    if !visible {
        workspace.clear_titlebar_item(window, cx);
    } else if workspace.titlebar_item().is_none() {
        let item = cx.new(|cx| TitleBar::new("title-bar", workspace, window, cx));
        workspace.set_titlebar_item(AnyView::from(item), window, cx);
    }

    #[cfg(target_os = "macos")]
    window.set_native_titlebar_visibility(visible);
}

pub struct TitleBar {
    left_half: Entity<PlatformTitleBar>,
    right_half: Entity<PlatformTitleBar>,
    project: Entity<Project>,
    workspace: WeakEntity<Workspace>,
    application_menu: Option<Entity<ApplicationMenu>>,
    _subscriptions: Vec<Subscription>,
}

impl Render for TitleBar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let title_bar_settings = *TitleBarSettings::get_global(cx);
        let all_menus_shown = self
            .application_menu
            .clone()
            .is_some_and(|menu| menu.update(cx, |menu, cx| menu.all_menus_shown(cx)));
        let project_items = self.render_project_items(all_menus_shown, cx);
        let user_menu = h_flex()
            .debug_selector(|| "title-bar-user-menu".into())
            .pr_1()
            .gap_1()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .when(title_bar_settings.show_user_menu, |this| {
                this.child(self.render_user_menu_button())
            })
            .into_any_element();

        let title_bar_place = self
            .workspace
            .read_with(cx, |workspace, _| workspace.title_bar_place())
            .log_err()
            .flatten();
        let is_over_panels = title_bar_place == Some(TitleBarPlace::OverPanels);
        let height = is_over_panels.then(|| TitleBarPlace::half_height(cx));
        for half in [&self.left_half, &self.right_half] {
            half.update(cx, |half, _| {
                half.set_button_layout(title_bar_settings.button_layout);
                half.set_height(height);
            });
        }

        if is_over_panels {
            self.set_children(&self.left_half, [project_items], cx);
            self.set_children(&self.right_half, [div().into_any_element(), user_menu], cx);
            return self
                .render_halves_over_panels(all_menus_shown)
                .into_any_element();
        }

        if show_menus(cx) {
            self.set_children(
                &self.left_half,
                self.application_menu
                    .clone()
                    .map(|menu| menu.into_any_element()),
                cx,
            );
            self.set_children(&self.right_half, None, cx);

            let height = platform_title_bar_height(window);
            let title_bar_color = self
                .left_half
                .update(cx, |half, cx| half.title_bar_color(window, cx));

            v_flex()
                .w_full()
                .child(self.render_joined_halves())
                .child(
                    h_flex()
                        .bg(title_bar_color)
                        .h(height)
                        .pl_2()
                        .justify_between()
                        .w_full()
                        .child(project_items)
                        .child(user_menu),
                )
                .into_any_element()
        } else {
            self.set_children(&self.left_half, [project_items], cx);
            self.set_children(&self.right_half, [user_menu], cx);
            self.render_joined_halves().into_any_element()
        }
    }
}

impl TitleBar {
    pub fn new(
        id: &'static str,
        workspace: &Workspace,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let project = workspace.project().clone();

        let platform_style = PlatformStyle::platform();
        let application_menu = match platform_style {
            PlatformStyle::Mac => {
                if option_env!("CODECRAFT_USE_CROSS_PLATFORM_MENU").is_some() {
                    Some(cx.new(|cx| ApplicationMenu::new(window, cx)))
                } else {
                    None
                }
            }
            PlatformStyle::Linux | PlatformStyle::Windows => {
                Some(cx.new(|cx| ApplicationMenu::new(window, cx)))
            }
        };

        let mut subscriptions = Vec::new();
        subscriptions.push(
            cx.observe(&workspace.weak_handle().upgrade().unwrap(), |_, _, cx| {
                cx.notify()
            }),
        );

        subscriptions.push(cx.observe_button_layout_changed(window, |_, _, cx| cx.notify()));
        if let Some(trusted_worktrees) = TrustedWorktrees::try_get_global(cx) {
            subscriptions.push(cx.subscribe(&trusted_worktrees, |_, _, _, cx| {
                cx.notify();
            }));
        }

        let [left_half, right_half] = [TitleBarHalf::Left, TitleBarHalf::Right].map(|half| {
            cx.new(|cx| {
                PlatformTitleBar::new((id, half as usize), cx)
                    .without_system_window_tabs()
                    .for_half(half)
            })
        });

        Self {
            left_half,
            right_half,
            application_menu,
            workspace: workspace.weak_handle(),
            project,
            _subscriptions: subscriptions,
        }
    }

    fn set_children(
        &self,
        half: &Entity<PlatformTitleBar>,
        children: impl IntoIterator<Item = AnyElement>,
        cx: &mut Context<Self>,
    ) {
        half.update(cx, |half, _| half.set_children(children));
    }

    fn render_joined_halves(&self) -> impl IntoElement + use<> {
        h_flex()
            .w_full()
            .child(div().flex_1().min_w_0().child(self.left_half.clone()))
            .child(div().flex_none().child(self.right_half.clone()))
    }

    /// The left half goes over everything up to the tabs, and only the open menus may go beyond
    /// that. The right half is always wide enough for the window's buttons, even when there's too
    /// little room for the panel below.
    fn render_halves_over_panels(&self, all_menus_shown: bool) -> impl IntoElement + use<> {
        let workspace = self.workspace.clone();
        let left_half = self.left_half.clone();
        let right_half = self.right_half.clone();
        canvas(
            move |bounds, window, cx| {
                let half_bounds = workspace
                    .read_with(cx, |workspace, _| workspace.title_bar_half_bounds())
                    .log_err()
                    .unwrap_or_default();
                let height = TitleBarPlace::half_height(cx);
                let border_color = cx.theme().colors().border;
                let half = |selector: &'static str| {
                    div()
                        .debug_selector(move || selector.into())
                        .occlude()
                        .flex()
                        .h(height)
                        .max_w(bounds.size.width)
                        .border_b_1()
                        .border_color(border_color)
                };
                let available_space = size(AvailableSpace::MaxContent, AvailableSpace::MinContent);

                let left_half_width = half_bounds.left_half_right - bounds.left();
                let mut left_half = half("title-bar-left-half")
                    .map(|this| {
                        if all_menus_shown {
                            this.min_w(left_half_width)
                        } else {
                            this.w(left_half_width)
                        }
                    })
                    .border_r_1()
                    .child(div().flex_1().child(left_half))
                    .into_any_element();
                left_half.prepaint_as_root(bounds.origin, available_space, window, cx);

                let mut right_half = half("title-bar-right-half")
                    .min_w(bounds.right() - half_bounds.right_half_left)
                    .border_l_1()
                    .child(div().flex_1().child(right_half))
                    .into_any_element();
                let right_half_size = right_half.layout_as_root(available_space, window, cx);
                right_half.prepaint_at(
                    point(bounds.right() - right_half_size.width, bounds.top()),
                    window,
                    cx,
                );
                (left_half, right_half)
            },
            |_, (mut left_half, mut right_half), window, cx| {
                left_half.paint(window, cx);
                right_half.paint(window, cx);
            },
        )
        .w_full()
        .h_0()
    }

    fn render_project_items(&self, all_menus_shown: bool, cx: &mut Context<Self>) -> AnyElement {
        // The project items make room when the menu bar is expanded -- except in accessible mode,
        // where the menu bar is always expanded but those controls must still remain reachable.
        let show_project_items = TitleBarSettings::get_global(cx).show_project_items
            && (!all_menus_shown || show_menus(cx) || cx.accessible_mode());

        h_flex()
            .h_full()
            .gap_0p5()
            .children(self.application_menu.clone().filter(|_| !show_menus(cx)))
            .children(self.render_restricted_mode(cx))
            .when(show_project_items, |this| {
                this.child(self.render_add_project_button())
                    .children(self.render_project_host(cx))
            })
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .into_any_element()
    }

    fn render_remote_project_connection(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let workspace = self.workspace.clone();

        let options = self.project.read(cx).remote_connection_options(cx)?;
        let host: SharedString = options.display_name().into();

        let (tooltip_title, icon) = match options {
            RemoteConnectionOptions::Ssh(_) => ("Remote Project", IconName::Server),
            RemoteConnectionOptions::Wsl(_) => ("Remote Project", IconName::Linux),
            RemoteConnectionOptions::Docker(_dev_container_connection) => {
                ("Dev Container", IconName::Box)
            }
            #[cfg(any(test, feature = "test-support"))]
            RemoteConnectionOptions::Mock(_) => ("Mock Remote Project", IconName::Server),
        };

        let (indicator_color, meta) = match self.project.read(cx).remote_connection_state(cx)? {
            remote::ConnectionState::Connecting => (Color::Info, format!("Connecting to: {host}")),
            remote::ConnectionState::Connected => (Color::Success, format!("Connected to: {host}")),
            remote::ConnectionState::HeartbeatMissed => (
                Color::Warning,
                format!("Connection attempt to {host} missed. Retrying..."),
            ),
            remote::ConnectionState::Reconnecting => (
                Color::Warning,
                format!("Lost connection to {host}. Reconnecting..."),
            ),
            remote::ConnectionState::Disconnected => {
                (Color::Error, format!("Disconnected from {host}"))
            }
        };

        let icon_color = match self.project.read(cx).remote_connection_state(cx)? {
            remote::ConnectionState::Connecting => Color::Info,
            remote::ConnectionState::Connected => Color::Default,
            remote::ConnectionState::HeartbeatMissed => Color::Warning,
            remote::ConnectionState::Reconnecting => Color::Warning,
            remote::ConnectionState::Disconnected => Color::Error,
        };

        let meta = SharedString::from(meta);

        Some(
            PopoverMenu::new("remote-project-menu")
                .menu(move |window, cx| {
                    let workspace_entity = workspace.upgrade()?;
                    let fs = workspace_entity.read(cx).project().read(cx).fs().clone();
                    Some(recent_projects::RemoteServerProjects::popover(
                        fs,
                        workspace.clone(),
                        None,
                        window,
                        cx,
                    ))
                })
                .trigger_with_tooltip(
                    ButtonLike::new("remote_project")
                        .selected_style(ButtonStyle::Tinted(TintColor::Accent))
                        .child(
                            h_flex()
                                .gap_2()
                                .max_w_32()
                                .child(
                                    IconWithIndicator::new(
                                        Icon::new(icon).size(IconSize::Small).color(icon_color),
                                        Some(Indicator::dot().color(indicator_color)),
                                    )
                                    .indicator_border_color(Some(
                                        cx.theme().colors().title_bar_background,
                                    ))
                                    .into_any_element(),
                                )
                                .child(Label::new(host).size(LabelSize::Small).truncate()),
                        ),
                    move |_window, cx| {
                        Tooltip::with_meta(
                            tooltip_title,
                            Some(&OpenRemote::default()),
                            meta.clone(),
                            cx,
                        )
                    },
                )
                .anchor(gpui::Anchor::TopLeft)
                .into_any_element(),
        )
    }

    pub fn render_restricted_mode(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let has_restricted_worktrees =
            TrustedWorktrees::has_restricted_worktrees(&self.project.read(cx).worktree_store(), cx);
        if !has_restricted_worktrees {
            return None;
        }

        let button = Button::new("restricted_mode_trigger", "Restricted Mode")
            .style(ButtonStyle::Tinted(TintColor::Warning))
            .label_size(LabelSize::Small)
            .color(Color::Warning)
            .start_icon(
                Icon::new(IconName::Warning)
                    .size(IconSize::Small)
                    .color(Color::Warning),
            )
            .tooltip(|_, cx| {
                Tooltip::with_meta(
                    "You're in Restricted Mode",
                    Some(&ToggleWorktreeSecurity),
                    "Mark this project as trusted and unlock all features",
                    cx,
                )
            })
            .on_click({
                cx.listener(move |this, _, window, cx| {
                    this.workspace
                        .update(cx, |workspace, cx| {
                            workspace.show_worktree_trust_security_modal(true, window, cx)
                        })
                        .log_err();
                })
            });

        if ui::utils::MACOS_SDK_26_OR_LATER {
            // Make up for Tahoe's traffic light buttons having less spacing around them
            Some(div().child(button).ml_0p5().into_any_element())
        } else {
            Some(button.into_any_element())
        }
    }

    pub fn render_project_host(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.project.read(cx).is_via_remote_server() {
            return self.render_remote_project_connection(cx);
        }

        if self.project.read(cx).is_disconnected(cx) {
            return Some(
                Button::new("disconnected", "Disconnected")
                    .disabled(true)
                    .color(Color::Disabled)
                    .label_size(LabelSize::Small)
                    .into_any_element(),
            );
        }

        None
    }

    fn render_add_project_button(&self) -> impl IntoElement {
        let workspace = self.workspace.clone();
        PopoverMenu::new("add-project-menu")
            .menu(move |window, cx| {
                let window_project_groups = workspace
                    .upgrade()?
                    .read(cx)
                    .multi_workspace()
                    .and_then(|multi_workspace| multi_workspace.upgrade())
                    .map(|multi_workspace| multi_workspace.read(cx).project_group_keys())
                    .unwrap_or_default();
                Some(AddProjectPopover::popover(
                    workspace.clone(),
                    window_project_groups,
                    window,
                    cx,
                ))
            })
            .trigger_with_tooltip(
                IconButton::new("add-project", IconName::FolderAdd)
                    .icon_size(IconSize::Small)
                    .tab_index(0isize)
                    .aria_label("Add project")
                    .selected_style(ButtonStyle::Tinted(TintColor::Accent)),
                |_window, cx| Tooltip::for_action("Add Project", &OpenRecent::default(), cx),
            )
            .anchor(Anchor::TopLeft)
    }

    pub fn render_user_menu_button(&mut self) -> impl Element {
        PopoverMenu::new("user-menu")
            .trigger(
                ButtonLike::new("user-menu")
                    .aria_label("Settings menu")
                    .tab_index(0isize)
                    .child(Icon::new(IconName::ChevronDown).size(IconSize::Small)),
            )
            .menu(move |window, cx| {
                ContextMenu::build(window, cx, |menu, _, _| {
                    menu.action("Settings", codecraft_actions::OpenSettings.boxed_clone())
                        .action("Keymap", Box::new(codecraft_actions::OpenKeymap))
                        .action(
                            "Themes…",
                            codecraft_actions::theme_selector::Toggle::default().boxed_clone(),
                        )
                        .action(
                            "Icon Themes…",
                            codecraft_actions::icon_theme_selector::Toggle::default().boxed_clone(),
                        )
                        .action(
                            "Extensions",
                            codecraft_actions::Extensions::default().boxed_clone(),
                        )
                })
                .into()
            })
            .anchor(Anchor::TopRight)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{
        AnyWindowHandle, Empty, EntityId, SystemWindowTab, SystemWindowTabController,
        TestAppContext, VisualTestContext,
    };
    use gpui::{Bounds, Menu, MenuItem, Modifiers, Pixels};
    use settings::TitleBarVisibility;
    use workspace::{
        MultiWorkspace,
        dock::{DockPosition, test::TestPanel},
    };

    #[gpui::test]
    async fn test_title_bar_visibility(cx: &mut TestAppContext) {
        let (workspace, cx) = init_test(TitleBarVisibility::Never, cx).await;
        assert!(!shows_title_bar(cx));

        set_visibility(Some(TitleBarVisibility::Always), cx);
        assert!(shows_title_bar(cx));
        let title_bar = title_bar_id(&workspace, cx);

        cx.update_global::<SettingsStore, _>(|store, cx| {
            store.update_user_settings(cx, |settings| {
                settings.title_bar.get_or_insert_default().show_menus = Some(true);
            });
        });
        cx.run_until_parked();
        assert_eq!(title_bar_id(&workspace, cx), title_bar);

        toggle_fullscreen(&workspace, cx);
        assert!(shows_title_bar(cx));

        set_visibility(Some(TitleBarVisibility::HideInFullScreen), cx);
        assert!(!shows_title_bar(cx));

        toggle_fullscreen(&workspace, cx);
        assert!(shows_title_bar(cx));

        toggle_fullscreen(&workspace, cx);
        assert!(!shows_title_bar(cx));

        toggle_fullscreen(&workspace, cx);
        set_visibility(Some(TitleBarVisibility::Never), cx);
        assert!(!shows_title_bar(cx));

        set_visibility(None, cx);
        assert!(shows_title_bar(cx));
    }

    #[gpui::test]
    async fn test_title_bar_is_over_the_panels(cx: &mut TestAppContext) {
        cx.update(|cx| {
            let menus = [
                "CodeCraft",
                "File",
                "Edit",
                "Selection",
                "View",
                "Go",
                "Window",
                "Help",
                "Another",
            ];
            cx.set_menus(menus.map(|name| {
                Menu::new(name).items([MenuItem::action("Item", OpenRecent::default())])
            }));
        });
        let (workspace, cx) = init_test(TitleBarVisibility::Always, cx).await;
        let window_width = cx.update(|window, _| window.viewport_size().width);
        add_panel(&workspace, DockPosition::Right, cx);
        add_panel(&workspace, DockPosition::Left, cx);
        let (left_half, right_half) = halves(cx);
        let (left_half, right_half) = (left_half.unwrap(), right_half.unwrap());
        assert_eq!(left_half.origin, point(px(0.), px(0.)));
        assert_eq!(left_half.size.width, px(300.));
        assert_eq!(right_half.left(), window_width - px(300.));
        for icon in ["ICON-Menu", "ICON-FolderAdd"] {
            assert!(left_half.contains(&cx.debug_bounds(icon).unwrap().center()));
        }
        let user_menu = cx.debug_bounds("title-bar-user-menu").unwrap();
        assert!(right_half.contains(&user_menu.center()));
        assert!(right_half.right() - user_menu.right() < px(5.));

        // The open menus don't fit, so they go over the tabs.
        let menu_button = cx.debug_bounds("ICON-Menu").unwrap();
        cx.simulate_click(menu_button.center(), Modifiers::none());
        cx.run_until_parked();
        let (open_left_half, open_right_half) = halves(cx);
        assert!(open_left_half.unwrap().size.width > left_half.size.width);
        assert_eq!(open_right_half, Some(right_half));

        // Always open, they would cover the tabs for good.
        cx.update_global::<SettingsStore, _>(|store, cx| {
            store.update_user_settings(cx, |settings| {
                settings.title_bar.get_or_insert_default().show_menus = Some(true);
            });
        });
        assert_eq!(halves(cx), (None, None));
        assert!(shows_title_bar(cx));
    }

    fn add_panel(
        workspace: &Entity<Workspace>,
        position: DockPosition,
        cx: &mut VisualTestContext,
    ) {
        workspace.update_in(cx, |workspace, window, cx| {
            let panel = cx.new(|cx| TestPanel::new(position, 100, cx));
            workspace.add_panel(panel, window, cx);
            if position == DockPosition::Left {
                workspace.toggle_left_dock(window, cx);
            }
        });
    }

    fn halves(cx: &mut VisualTestContext) -> (Option<Bounds<Pixels>>, Option<Bounds<Pixels>>) {
        cx.run_until_parked();
        (
            cx.debug_bounds("title-bar-left-half"),
            cx.debug_bounds("title-bar-right-half"),
        )
    }

    #[gpui::test]
    async fn test_window_tabs_stay_mounted_without_title_bar(cx: &mut TestAppContext) {
        let other_window = cx.add_window(|_, _| Empty);
        let (workspace, cx) = init_test(TitleBarVisibility::Never, cx).await;
        workspace.update_in(cx, |_, window, cx| {
            let workspace_window = window.window_handle();
            SystemWindowTabController::add_tab(
                cx,
                workspace_window.window_id(),
                Vec::from([
                    SystemWindowTab::new(SharedString::from("workspace"), workspace_window),
                    SystemWindowTab::new(
                        SharedString::from("other"),
                        AnyWindowHandle::from(other_window),
                    ),
                ]),
            );
            SystemWindowTabController::set_visible(cx, true);
            cx.notify();
        });
        cx.run_until_parked();
        assert!(!shows_title_bar(cx));
        assert!(window_tabs_mounted(cx));

        set_visibility(Some(TitleBarVisibility::HideInFullScreen), cx);
        assert!(shows_title_bar(cx));
        assert!(window_tabs_mounted(cx));

        toggle_fullscreen(&workspace, cx);
        assert!(!shows_title_bar(cx));
        assert!(window_tabs_mounted(cx));
    }

    async fn init_test(
        visibility: TitleBarVisibility,
        cx: &mut TestAppContext,
    ) -> (Entity<Workspace>, &mut VisualTestContext) {
        cx.update(|cx| {
            let mut settings = SettingsStore::test(cx);
            settings.update_user_settings(cx, |settings| {
                settings.title_bar.get_or_insert_default().show = Some(visibility);
            });
            cx.set_global(settings);
            cx.set_global(db::AppDatabase::test_new());
            theme_settings::init(theme::LoadThemes::JustBase, cx);
            command_palette_hooks::init(cx);
        });
        let project = Project::test(fs::FakeFs::new(cx.executor()), [], cx).await;
        cx.update(|cx| {
            init(cx);
        });
        let (multi_workspace, cx) =
            cx.add_window_view(|window, cx| MultiWorkspace::test_new(project, window, cx));
        let workspace =
            multi_workspace.read_with(cx, |multi_workspace, _| multi_workspace.workspace().clone());
        cx.run_until_parked();
        (workspace, cx)
    }

    fn set_visibility(visibility: Option<TitleBarVisibility>, cx: &mut VisualTestContext) {
        cx.update_global::<SettingsStore, _>(|store, cx| {
            store.update_user_settings(cx, |settings| {
                settings.title_bar.get_or_insert_default().show = visibility;
            });
        });
        cx.run_until_parked();
    }

    fn toggle_fullscreen(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) {
        workspace.update_in(cx, |_, window, _| window.toggle_fullscreen());
        cx.run_until_parked();
    }

    fn shows_title_bar(cx: &mut VisualTestContext) -> bool {
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        cx.debug_bounds("titlebar-region").is_some()
    }

    fn title_bar_id(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Option<EntityId> {
        workspace.read_with(cx, |workspace, _| {
            workspace.titlebar_item().map(|item| item.entity_id())
        })
    }

    fn window_tabs_mounted(cx: &mut VisualTestContext) -> bool {
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        cx.debug_bounds("system-window-tabs")
            .is_some_and(|bounds| bounds.size.height > px(0.))
    }
}
