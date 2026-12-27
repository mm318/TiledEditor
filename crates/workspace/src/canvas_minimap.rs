//! An overview of the whole canvas, which is also a way to move around on it.

use gpui::{
    Bounds, ContentMask, DispatchPhase, Element, Entity, GlobalElementId, Hitbox, HitboxBehavior,
    InspectorElementId, LayoutId, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    PinchEvent, Pixels, Point, ScrollEvent, SharedString, Size, Style, Subscription, SwipeEvent,
    TextAlign, TextRun, WeakEntity, Window, fill, outline, point, px, relative,
};
use theme::ActiveTheme as _;
use ui::prelude::*;
use util::ResultExt as _;

use crate::{
    Workspace,
    canvas::Canvas,
    mouse_gestures::{MouseGesture, ZoomCanvas},
};

/// The width of the minimap relative to its height.
pub(crate) const MINIMAP_ASPECT_RATIO: f32 = 1.5;
/// How large windows are drawn at most, so that a few of them don't fill the whole map.
const MAX_SCALE: f32 = 0.12;
/// The space around what the map shows, relative to its size.
const MARGIN: f32 = 0.06;
const TITLE_SIZE: Pixels = px(9.);
const TITLE_PADDING: Pixels = px(3.);
const MIN_TITLE_WIDTH: Pixels = px(20.);

/// How the canvas maps to the minimap.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Projection {
    /// The position on the canvas at the top left of the map.
    origin: Point<Pixels>,
    scale: f32,
}

impl Projection {
    /// Fits a part of the canvas in the middle of the map.
    fn fitting(content: Bounds<Pixels>, map: Size<Pixels>) -> Self {
        let margin = 1. + 2. * MARGIN;
        let scale = (map.width / (content.size.width * margin))
            .min(map.height / (content.size.height * margin))
            .min(MAX_SCALE);
        let map_center = point(map.width, map.height) / 2.;
        Self {
            origin: content.center() - map_center / scale,
            scale,
        }
    }

    fn to_canvas(self, position: Point<Pixels>) -> Point<Pixels> {
        self.origin + position / self.scale
    }

    fn to_map(self, bounds: Bounds<Pixels>) -> Bounds<Pixels> {
        Bounds::new(
            (bounds.origin - self.origin) * self.scale,
            bounds.size.map(|length| length * self.scale),
        )
    }
}

pub(crate) struct CanvasMinimap {
    workspace: WeakEntity<Workspace>,
    canvas: Entity<Canvas>,
    /// The projection from when a drag started. The map covers what is in view as well as all
    /// windows, so without this it would rescale under the mouse while the view moves.
    drag: Option<Projection>,
    _canvas_subscription: Subscription,
}

impl CanvasMinimap {
    pub(crate) fn new(
        workspace: WeakEntity<Workspace>,
        canvas: Entity<Canvas>,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            _canvas_subscription: cx.observe(&canvas, |_, _, cx| cx.notify()),
            workspace,
            canvas,
            drag: None,
        }
    }

    fn projection(&self, map: Size<Pixels>, cx: &App) -> Projection {
        self.drag.unwrap_or_else(|| {
            let canvas = self.canvas.read(cx);
            let content = canvas
                .window_positions()
                .fold(canvas.view_bounds(), |content, (_, bounds)| {
                    content.union(&bounds)
                });
            Projection::fitting(content, map)
        })
    }

    fn stop_dragging(&mut self, cx: &mut Context<Self>) {
        self.drag = None;
        cx.notify();
    }

    /// Brings what the map shows at a position to the middle of the view.
    fn go_to(&mut self, position: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(projection) = self.drag else {
            return;
        };
        self.canvas.update(cx, |canvas, cx| {
            canvas.center_on(projection.to_canvas(position), cx)
        });
        if let Some(workspace) = self.workspace.upgrade() {
            let main_pane = workspace.read(cx).main_pane().clone();
            main_pane.update(cx, |pane, cx| pane.activate_canvas(window, cx));
        }
    }
}

impl Render for CanvasMinimap {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("canvas-minimap")
            .debug_selector(|| "CANVAS-MINIMAP".into())
            .role(gpui::Role::Image)
            .aria_label("Minimap of the canvas")
            .size_full()
            // The dock above has a border on the same side.
            .border_l_1()
            .border_t_1()
            .border_color(cx.theme().colors().border)
            .bg(cx.theme().colors().background)
            .child(MinimapElement {
                minimap: cx.entity(),
            })
    }
}

/// A window to draw, relative to the map.
struct WindowMark {
    bounds: Bounds<Pixels>,
    title: SharedString,
    is_active: bool,
    is_agent: bool,
}

struct MinimapElement {
    minimap: Entity<CanvasMinimap>,
}

struct MinimapPrepaint {
    hitbox: Hitbox,
    projection: Projection,
    windows: Vec<WindowMark>,
    view: Bounds<Pixels>,
}

impl MinimapElement {
    fn paint_window(mark: WindowMark, origin: Point<Pixels>, window: &mut Window, cx: &mut App) {
        let colors = cx.theme().colors();
        let bounds = mark.bounds + origin;
        let (border_color, border_width) = if mark.is_agent {
            (cx.theme().players().agent().cursor, px(2.))
        } else if mark.is_active {
            (colors.border_focused, px(1.))
        } else {
            (colors.border, px(1.))
        };
        let (background, text_color) = if mark.is_active {
            (colors.element_selected, colors.text)
        } else {
            (colors.editor_background, colors.text_muted)
        };
        window.paint_quad(fill(bounds, colors.editor_background));
        window.paint_quad(fill(bounds, background));
        window.paint_quad(
            outline(bounds, border_color, Default::default()).border_widths(border_width),
        );

        let title_bounds = bounds.inset(TITLE_PADDING);
        let line_height = TITLE_SIZE * 1.3;
        if title_bounds.size.width < MIN_TITLE_WIDTH || title_bounds.size.height < line_height {
            return;
        }
        let run = window.text_style().to_run(mark.title.len());
        let line = window.text_system().shape_line(
            mark.title,
            TITLE_SIZE,
            &[TextRun {
                color: text_color,
                ..run
            }],
            None,
        );
        let mask = ContentMask {
            bounds: title_bounds,
        };
        window.with_content_mask(Some(mask), |window| {
            line.paint(
                title_bounds.origin,
                line_height,
                TextAlign::Left,
                None,
                window,
                cx,
            )
            .log_err();
        });
    }

    /// Lets scrolling move the canvas by as much as it does on the canvas itself.
    fn paint_scroll_listeners(&self, prepaint: &MinimapPrepaint, window: &mut Window, cx: &App) {
        let canvas = self.minimap.read(cx).canvas.clone();
        window.on_mouse_event({
            let canvas = canvas.clone();
            let hitbox = prepaint.hitbox.clone();
            move |event: &ScrollEvent, phase, window, cx| {
                if phase == DispatchPhase::Bubble && hitbox.should_handle_scroll(window) {
                    let zooms = Canvas::has_gesture::<ZoomCanvas>(
                        MouseGesture::Scroll,
                        event.modifiers,
                        cx,
                    );
                    canvas.update(cx, |canvas, cx| {
                        if zooms {
                            canvas.zoom_by_scrolling(event.delta, canvas.viewport_center(), cx);
                        } else {
                            canvas.pan_by_scrolling(event.delta, cx);
                        }
                    });
                    cx.stop_propagation();
                }
            }
        });
        window.on_mouse_event({
            let canvas = canvas.clone();
            let hitbox = prepaint.hitbox.clone();
            move |event: &SwipeEvent, phase, window, cx| {
                if phase == DispatchPhase::Bubble && hitbox.should_handle_scroll(window) {
                    canvas.update(cx, |canvas, cx| canvas.pan_by(event.delta, cx));
                    cx.stop_propagation();
                }
            }
        });
        window.on_mouse_event({
            let hitbox = prepaint.hitbox.clone();
            move |event: &PinchEvent, phase, window, cx| {
                if phase == DispatchPhase::Bubble && hitbox.should_handle_scroll(window) {
                    canvas.update(cx, |canvas, cx| {
                        canvas.zoom_by_pinching(event.delta, canvas.viewport_center(), cx);
                    });
                    cx.stop_propagation();
                }
            }
        });
    }

    fn paint_mouse_listeners(&self, prepaint: &MinimapPrepaint, window: &mut Window) {
        let map = prepaint.hitbox.bounds;
        window.on_mouse_event({
            let minimap = self.minimap.clone();
            let hitbox = prepaint.hitbox.clone();
            let projection = prepaint.projection;
            move |event: &MouseDownEvent, phase, window, cx| {
                if phase == DispatchPhase::Bubble
                    && event.button == MouseButton::Left
                    && hitbox.is_hovered(window)
                {
                    minimap.update(cx, |minimap, cx| {
                        minimap.drag = Some(projection);
                        minimap.go_to(event.position - map.origin, window, cx);
                    });
                    // Focus stays where it is, so that looking around doesn't interrupt typing.
                    window.prevent_default();
                    cx.stop_propagation();
                }
            }
        });
        window.on_mouse_event({
            let minimap = self.minimap.clone();
            move |event: &MouseMoveEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture || minimap.read(cx).drag.is_none() {
                    return;
                }
                minimap.update(cx, |minimap, cx| {
                    if event.pressed_button == Some(MouseButton::Left) {
                        minimap.go_to(event.position - map.origin, window, cx);
                    } else {
                        // The button was released where this window couldn't see it.
                        minimap.stop_dragging(cx);
                    }
                });
                cx.stop_propagation();
            }
        });
        window.on_mouse_event({
            let minimap = self.minimap.clone();
            move |event: &MouseUpEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture
                    && event.button == MouseButton::Left
                    && minimap.read(cx).drag.is_some()
                {
                    minimap.update(cx, |minimap, cx| minimap.stop_dragging(cx));
                    cx.stop_propagation();
                }
            }
        });
    }
}

impl Element for MinimapElement {
    type RequestLayoutState = ();
    type PrepaintState = MinimapPrepaint;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = relative(1.).into();
        (window.request_layout(style, None, cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let minimap = self.minimap.read(cx);
        let projection = minimap.projection(bounds.size, cx);
        let canvas = minimap.canvas.read(cx);
        let windows = canvas
            .window_positions()
            .map(|(pane, bounds)| WindowMark {
                bounds: projection.to_map(bounds),
                title: pane.read(cx).title(cx),
                is_active: canvas.active_window() == Some(pane),
                is_agent: canvas.agent_window() == Some(pane),
            })
            .collect();
        MinimapPrepaint {
            hitbox: window.insert_hitbox(bounds, HitboxBehavior::Normal),
            projection,
            windows,
            view: projection.to_map(canvas.view_bounds()),
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.paint_mouse_listeners(prepaint, window);
        self.paint_scroll_listeners(prepaint, window, cx);
        let windows = std::mem::take(&mut prepaint.windows);
        if windows.is_empty() {
            return;
        }
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            for mark in windows {
                Self::paint_window(mark, bounds.origin, window, cx);
            }
            let color = cx.theme().colors().text;
            window.paint_quad(
                outline(
                    prepaint.view + bounds.origin,
                    color.opacity(0.6),
                    Default::default(),
                )
                .background(color.opacity(0.06)),
            );
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        MultiWorkspace, SplitDirection,
        dock::{DockPosition, test::TestPanel},
        item::test::{TestItem, TestProjectItem},
    };
    use gpui::{Modifiers, ScrollDelta, TestAppContext, TouchPhase, VisualTestContext};
    use project::{FakeFs, Project};
    use serde_json::json;
    use util::path;

    fn assert_near(actual: Point<Pixels>, expected: Point<Pixels>) {
        let distance = actual - expected;
        assert!(
            distance.x.abs() < px(1.) && distance.y.abs() < px(1.),
            "{actual:?} is not near {expected:?}"
        );
    }

    #[gpui::test]
    async fn test_moving_around_with_the_minimap(cx: &mut TestAppContext) {
        crate::tests::init_test(cx);
        let fs = FakeFs::new(cx.executor());
        fs.insert_tree(path!("/root"), json!({})).await;
        let project = Project::test(fs, [path!("/root").as_ref()], cx).await;
        let (multi_workspace, cx) =
            cx.add_window_view(|window, cx| MultiWorkspace::test_new(project, window, cx));
        let workspace = multi_workspace.read_with(cx, |this, _| this.workspace().clone());
        let tab = workspace.update_in(cx, |workspace, window, cx| {
            let panel = cx.new(|cx| TestPanel::new(DockPosition::Right, 100, cx));
            workspace.add_panel(panel, window, cx);
            workspace.open_panel::<TestPanel>(window, cx);
            for (id, name) in [(1, "one.rs"), (2, "two.rs"), (3, "three.rs")] {
                let item = cx.new(|cx| {
                    TestItem::new(cx)
                        .on_canvas()
                        .with_project_items(&[TestProjectItem::new(id, name, cx)])
                });
                workspace.open_item_beside(Box::new(item), SplitDirection::Right, window, cx);
            }
            let tab = cx.new(|cx| TestItem::new(cx).with_label("results"));
            workspace.open_item(Box::new(tab.clone()), None, true, window, cx);
            tab
        });
        cx.run_until_parked();
        workspace.read_with(cx, |workspace, cx| {
            let active_item = workspace.active_item(cx).unwrap();
            assert_eq!(active_item.item_id(), tab.entity_id());
        });

        let canvas = workspace.read_with(cx, |workspace, _| workspace.canvas().clone());
        let minimap = workspace.read_with(cx, |workspace, _| workspace.canvas_minimap.clone());
        // Its border isn't part of the map.
        let map = cx.debug_bounds("CANVAS-MINIMAP").unwrap();
        let map = Bounds::from_corners(map.origin + point(px(1.), px(1.)), map.bottom_right());
        let projection = |cx: &VisualTestContext| {
            minimap.read_with(cx, |map_, cx| map_.projection(map.size, cx))
        };
        let center = |cx: &VisualTestContext| {
            canvas.read_with(cx, |canvas, _| canvas.view_bounds().center())
        };
        let windows = canvas.read_with(cx, |canvas, _| {
            canvas
                .window_positions()
                .map(|(_, bounds)| bounds.center())
                .collect::<Vec<_>>()
        });
        assert_eq!(windows.len(), 3);

        // Pressing the mouse button goes to that position, and shows the canvas.
        let before = projection(cx);
        let mark = |position: Point<Pixels>| map.origin + (position - before.origin) * before.scale;
        cx.simulate_mouse_down(mark(windows[0]), MouseButton::Left, Modifiers::default());
        cx.run_until_parked();
        assert_near(center(cx), windows[0]);
        workspace.read_with(cx, |workspace, cx| {
            assert!(workspace.main_pane().read(cx).shows_canvas());
        });

        // Dragging moves the view along at the same scale, also outside of the map.
        cx.simulate_mouse_move(mark(windows[2]), MouseButton::Left, Modifiers::default());
        assert_near(center(cx), windows[2]);
        assert_eq!(projection(cx), before);
        let outside = map.origin - point(px(50.), px(20.));
        cx.simulate_mouse_move(outside, MouseButton::Left, Modifiers::default());
        assert_near(center(cx), before.to_canvas(outside - map.origin));

        // Nothing moves anymore once the button is released.
        cx.simulate_mouse_up(outside, MouseButton::Left, Modifiers::default());
        let last_center = center(cx);
        cx.simulate_mouse_move(mark(windows[1]), None, Modifiers::default());
        assert_near(center(cx), last_center);
    }

    #[gpui::test]
    async fn test_scrolling_on_the_minimap(cx: &mut TestAppContext) {
        crate::tests::init_test(cx);
        let project = Project::test(FakeFs::new(cx.executor()), [], cx).await;
        let (multi_workspace, cx) =
            cx.add_window_view(|window, cx| MultiWorkspace::test_new(project, window, cx));
        let workspace = multi_workspace.read_with(cx, |this, _| this.workspace().clone());
        workspace.update_in(cx, |workspace, window, cx| {
            let panel = cx.new(|cx| TestPanel::new(DockPosition::Right, 100, cx));
            workspace.add_panel(panel, window, cx);
            workspace.open_panel::<TestPanel>(window, cx);
            let file = cx.new(|cx| {
                TestItem::new(cx)
                    .on_canvas()
                    .with_project_items(&[TestProjectItem::new(1, "one.rs", cx)])
            });
            workspace.open_item(Box::new(file), None, true, window, cx);
            let tab = cx.new(|cx| TestItem::new(cx).with_label("results"));
            workspace.open_item(Box::new(tab), None, true, window, cx);
        });
        cx.run_until_parked();

        let canvas = workspace.read_with(cx, |workspace, _| workspace.canvas().clone());
        let camera = |cx: &VisualTestContext| canvas.read_with(cx, |canvas, _| canvas.camera());
        let active_item = |cx: &mut VisualTestContext| {
            workspace.read_with(cx, |workspace, cx| {
                workspace.active_item(cx).unwrap().item_id()
            })
        };
        let position = cx.debug_bounds("CANVAS-MINIMAP").unwrap().center();
        let scroll = |delta, modifiers, cx: &mut VisualTestContext| {
            cx.simulate_event(ScrollEvent {
                position,
                delta,
                modifiers,
                ..Default::default()
            });
            cx.run_until_parked();
        };

        let item = active_item(cx);
        let before = camera(cx);
        let distance = point(px(30.), px(-20.));
        scroll(ScrollDelta::Pixels(distance), Modifiers::none(), cx);
        assert_eq!(camera(cx).origin, before.origin - distance / before.zoom);
        scroll(ScrollDelta::Pixels(-distance), Modifiers::alt(), cx);
        assert_eq!(camera(cx), before);
        scroll(ScrollDelta::Lines(point(0., -3.)), Modifiers::none(), cx);
        assert_eq!(camera(cx).origin.x, before.origin.x);
        assert!(camera(cx).origin.y > before.origin.y);

        let before = camera(cx);
        cx.simulate_event(SwipeEvent {
            position,
            delta: distance,
            modifiers: Modifiers::none(),
            phase: TouchPhase::Moved,
        });
        assert_eq!(camera(cx).origin, before.origin - distance / before.zoom);

        // There's no position on the canvas under the mouse, so the middle stays in place.
        let center = canvas.read_with(cx, |canvas, _| canvas.view_bounds().center());
        let before = camera(cx);
        let secondary = cx.read(Modifiers::secondary_key);
        scroll(ScrollDelta::Lines(point(0., -3.)), secondary, cx);
        assert!(camera(cx).zoom < before.zoom);
        assert_near(
            canvas.read_with(cx, |canvas, _| canvas.view_bounds().center()),
            center,
        );

        // Looking around doesn't hide the active tab.
        assert_eq!(active_item(cx), item);
    }

    #[test]
    fn test_projection_fits_the_content() {
        let content = Bounds::new(
            point(px(-1000.), px(500.)),
            gpui::size(px(8000.), px(2000.)),
        );
        let map = gpui::size(px(240.), px(160.));
        let projection = Projection::fitting(content, map);
        let bounds = projection.to_map(content);
        assert_near(bounds.center(), point(px(120.), px(80.)));
        assert!(Bounds::new(Point::default(), map).contains(&bounds.origin));
        assert!(Bounds::new(Point::default(), map).contains(&bounds.bottom_right()));
        assert_near(projection.to_canvas(bounds.origin), content.origin);

        // Little content isn't blown up.
        let content = Bounds::new(Point::default(), gpui::size(px(100.), px(100.)));
        assert_eq!(Projection::fitting(content, map).scale, MAX_SCALE);
    }
}
