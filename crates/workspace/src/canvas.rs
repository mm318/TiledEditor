//! The canvas that files are open on. Each file has a window, which is a [`Pane`] that holds
//! nothing else.

use crate::{
    DraggedSelection, NewFile, Pane, SplitDirection, Workspace,
    canvas_layout::{
        CELL_SIZE, CanvasLayout, DEFAULT_WINDOW_SIZE, GridBounds, ResizeEdges, nearest_cell,
    },
    mouse_gestures::{MouseGesture, PanCanvas, ZoomCanvas},
    welcome::WelcomePage,
};
use collections::HashMap;
use gpui::{
    Action, AnyElement, AnyView, App, Bounds, BoxShadow, ContentMask, Context, Corners,
    CursorStyle, DispatchPhase, Element, ElementId, ElementTransform, Entity, EntityId,
    EventEmitter, ExternalPaths, FocusHandle, Focusable as _, GlobalElementId, Hitbox,
    HitboxBehavior, Hsla, InputEvent as _, InspectorElementId, KeyContext, KeyDownEvent, LayoutId,
    Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PinchEvent, Pixels,
    Point, Render, ScrollDelta, ScrollEvent, Size, Style, StyleRefinement, SwipeEvent, TouchPhase,
    WeakEntity, Window, actions, fill, outline, point, px, relative, size,
};
use project::Project;
use std::time::{Duration, Instant};
use ui::prelude::*;

actions!(
    canvas,
    [
        /// Zooms in on the canvas.
        ZoomIn,
        /// Zooms out of the canvas.
        ZoomOut,
        /// Shows the canvas at its actual size.
        ResetZoom,
        /// Shows all windows on the canvas.
        ZoomToFit,
    ]
);

pub(crate) const MIN_ZOOM: f32 = 0.1;
pub(crate) const MAX_ZOOM: f32 = 2.;
const ZOOM_STEP: f32 = 1.2;

/// Half the distance between adjacent windows, in canvas pixels.
const GUTTER: Pixels = px(4.);
/// How far from the edge of a window it can be grabbed to resize it, in screen pixels.
const RESIZE_REACH: Pixels = px(5.);
/// The same, but over the contents of the window.
const INNER_RESIZE_REACH: Pixels = px(2.);
/// How far the mouse has to move for a click to become a drag.
const DRAG_THRESHOLD: Pixels = px(4.);
/// How far windows stay from the edge of the viewport when they're brought into view.
const REVEAL_MARGIN: Pixels = px(16.);
/// How far a line of the scroll wheel pans.
const WHEEL_LINE_HEIGHT: Pixels = px(40.);
const MIN_GRID_SPACING: Pixels = px(20.);

/// How long the camera takes to cover most of the way to its target.
const CAMERA_SMOOTHING: Duration = Duration::from_millis(50);
/// How long after panning with the wheel over empty canvas more scrolling keeps panning, even if
/// a window has moved under the mouse.
const WHEEL_PAN_TIMEOUT: Duration = Duration::from_millis(250);
/// How many windows to redraw per frame after zooming. The others stay stretched until then.
const REDRAWS_PER_FRAME: usize = 2;

/// Which part of the canvas is in view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// The position on the canvas at the top left of the viewport.
    pub origin: Point<Pixels>,
    /// The size of a canvas pixel in screen pixels.
    pub zoom: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            origin: Point::default(),
            zoom: 1.,
        }
    }
}

impl Camera {
    /// Maps a position relative to the viewport to the canvas.
    fn to_canvas(self, position: Point<Pixels>) -> Point<Pixels> {
        self.origin + position / self.zoom
    }

    fn visible_bounds(self, viewport: Size<Pixels>) -> Bounds<Pixels> {
        Bounds::new(self.origin, viewport.map(|length| length / self.zoom))
    }

    /// Changes the zoom while `anchor` stays in place in the viewport.
    fn zoomed(self, zoom: f32, anchor: Point<Pixels>) -> Self {
        Self {
            origin: self.to_canvas(anchor) - anchor / zoom,
            zoom,
        }
    }

    fn panned(self, distance: Point<Pixels>) -> Self {
        Self {
            origin: self.origin - distance / self.zoom,
            ..self
        }
    }

    /// Pans as little as possible to bring `bounds` into view.
    fn revealing(self, bounds: Bounds<Pixels>, viewport: Size<Pixels>) -> Self {
        let bounds = bounds.dilate(REVEAL_MARGIN / self.zoom);
        let visible = self.visible_bounds(viewport);
        let reveal = |start: Pixels, end: Pixels, visible_start: Pixels, visible_end: Pixels| {
            if start < visible_start || end - start > visible_end - visible_start {
                start
            } else if end > visible_end {
                visible_start + (end - visible_end)
            } else {
                visible_start
            }
        };
        Self {
            origin: point(
                reveal(
                    bounds.left(),
                    bounds.right(),
                    visible.left(),
                    visible.right(),
                ),
                reveal(
                    bounds.top(),
                    bounds.bottom(),
                    visible.top(),
                    visible.bottom(),
                ),
            ),
            ..self
        }
    }

    /// Moves to have a position on the canvas in the middle of the viewport.
    fn centered_on(self, position: Point<Pixels>, viewport: Size<Pixels>) -> Self {
        Self {
            origin: position - point(viewport.width, viewport.height) / 2. / self.zoom,
            ..self
        }
    }

    fn fitting(bounds: Bounds<Pixels>, viewport: Size<Pixels>) -> Self {
        let bounds = bounds.dilate(CELL_SIZE);
        let zoom = (viewport.width / bounds.size.width)
            .min(viewport.height / bounds.size.height)
            .clamp(MIN_ZOOM, 1.);
        Self {
            origin: bounds.center() - point(viewport.width / 2., viewport.height / 2.) / zoom,
            zoom,
        }
    }

    /// Moves part of the way to another camera.
    fn toward(self, target: Self, progress: f32) -> Self {
        // While the origin and the inverse of the zoom change at the same rate, the point that
        // was zoomed around doesn't move on screen.
        let inverse_zoom = 1. / self.zoom + (1. / target.zoom - 1. / self.zoom) * progress;
        Self {
            origin: self.origin + (target.origin - self.origin) * progress,
            zoom: 1. / inverse_zoom,
        }
    }

    fn is_near(self, other: Self) -> bool {
        let distance = (other.origin - self.origin) * self.zoom;
        distance.x.abs() < px(0.5)
            && distance.y.abs() < px(0.5)
            && (other.zoom / self.zoom - 1.).abs() < 0.001
    }
}

/// Where to put a new window.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum WindowPlacement {
    /// In free space close to the active window.
    #[default]
    NextToActive,
    /// Against a side of the active window, pushing aside what's there.
    Beside(SplitDirection),
    /// At a position on the canvas, pushing aside what's there.
    At(Point<Pixels>),
}

pub enum CanvasEvent {
    /// Windows or the camera moved, in a way that should be remembered.
    LayoutChanged,
}

#[derive(Clone, Debug)]
enum Gesture {
    Pan {
        /// What started this, which is for the window under the mouse if it's only a click.
        mouse_down: MouseDownEvent,
        previous: Point<Pixels>,
        moved: bool,
    },
    /// Moves or resizes the window that the layout holds.
    Window { start: Point<Pixels>, moved: bool },
}

enum PendingView {
    Window(EntityId),
    /// A position on the canvas to put in the middle.
    Center(Point<Pixels>),
}

pub struct Canvas {
    workspace: WeakEntity<Workspace>,
    project: Entity<Project>,
    /// The windows by when they were last active, most recent last.
    windows: Vec<Entity<Pane>>,
    layout: CanvasLayout,
    camera: Camera,
    /// Where the camera is on its way to.
    camera_target: Option<Camera>,
    /// Where the canvas was last drawn in the window.
    viewport: Bounds<Pixels>,
    /// What was last brought into view, for if the viewport turns out to have another size. It
    /// isn't known before the canvas is first drawn, and can change while the canvas is hidden.
    pending_view: Option<PendingView>,
    pending_placement: Option<WindowPlacement>,
    gesture: Option<Gesture>,
    /// Whether the windows are getting a click that could have become a drag of the canvas.
    is_passing_on_click: bool,
    pointer: Point<Pixels>,
    wheel_pan_until: Option<Instant>,
    /// The zoom that windows were last drawn at, rather than stretched from another one.
    drawn_zooms: HashMap<EntityId, f32>,
    last_frame: Option<Instant>,
    /// The window of the file that the agent is working on.
    agent_window: Option<EntityId>,
    welcome_page: Option<Entity<WelcomePage>>,
    animates: bool,
}

impl EventEmitter<CanvasEvent> for Canvas {}

impl Canvas {
    pub(crate) fn new(workspace: WeakEntity<Workspace>, project: Entity<Project>) -> Self {
        Self {
            workspace,
            project,
            windows: Vec::new(),
            layout: CanvasLayout::default(),
            camera: Camera::default(),
            camera_target: None,
            viewport: Bounds::default(),
            pending_view: None,
            pending_placement: None,
            gesture: None,
            is_passing_on_click: false,
            pointer: Point::default(),
            wheel_pan_until: None,
            drawn_zooms: HashMap::default(),
            last_frame: None,
            agent_window: None,
            welcome_page: None,
            // Tests have no frame loop that would drive animations.
            animates: !cfg!(any(test, feature = "test-support")),
        }
    }

    /// The windows by when they were last active, most recent last.
    pub fn windows(&self) -> &[Entity<Pane>] {
        &self.windows
    }

    /// The windows from left to right, and from top to bottom.
    pub fn windows_in_reading_order(&self) -> Vec<Entity<Pane>> {
        self.layout
            .reading_order()
            .into_iter()
            .filter_map(|id| self.window(id).cloned())
            .collect()
    }

    pub fn is_empty(&self) -> bool {
        self.windows.is_empty()
    }

    /// The window that has focus, or gets it when the canvas does.
    pub fn active_window(&self) -> Option<&Entity<Pane>> {
        self.windows.last()
    }

    pub fn contains(&self, pane: &Entity<Pane>) -> bool {
        self.windows.contains(pane)
    }

    pub fn camera(&self) -> Camera {
        self.camera_target.unwrap_or(self.camera)
    }

    /// Where a window rests on the grid.
    pub fn window_bounds(&self, pane: &Entity<Pane>) -> Option<GridBounds> {
        self.layout.home(pane.entity_id())
    }

    fn window(&self, id: EntityId) -> Option<&Entity<Pane>> {
        self.windows.iter().find(|pane| pane.entity_id() == id)
    }

    pub(crate) fn neighbor(
        &self,
        pane: &Entity<Pane>,
        direction: SplitDirection,
    ) -> Option<&Entity<Pane>> {
        self.window(self.layout.neighbor(pane.entity_id(), direction)?)
    }

    pub(crate) fn add_window(
        &mut self,
        pane: Entity<Pane>,
        placement: WindowPlacement,
        cx: &mut Context<Self>,
    ) {
        let placement = match (placement, self.pending_placement.take()) {
            (WindowPlacement::NextToActive, Some(pending)) => pending,
            (placement, _) => placement,
        };
        let active = self.active_window().map(|pane| pane.entity_id());
        let active_home = active.and_then(|id| self.layout.home(id));
        let window_size = active_home.map_or(DEFAULT_WINDOW_SIZE, |home| home.size());
        let home = match (placement, active_home) {
            (WindowPlacement::Beside(direction), Some(active)) => {
                let origin = match direction {
                    SplitDirection::Left => point(active.x - window_size.width, active.y),
                    SplitDirection::Right => point(active.x + active.width, active.y),
                    SplitDirection::Up => point(active.x, active.y - window_size.height),
                    SplitDirection::Down => point(active.x, active.y + active.height),
                };
                GridBounds::new(origin, window_size)
            }
            (WindowPlacement::At(position), _) => {
                let left = position.x - CELL_SIZE * window_size.width as f32 / 2.;
                GridBounds::new(
                    point(nearest_cell(left), nearest_cell(position.y)),
                    window_size,
                )
            }
            (WindowPlacement::NextToActive | WindowPlacement::Beside(_), _) => self
                .layout
                .free_spot(window_size, active, self.visible_bounds()),
        };
        self.place_window(pane, home, cx);
    }

    pub(crate) fn place_window(
        &mut self,
        pane: Entity<Pane>,
        home: GridBounds,
        cx: &mut Context<Self>,
    ) {
        self.layout.insert(pane.entity_id(), home);
        self.settle_unless_animated(cx);
        // The window isn't the active one until it's activated.
        self.windows
            .insert(self.windows.len().saturating_sub(1), pane);
        self.layout_changed(cx);
    }

    pub(crate) fn remove_window(&mut self, pane: &Entity<Pane>, cx: &mut Context<Self>) {
        let id = pane.entity_id();
        let was_active = self.active_window() == Some(pane);
        self.windows.retain(|window| window != pane);
        self.layout.remove(id);
        if self.layout.held().is_none() && matches!(self.gesture, Some(Gesture::Window { .. })) {
            self.gesture = None;
        }
        self.drawn_zooms.remove(&id);
        if self.agent_window == Some(id) {
            self.agent_window = None;
        }

        // Prefer to go on in a window that's in view, so that the canvas can stay where it is.
        let visible = self.visible_bounds();
        let is_visible = |pane: &Entity<Pane>| {
            self.layout
                .bounds(pane.entity_id())
                .is_some_and(|bounds| bounds.intersects(&visible))
        };
        if was_active {
            if let Some(index) = self.windows.iter().rposition(is_visible) {
                let window = self.windows.remove(index);
                self.windows.push(window);
            } else if let Some(window) = self.active_window().cloned() {
                self.reveal_window(&window, cx);
            }
        }
        self.layout_changed(cx);
    }

    pub(crate) fn activate_window(&mut self, pane: &Entity<Pane>, cx: &mut Context<Self>) {
        if self.active_window() == Some(pane) {
            return;
        }
        if let Some(index) = self.windows.iter().position(|window| window == pane) {
            let window = self.windows.remove(index);
            self.windows.push(window);
            cx.notify();
        }
    }

    pub(crate) fn set_agent_window(&mut self, pane: Option<&Entity<Pane>>, cx: &mut Context<Self>) {
        let id = pane.map(|pane| pane.entity_id());
        if self.agent_window != id {
            self.agent_window = id;
            cx.notify();
        }
    }

    /// Pans as little as possible to bring a window into view.
    pub fn reveal_window(&mut self, pane: &Entity<Pane>, cx: &mut Context<Self>) {
        let id = pane.entity_id();
        let Some(home) = self.layout.home(id) else {
            return;
        };
        if self.viewport.size.width > Pixels::ZERO {
            let camera = self.camera();
            let revealing = camera.revealing(home.to_canvas(), self.viewport.size);
            if revealing != camera {
                self.move_camera_to(revealing, cx);
            }
        }
        self.pending_view = Some(PendingView::Window(id));
    }

    /// Moves the camera so that a position on the canvas is in the middle of the viewport.
    pub fn center_on(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        self.camera = self.camera().centered_on(position, self.viewport.size);
        self.camera_target = None;
        self.camera_moved(cx);
        self.pending_view = Some(PendingView::Center(position));
    }

    pub(crate) fn restore_camera(&mut self, camera: Camera, cx: &mut Context<Self>) {
        self.camera = Camera {
            zoom: camera.zoom.clamp(MIN_ZOOM, MAX_ZOOM),
            ..camera
        };
        self.camera_target = None;
        self.pending_view = None;
        cx.notify();
    }

    /// The part of the canvas that's in view, or will be once the camera stops moving.
    pub fn visible_bounds(&self) -> Bounds<Pixels> {
        self.camera().visible_bounds(self.viewport.size)
    }

    /// The part of the canvas that's in view right now.
    pub(crate) fn view_bounds(&self) -> Bounds<Pixels> {
        self.camera.visible_bounds(self.viewport.size)
    }

    /// Where windows are on the canvas.
    pub fn window_positions(&self) -> impl Iterator<Item = (&Entity<Pane>, Bounds<Pixels>)> {
        self.windows
            .iter()
            .filter_map(|pane| Some((pane, self.layout.bounds(pane.entity_id())?)))
    }

    pub fn agent_window(&self) -> Option<&Entity<Pane>> {
        self.window(self.agent_window?)
    }

    /// How the contents of a window were last mapped to the screen.
    #[cfg(any(test, feature = "test-support"))]
    pub fn window_transform(&self, pane: &Entity<Pane>) -> Option<ElementTransform> {
        let bounds = self.layout.bounds(pane.entity_id())?.inset(GUTTER);
        let screen_bounds = to_screen(bounds, self.camera, self.viewport.origin, 1.);
        Some(ElementTransform {
            origin: screen_bounds.origin,
            scale: self.camera.zoom,
            clip: screen_bounds.intersect(&self.viewport),
            settled: true,
        })
    }

    pub(crate) fn swap_windows(
        &mut self,
        first: &Entity<Pane>,
        second: &Entity<Pane>,
        cx: &mut Context<Self>,
    ) {
        self.layout.swap(first.entity_id(), second.entity_id());
        self.settle_unless_animated(cx);
        self.reveal_window(first, cx);
        self.layout_changed(cx);
    }

    pub(crate) fn move_window_to_border(
        &mut self,
        pane: &Entity<Pane>,
        direction: SplitDirection,
        cx: &mut Context<Self>,
    ) {
        self.layout.move_to_border(pane.entity_id(), direction);
        self.settle_unless_animated(cx);
        self.reveal_window(pane, cx);
        self.layout_changed(cx);
    }

    /// Moves the right and bottom edges of a window by a number of grid cells.
    pub(crate) fn resize_window(
        &mut self,
        pane: &Entity<Pane>,
        change: Size<i32>,
        cx: &mut Context<Self>,
    ) {
        if let Some(home) = self.window_bounds(pane) {
            let window_size = size(home.width + change.width, home.height + change.height);
            self.set_window_size(pane, window_size, cx);
        }
    }

    pub(crate) fn reset_window_size(&mut self, pane: &Entity<Pane>, cx: &mut Context<Self>) {
        self.set_window_size(pane, DEFAULT_WINDOW_SIZE, cx);
    }

    fn set_window_size(
        &mut self,
        pane: &Entity<Pane>,
        window_size: Size<i32>,
        cx: &mut Context<Self>,
    ) {
        if let Some(home) = self.window_bounds(pane) {
            let origin = point(home.x, home.y);
            self.set_window_bounds(pane, GridBounds::new(origin, window_size), cx);
        }
    }

    pub(crate) fn set_window_bounds(
        &mut self,
        pane: &Entity<Pane>,
        bounds: GridBounds,
        cx: &mut Context<Self>,
    ) {
        self.layout.set_home(pane.entity_id(), bounds);
        self.settle_unless_animated(cx);
        self.layout_changed(cx);
    }

    pub(crate) fn zoom_in(&mut self, cx: &mut Context<Self>) {
        self.zoom_to(self.camera().zoom * ZOOM_STEP, self.zoom_center(), cx);
    }

    pub(crate) fn zoom_out(&mut self, cx: &mut Context<Self>) {
        self.zoom_to(self.camera().zoom / ZOOM_STEP, self.zoom_center(), cx);
    }

    pub(crate) fn reset_zoom(&mut self, cx: &mut Context<Self>) {
        self.zoom_to(1., self.zoom_center(), cx);
    }

    pub(crate) fn zoom_to_fit(&mut self, cx: &mut Context<Self>) {
        if let Some(content) = self.layout.content_bounds() {
            self.move_camera_to(Camera::fitting(content, self.viewport.size), cx);
        }
    }

    /// The position in the viewport to zoom around without a mouse: the active window if it's in
    /// view, and else the middle.
    fn zoom_center(&self) -> Point<Pixels> {
        let camera = self.camera();
        let visible = camera.visible_bounds(self.viewport.size);
        let center = self
            .active_window()
            .and_then(|pane| self.layout.bounds(pane.entity_id()))
            .map(|bounds| bounds.center())
            .filter(|center| visible.contains(center))
            .unwrap_or_else(|| visible.center());
        (center - camera.origin) * camera.zoom
    }

    fn zoom_to(&mut self, zoom: f32, anchor: Point<Pixels>, cx: &mut Context<Self>) {
        let mut zoom = zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        // Text is sharpest at its actual size, so that shouldn't be hard to get back to.
        if (zoom - 1.).abs() < 0.03 {
            zoom = 1.;
        }
        self.move_camera_to(self.camera.zoomed(zoom, anchor), cx);
    }

    fn move_camera_to(&mut self, target: Camera, cx: &mut Context<Self>) {
        if self.animates && !cx.reduce_motion() {
            self.camera_target = Some(target);
        } else {
            self.camera = target;
            self.camera_target = None;
        }
        self.camera_moved(cx);
    }

    /// Pans by a distance on screen, right away.
    pub(crate) fn pan_by(&mut self, distance: Point<Pixels>, cx: &mut Context<Self>) {
        self.camera = self.camera.panned(distance);
        self.camera_target = self.camera_target.map(|target| target.panned(distance));
        self.camera_moved(cx);
    }

    fn camera_moved(&mut self, cx: &mut Context<Self>) {
        self.pending_view = None;
        self.layout_changed(cx);
    }

    fn layout_changed(&mut self, cx: &mut Context<Self>) {
        cx.emit(CanvasEvent::LayoutChanged);
        cx.notify();
    }

    fn settle_unless_animated(&mut self, cx: &App) {
        if !self.animates || cx.reduce_motion() {
            self.layout.settle();
        }
    }

    fn pointer_on_canvas(&self) -> Point<Pixels> {
        self.camera.to_canvas(self.pointer - self.viewport.origin)
    }

    fn start_window_gesture(&mut self, start: Point<Pixels>, cx: &mut Context<Self>) {
        self.pointer = start;
        self.gesture = Some(Gesture::Window {
            start,
            moved: false,
        });
        cx.notify();
    }

    /// Makes a window follow the mouse until its button is released.
    pub(crate) fn start_moving_window(
        &mut self,
        id: EntityId,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        self.start_window_gesture(window.window_mouse_position(), cx);
        self.layout.start_moving(id, self.pointer_on_canvas());
    }

    fn start_resizing_window(
        &mut self,
        id: EntityId,
        edges: ResizeEdges,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        self.start_window_gesture(position, cx);
        self.layout
            .start_resizing(id, edges, self.pointer_on_canvas());
    }

    /// Follows the mouse with whatever is being dragged. Returns whether something is.
    fn drag_to(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) -> bool {
        self.pointer = position;
        let exceeds_threshold = |start: Point<Pixels>| {
            let distance = position - start;
            distance.x.abs() > DRAG_THRESHOLD || distance.y.abs() > DRAG_THRESHOLD
        };
        match &mut self.gesture {
            None => false,
            Some(Gesture::Pan {
                mouse_down,
                previous,
                moved,
            }) => {
                *moved |= exceeds_threshold(mouse_down.position);
                if *moved {
                    let distance = position - *previous;
                    *previous = position;
                    self.pan_by(distance, cx);
                }
                true
            }
            Some(Gesture::Window { start, moved }) => {
                *moved |= exceeds_threshold(*start);
                if *moved {
                    self.layout.drag_to(self.pointer_on_canvas());
                    cx.notify();
                }
                true
            }
        }
    }

    /// Ends a drag. Returns the press of the mouse button that it started with if the canvas wasn't
    /// panned, as that makes it a click.
    fn stop_dragging(&mut self, cx: &mut Context<Self>) -> Option<MouseDownEvent> {
        match self.gesture.take() {
            None => None,
            Some(Gesture::Pan {
                mouse_down, moved, ..
            }) => {
                cx.notify();
                (!moved).then_some(mouse_down)
            }
            Some(Gesture::Window { moved, .. }) => {
                if moved {
                    self.layout.release();
                } else {
                    self.layout.cancel();
                }
                self.settle_unless_animated(cx);
                self.layout_changed(cx);
                None
            }
        }
    }

    /// Whether the keymap has an action for a gesture on the canvas.
    pub(crate) fn has_gesture<A: Action>(
        gesture: MouseGesture,
        modifiers: Modifiers,
        cx: &App,
    ) -> bool {
        let mut context = KeyContext::default();
        context.add("Canvas");
        gesture
            .action(modifiers, context, cx)
            .is_some_and(|action| action.as_any().is::<A>())
    }

    /// Puts back the window that's being moved or resized. Returns whether there was one.
    fn cancel_window_gesture(&mut self, cx: &mut Context<Self>) -> bool {
        if !matches!(self.gesture, Some(Gesture::Window { .. })) {
            return false;
        }
        self.gesture = None;
        self.layout.cancel();
        self.settle_unless_animated(cx);
        cx.notify();
        true
    }

    /// Scrolls the canvas, unless that's up to the window under the mouse.
    fn handle_wheel(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) -> bool {
        if Self::has_gesture::<ZoomCanvas>(MouseGesture::Scroll, event.modifiers, cx) {
            self.zoom_by_scrolling(event.delta, event.position - self.viewport.origin, cx);
            return true;
        }

        if !Self::has_gesture::<PanCanvas>(MouseGesture::Scroll, event.modifiers, cx) {
            let now = cx.background_executor().now();
            let is_over_window = self
                .layout
                .window_at(self.camera.to_canvas(event.position - self.viewport.origin))
                .is_some();
            let is_panning = self.wheel_pan_until.is_some_and(|until| now < until);
            if is_over_window && !is_panning {
                return false;
            }
            self.wheel_pan_until =
                (event.touch_phase != TouchPhase::Ended).then(|| now + WHEEL_PAN_TIMEOUT);
        }
        self.pan_by_scrolling(event.delta, cx);
        true
    }

    pub(crate) fn pan_by_scrolling(&mut self, delta: ScrollDelta, cx: &mut Context<Self>) {
        match delta {
            ScrollDelta::Pixels(distance) => self.pan_by(distance, cx),
            ScrollDelta::Lines(lines) => {
                let distance = point(WHEEL_LINE_HEIGHT * lines.x, WHEEL_LINE_HEIGHT * lines.y);
                self.move_camera_to(self.camera().panned(distance), cx);
            }
        }
    }

    /// Zooms around a position in the viewport.
    pub(crate) fn zoom_by_scrolling(
        &mut self,
        delta: ScrollDelta,
        anchor: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let notches = match delta {
            ScrollDelta::Lines(lines) => lines.y / 3.,
            ScrollDelta::Pixels(distance) => distance.y / px(100.),
        };
        if notches != 0. {
            self.zoom_to(self.camera().zoom * ZOOM_STEP.powf(notches), anchor, cx);
        }
    }

    /// Zooms around a position in the viewport.
    pub(crate) fn zoom_by_pinching(
        &mut self,
        delta: f32,
        anchor: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        self.zoom_to(self.camera().zoom * (1. + delta).max(0.1), anchor, cx);
    }

    pub(crate) fn viewport_center(&self) -> Point<Pixels> {
        point(self.viewport.size.width, self.viewport.size.height) / 2.
    }

    /// Advances animations. Returns whether there's more to animate.
    fn animate(&mut self, now: Instant) -> bool {
        let elapsed = self
            .last_frame
            .map_or(Duration::from_millis(16), |last_frame| now - last_frame)
            // After a hiccup, go on from where things were rather than jumping ahead.
            .min(Duration::from_millis(50));

        if let Some(target) = self.camera_target {
            let progress = 1. - (-elapsed.div_duration_f32(CAMERA_SMOOTHING)).exp();
            self.camera = self.camera.toward(target, progress);
            if self.camera.is_near(target) {
                self.camera = target;
                self.camera_target = None;
            }
            if matches!(self.gesture, Some(Gesture::Window { moved: true, .. })) {
                self.layout.drag_to(self.pointer_on_canvas());
            }
        }
        let windows_are_moving = self.animates && self.layout.animate(elapsed);

        let is_animating = windows_are_moving || self.camera_target.is_some();
        self.last_frame = is_animating.then_some(now);
        is_animating
    }

    /// Decides what to draw in the given part of the window, and where.
    fn layout_frame(
        &mut self,
        viewport: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<WindowFrame> {
        let previous_viewport = std::mem::replace(&mut self.viewport, viewport);
        let pending_view = self.pending_view.take();
        if previous_viewport.size != viewport.size {
            match pending_view {
                Some(PendingView::Window(id)) => {
                    if let Some(pane) = self.window(id).cloned() {
                        self.reveal_window(&pane, cx);
                        if let Some(target) = self.camera_target.take() {
                            self.camera = target;
                        }
                    }
                }
                Some(PendingView::Center(position)) => self.center_on(position, cx),
                None => {}
            }
            self.pending_view = None;
        }
        let mut needs_another_frame = self.animate(cx.background_executor().now());

        let scale_factor = window.scale_factor();
        let is_zooming = self
            .camera_target
            .is_some_and(|target| target.zoom != self.camera.zoom);
        let active = self.active_window().map(|pane| pane.entity_id());
        let held = self.layout.held();
        let mut redraws = REDRAWS_PER_FRAME;
        let mut frames = Vec::new();
        for pane in self.windows.iter().rev() {
            let id = pane.entity_id();
            let Some(bounds) = self.layout.bounds(id) else {
                continue;
            };
            let is_active = active == Some(id);
            let bounds = bounds.inset(GUTTER);
            let frame = to_screen(bounds, self.camera, viewport.origin, scale_factor);
            // Without the active window, there would be nothing to receive key presses.
            if !is_active && !frame.dilate(px(20.)).intersects(&viewport) {
                self.drawn_zooms.remove(&id);
                continue;
            }

            let is_sharp = self.drawn_zooms.get(&id) == Some(&self.camera.zoom);
            let settled = !is_zooming && (is_sharp || redraws > 0);
            if settled && !is_sharp {
                redraws -= 1;
                self.drawn_zooms.insert(id, self.camera.zoom);
            }
            needs_another_frame |= !settled;

            frames.push(WindowFrame {
                id,
                // A zoomed pane is drawn on top of everything instead.
                view: (!pane.read(cx).is_zoomed()).then(|| pane.clone().into()),
                bounds: frame,
                size: bounds.size,
                transform: ElementTransform {
                    origin: frame.origin,
                    scale: self.camera.zoom,
                    clip: frame.intersect(&viewport),
                    settled,
                },
                is_active,
                is_agent: self.agent_window == Some(id),
                is_held: held == Some(id),
            });
        }
        // Later windows are drawn on top.
        frames.reverse();
        frames.sort_by_key(|frame| frame.is_held);
        if needs_another_frame {
            window.request_animation_frame();
        }
        frames
    }

    /// Where the window that's being moved or resized would end up.
    fn landing_spot(&self, scale_factor: f32) -> Option<Bounds<Pixels>> {
        if !matches!(self.gesture, Some(Gesture::Window { moved: true, .. })) {
            return None;
        }
        let bounds = self.layout.landing_spot()?.to_canvas().inset(GUTTER);
        Some(to_screen(
            bounds,
            self.camera,
            self.viewport.origin,
            scale_factor,
        ))
    }

    fn cursor_style(&self) -> Option<CursorStyle> {
        match self.gesture.as_ref()? {
            Gesture::Pan { moved, .. } => moved.then_some(CursorStyle::ClosedHand),
            Gesture::Window { moved, .. } => match self.layout.held_edges() {
                Some(edges) => Some(edges.cursor_style()),
                None => moved.then_some(CursorStyle::ClosedHand),
            },
        }
    }

    /// What gets focus instead of the canvas while the welcome page covers it.
    pub(crate) fn welcome_focus_handle(&self, cx: &App) -> Option<FocusHandle> {
        Some(self.welcome_page.as_ref()?.focus_handle(cx))
    }

    /// The page to show in place of the canvas while there's nothing to work on.
    fn welcome_page(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Entity<WelcomePage>> {
        let has_project = self.project.read(cx).visible_worktrees(cx).next().is_some();
        if has_project || !self.windows.is_empty() {
            self.welcome_page = None;
            return None;
        }
        let workspace = self.workspace.clone();
        Some(
            self.welcome_page
                .get_or_insert_with(|| cx.new(|cx| WelcomePage::new(workspace, true, window, cx)))
                .clone(),
        )
    }

    fn focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The workspace reads the canvas.
        let workspace = self.workspace.clone();
        window.defer(cx, move |window, cx| {
            workspace
                .update(cx, |workspace, cx| workspace.focus_center_pane(window, cx))
                .ok();
        });
    }

    fn place_next_window_at(&mut self, position: Point<Pixels>) {
        let position = self.camera.to_canvas(position - self.viewport.origin);
        self.pending_placement = Some(WindowPlacement::At(position));
    }
}

impl Render for Canvas {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(welcome_page) = self.welcome_page(window, cx) {
            return div()
                .size_full()
                .bg(cx.theme().colors().editor_background)
                .child(welcome_page)
                .into_any_element();
        }

        let drop_target =
            |style: StyleRefinement, cx: &App| style.bg(cx.theme().colors().drop_target_background);
        div()
            .id("canvas")
            .key_context("Canvas")
            .size_full()
            .bg(cx.theme().colors().background)
            .child(CanvasElement {
                canvas: cx.entity(),
            })
            .drag_over::<DraggedSelection>(move |style, _, _, cx| drop_target(style, cx))
            .drag_over::<ExternalPaths>(move |style, _, _, cx| drop_target(style, cx))
            .on_drop(
                cx.listener(|this, selection: &DraggedSelection, window, cx| {
                    this.place_next_window_at(window.mouse_position());
                    let entry_id = selection.active_selection.entry_id;
                    this.workspace
                        .update(cx, |workspace, cx| {
                            workspace.open_dropped_entry(entry_id, window, cx)
                        })
                        .ok();
                }),
            )
            .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| {
                this.place_next_window_at(window.mouse_position());
                this.workspace
                    .update(cx, |workspace, cx| {
                        workspace.open_dropped_paths(paths, window, cx)
                    })
                    .ok();
            }))
            .into_any_element()
    }
}

/// Maps bounds on the canvas to the screen. Windows and the canvas are aligned to device pixels
/// separately, so that the distances between windows don't change while panning.
fn to_screen(
    bounds: Bounds<Pixels>,
    camera: Camera,
    viewport_origin: Point<Pixels>,
    scale_factor: f32,
) -> Bounds<Pixels> {
    let align = |position: Pixels| px((position.as_f32() * scale_factor).round() / scale_factor);
    let align = |position: Point<Pixels>| point(align(position.x), align(position.y));
    let offset = align(viewport_origin) - align(camera.origin * camera.zoom);
    Bounds::from_corners(
        align(bounds.origin * camera.zoom) + offset,
        align(bounds.bottom_right() * camera.zoom) + offset,
    )
}

/// A window to draw, in screen coordinates.
struct WindowFrame {
    id: EntityId,
    view: Option<AnyView>,
    bounds: Bounds<Pixels>,
    /// The size of the contents, before they are scaled.
    size: Size<Pixels>,
    transform: ElementTransform,
    is_active: bool,
    is_agent: bool,
    is_held: bool,
}

struct CanvasElement {
    canvas: Entity<Canvas>,
}

struct CanvasPrepaint {
    hitbox: Hitbox,
    windows: Vec<WindowPrepaint>,
    camera: Camera,
    landing_spot: Option<Bounds<Pixels>>,
}

struct WindowPrepaint {
    frame: WindowFrame,
    content: Option<AnyElement>,
    resize_handles: [(ResizeEdges, Hitbox); 8],
}

impl CanvasElement {
    fn paint_grid(&self, bounds: Bounds<Pixels>, camera: Camera, window: &mut Window, cx: &App) {
        let mut spacing = CELL_SIZE * camera.zoom;
        while spacing < MIN_GRID_SPACING {
            spacing *= 2.;
        }
        let color = cx.theme().colors().border;
        let dot_size = px((2. * camera.zoom).clamp(1., 2.));
        let first = |origin: Pixels| {
            let origin = origin * camera.zoom;
            spacing * (origin / spacing).ceil() - origin
        };
        let mut y = first(camera.origin.y);
        while y < bounds.size.height {
            let mut x = first(camera.origin.x);
            while x < bounds.size.width {
                let center = bounds.origin + point(x, y);
                window.paint_quad(fill(
                    Bounds::centered_at(center, size(dot_size, dot_size)),
                    color,
                ));
                x += spacing;
            }
            y += spacing;
        }
    }

    fn paint_frame(frame: &WindowFrame, zoom: f32, window: &mut Window, cx: &App) {
        let colors = cx.theme().colors();
        let shadow = |color: Hsla, offset: f32, blur: f32| {
            BoxShadow::new(Pixels::ZERO, px(offset * zoom), color).blur_radius(px(blur * zoom))
        };
        let (offset, blur) = if frame.is_held { (12., 24.) } else { (2., 6.) };
        window.paint_drop_shadows(
            frame.bounds,
            Corners::default(),
            &[shadow(gpui::black().opacity(0.35), offset, blur)],
        );
        if frame.view.is_none() {
            window.paint_quad(fill(frame.bounds, colors.editor_background));
        }
    }

    /// Outlines a window. This goes on top of its contents, which cover its bounds.
    fn paint_border(frame: &WindowFrame, window: &mut Window, cx: &App) {
        let colors = cx.theme().colors();
        let (color, width) = if frame.is_agent {
            (cx.theme().players().agent().cursor, px(2.))
        } else if frame.is_active {
            (colors.border_focused, px(1.))
        } else {
            (colors.border, px(1.))
        };
        window.paint_quad(
            outline(frame.bounds.dilate(width), color, Default::default()).border_widths(width),
        );
    }

    /// Handles what takes precedence over the contents of windows.
    fn paint_capturing_listeners(&self, prepaint: &CanvasPrepaint, window: &mut Window, _cx: &App) {
        window.on_mouse_event({
            let canvas = self.canvas.clone();
            let hitbox = prepaint.hitbox.clone();
            move |event: &ScrollEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture
                    && hitbox.should_handle_scroll(window)
                    && canvas.update(cx, |canvas, cx| canvas.handle_wheel(event, cx))
                {
                    cx.stop_propagation();
                }
            }
        });

        window.on_mouse_event({
            let canvas = self.canvas.clone();
            let hitbox = prepaint.hitbox.clone();
            move |event: &SwipeEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture && hitbox.should_handle_scroll(window) {
                    canvas.update(cx, |canvas, cx| canvas.pan_by(event.delta, cx));
                    cx.stop_propagation();
                }
            }
        });

        window.on_mouse_event({
            let canvas = self.canvas.clone();
            let hitbox = prepaint.hitbox.clone();
            move |event: &PinchEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture && hitbox.should_handle_scroll(window) {
                    canvas.update(cx, |canvas, cx| {
                        let anchor = event.position - canvas.viewport.origin;
                        canvas.zoom_by_pinching(event.delta, anchor, cx);
                    });
                    cx.stop_propagation();
                }
            }
        });

        window.on_mouse_event({
            let canvas = self.canvas.clone();
            let hitbox = prepaint.hitbox.clone();
            let resize_handles = prepaint
                .windows
                .iter()
                .flat_map(|window| {
                    let id = window.frame.id;
                    window
                        .resize_handles
                        .iter()
                        .map(move |(edges, hitbox)| (id, *edges, hitbox.id))
                })
                .collect::<Vec<_>>();
            move |event: &MouseDownEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture
                    || !hitbox.should_handle_scroll(window)
                    || canvas.read(cx).is_passing_on_click
                {
                    return;
                }
                let gesture = match event.button {
                    MouseButton::Middle => MouseGesture::MiddleDrag,
                    MouseButton::Left => {
                        let grabbed = resize_handles
                            .iter()
                            .rev()
                            .find(|(_, _, hitbox)| hitbox.is_hovered(window));
                        if let Some(&(id, edges, _)) = grabbed {
                            canvas.update(cx, |canvas, cx| {
                                canvas.start_resizing_window(id, edges, event.position, cx);
                            });
                            focus_window(&canvas, id, window, cx);
                            cx.stop_propagation();
                            return;
                        }
                        MouseGesture::Drag
                    }
                    _ => return,
                };
                if Canvas::has_gesture::<PanCanvas>(gesture, event.modifiers, cx) {
                    canvas.update(cx, |canvas, _| {
                        canvas.gesture = Some(Gesture::Pan {
                            mouse_down: event.clone(),
                            previous: event.position,
                            moved: false,
                        });
                    });
                    cx.stop_propagation();
                }
            }
        });

        window.on_mouse_event({
            let canvas = self.canvas.clone();
            move |event: &MouseMoveEvent, phase, _, cx| {
                if phase != DispatchPhase::Capture || canvas.read(cx).gesture.is_none() {
                    return;
                }
                canvas.update(cx, |canvas, cx| {
                    if event.pressed_button.is_some() {
                        canvas.drag_to(event.position, cx);
                    } else {
                        // The button was released where this window couldn't see it.
                        canvas.stop_dragging(cx);
                    }
                });
                cx.stop_propagation();
            }
        });

        window.on_mouse_event({
            let canvas = self.canvas.clone();
            move |event: &MouseUpEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture || canvas.read(cx).gesture.is_none() {
                    return;
                }
                let click = canvas.update(cx, |canvas, cx| {
                    canvas.drag_to(event.position, cx);
                    canvas.stop_dragging(cx)
                });
                cx.stop_propagation();
                if let Some(mouse_down) = click {
                    let canvas = canvas.clone();
                    let mouse_up = event.clone();
                    window.defer(cx, move |window, cx| {
                        canvas.update(cx, |canvas, _| canvas.is_passing_on_click = true);
                        window.dispatch_event(mouse_down.to_platform_input(), cx);
                        window.dispatch_event(mouse_up.to_platform_input(), cx);
                        canvas.update(cx, |canvas, _| canvas.is_passing_on_click = false);
                    });
                }
            }
        });
    }

    /// Lets Escape cancel a drag.
    ///
    /// Key listeners belong to the element that was painted last, so this has to happen before the
    /// contents of windows are painted. Otherwise it would depend on which window has the focus.
    fn paint_key_listener(&self, window: &mut Window) {
        window.on_key_event({
            let canvas = self.canvas.clone();
            move |event: &KeyDownEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture
                    && event.keystroke.key == "escape"
                    && canvas.update(cx, |canvas, cx| canvas.cancel_window_gesture(cx))
                {
                    cx.stop_propagation();
                }
            }
        });
    }

    /// Handles clicks between windows.
    fn paint_background_listeners(
        &self,
        prepaint: &CanvasPrepaint,
        window: &mut Window,
        _cx: &App,
    ) {
        window.on_mouse_event({
            let canvas = self.canvas.clone();
            let hitbox = prepaint.hitbox.clone();
            move |event: &MouseDownEvent, phase, window, cx| {
                if phase != DispatchPhase::Bubble
                    || event.button != MouseButton::Left
                    || window.default_prevented()
                    || !hitbox.is_hovered(window)
                {
                    return;
                }
                canvas.update(cx, |canvas, cx| {
                    canvas.pending_placement = None;
                    let position = event.position - canvas.viewport.origin;
                    let position_on_canvas = canvas.camera.to_canvas(position);
                    if canvas.layout.window_at(position_on_canvas).is_some() {
                        return;
                    }
                    if event.click_count == 2 {
                        canvas.place_next_window_at(event.position);
                        window.dispatch_action(Box::new(NewFile), cx);
                    }
                    canvas.focus(window, cx);
                    window.prevent_default();
                });
            }
        });
    }
}

fn focus_window(canvas: &Entity<Canvas>, id: EntityId, window: &mut Window, cx: &mut App) {
    if let Some(pane) = canvas.read(cx).window(id).cloned() {
        pane.update(cx, |pane, cx| pane.focus_active_item(window, cx));
        window.prevent_default();
    }
}

impl Element for CanvasElement {
    type RequestLayoutState = ();
    type PrepaintState = CanvasPrepaint;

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
        let style = Style {
            size: size(relative(1.).into(), relative(1.).into()),
            ..Default::default()
        };
        (window.request_layout(style, [], cx), ())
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
        let scale_factor = window.scale_factor();
        let (frames, camera, landing_spot) = self.canvas.update(cx, |canvas, cx| {
            let frames = canvas.layout_frame(bounds, window, cx);
            (frames, canvas.camera, canvas.landing_spot(scale_factor))
        });
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
            let windows = frames
                .into_iter()
                .map(|frame| {
                    let content = frame.view.clone().map(|view| {
                        window.with_transform(frame.id, frame.transform, frame.size, |window| {
                            let mut content = view
                                .cached(StyleRefinement::default().size_full())
                                .into_any_element();
                            content.prepaint_as_root(
                                Point::default(),
                                frame.size.into(),
                                window,
                                cx,
                            );
                            content
                        })
                    });
                    let resize_handles =
                        ResizeEdges::handles(frame.bounds, RESIZE_REACH, INNER_RESIZE_REACH).map(
                            |(edges, area)| {
                                let behavior = HitboxBehavior::BlockMouseExceptScroll;
                                (edges, window.insert_hitbox(area, behavior))
                            },
                        );
                    WindowPrepaint {
                        frame,
                        content,
                        resize_handles,
                    }
                })
                .collect();
            CanvasPrepaint {
                hitbox,
                windows,
                camera,
                landing_spot,
            }
        })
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
        self.paint_key_listener(window);
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            self.paint_grid(bounds, prepaint.camera, window, cx);
            if let Some(landing_spot) = prepaint.landing_spot {
                let colors = cx.theme().colors();
                window.paint_quad(
                    outline(landing_spot, colors.drop_target_border, Default::default())
                        .background(colors.drop_target_background),
                );
            }

            self.paint_background_listeners(prepaint, window, cx);
            let zoom = prepaint.camera.zoom;
            for WindowPrepaint {
                frame,
                content,
                resize_handles,
            } in &mut prepaint.windows
            {
                Self::paint_frame(frame, zoom, window, cx);
                if let Some(content) = content {
                    window.with_transform(frame.id, frame.transform, frame.size, |window| {
                        content.paint(window, cx)
                    });
                }
                Self::paint_border(frame, window, cx);
                for (edges, hitbox) in resize_handles {
                    window.set_cursor_style(edges.cursor_style(), hitbox);
                }
            }
            self.paint_capturing_listeners(prepaint, window, cx);
        });
        if let Some(cursor_style) = self.canvas.read(cx).cursor_style() {
            window.set_window_cursor_style(cursor_style);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        CloseAllItems, CloseOtherItems, HideStatusItem, ItemHandle, MultiWorkspace, ResetPaneSizes,
        StatusItemView,
        item::test::{TestItem, TestProjectItem},
    };
    use gpui::{TestAppContext, VisualTestContext};
    use project::FakeFs;
    use serde_json::json;
    use util::path;

    async fn workspace_with_files<'a, const COUNT: usize>(
        names: [&str; COUNT],
        cx: &'a mut TestAppContext,
    ) -> (
        Entity<Workspace>,
        [Entity<Pane>; COUNT],
        &'a mut VisualTestContext,
    ) {
        crate::tests::init_test(cx);
        let fs = FakeFs::new(cx.executor());
        fs.insert_tree(path!("/root"), json!({})).await;
        let project = Project::test(fs, [path!("/root").as_ref()], cx).await;
        let (multi_workspace, cx) =
            cx.add_window_view(|window, cx| MultiWorkspace::test_new(project, window, cx));
        let workspace = multi_workspace.read_with(cx, |this, _| this.workspace().clone());
        let mut id = 0;
        let windows = names.map(|name| {
            id += 1;
            workspace.update_in(cx, |workspace, window, cx| {
                let item = file(id, name, cx);
                workspace.open_item_beside(Box::new(item), SplitDirection::Right, window, cx)
            })
        });
        cx.run_until_parked();
        (workspace, windows, cx)
    }

    fn file(id: u64, name: &str, cx: &mut App) -> Entity<TestItem> {
        cx.new(|cx| {
            TestItem::new(cx)
                .on_canvas()
                .with_label(name)
                .with_project_items(&[TestProjectItem::new(id, name, cx)])
        })
    }

    fn canvas_of(workspace: &Entity<Workspace>, cx: &VisualTestContext) -> Entity<Canvas> {
        workspace.read_with(cx, |workspace, _| workspace.canvas().clone())
    }

    fn home(canvas: &Entity<Canvas>, pane: &Entity<Pane>, cx: &VisualTestContext) -> GridBounds {
        canvas.read_with(cx, |canvas, _| canvas.window_bounds(pane).unwrap())
    }

    /// Where a window is on the screen.
    fn screen_bounds(
        canvas: &Entity<Canvas>,
        pane: &Entity<Pane>,
        cx: &VisualTestContext,
    ) -> Bounds<Pixels> {
        canvas.read_with(cx, |canvas, _| {
            let size = canvas
                .layout
                .bounds(pane.entity_id())
                .unwrap()
                .inset(GUTTER)
                .size;
            let transform = canvas.window_transform(pane).unwrap();
            transform.bounds_to_window(Bounds::new(Point::default(), size))
        })
    }

    fn drag(
        from: Point<Pixels>,
        to: Point<Pixels>,
        button: MouseButton,
        cx: &mut VisualTestContext,
    ) {
        drag_with_modifiers(from, to, button, Modifiers::default(), cx);
    }

    fn drag_with_modifiers(
        from: Point<Pixels>,
        to: Point<Pixels>,
        button: MouseButton,
        modifiers: Modifiers,
        cx: &mut VisualTestContext,
    ) {
        cx.simulate_mouse_down(from, button, modifiers);
        cx.simulate_mouse_move(from + (to - from) / 2., button, modifiers);
        cx.simulate_mouse_move(to, button, modifiers);
        cx.simulate_mouse_up(to, button, modifiers);
        cx.run_until_parked();
    }

    fn scroll(
        position: Point<Pixels>,
        delta: ScrollDelta,
        modifiers: Modifiers,
        cx: &mut VisualTestContext,
    ) {
        cx.simulate_event(ScrollEvent {
            position,
            delta,
            modifiers,
            touch_phase: TouchPhase::Moved,
            ..Default::default()
        });
        cx.run_until_parked();
    }

    #[gpui::test]
    async fn test_files_get_windows_and_anything_else_gets_tabs(cx: &mut TestAppContext) {
        let (workspace, [first, second], cx) = workspace_with_files(["a.txt", "b.txt"], cx).await;
        let canvas = canvas_of(&workspace, cx);

        let tab = workspace.update_in(cx, |workspace, window, cx| {
            assert_eq!(workspace.active_pane(), &second);
            assert!(workspace.main_pane().read(cx).shows_canvas());
            let item = cx.new(|cx| TestItem::new(cx).with_label("search results"));
            workspace.open_item(Box::new(item), None, true, window, cx)
        });
        workspace.read_with(cx, |workspace, cx| {
            assert_eq!(&tab, workspace.main_pane());
            assert_eq!(workspace.active_pane(), &tab);
            assert!(!tab.read(cx).shows_canvas());
            assert_eq!(canvas.read(cx).windows(), [first.clone(), second.clone()]);
        });

        // Opening the file of a window again goes back to the canvas.
        let window = workspace.update_in(cx, |workspace, window, cx| {
            let item = file(1, "a.txt", cx);
            workspace.open_item(Box::new(item), None, true, window, cx)
        });
        workspace.read_with(cx, |workspace, cx| {
            assert_eq!(window, first);
            assert_eq!(workspace.active_pane(), &first);
            assert!(workspace.main_pane().read(cx).shows_canvas());
            assert_eq!(canvas.read(cx).windows(), [second.clone(), first.clone()]);
            assert_eq!(tab.read(cx).items_len(), 1);
        });
    }

    #[gpui::test]
    async fn test_windows_open_next_to_the_active_one(cx: &mut TestAppContext) {
        let (workspace, [first, second], cx) = workspace_with_files(["a.txt", "b.txt"], cx).await;
        let canvas = canvas_of(&workspace, cx);
        let first_home = home(&canvas, &first, cx);
        let second_home = home(&canvas, &second, cx);
        assert_eq!(second_home.x, first_home.x + first_home.width);
        assert_eq!(second_home.y, first_home.y);

        // Opening a window between two others pushes one aside.
        let between = workspace.update_in(cx, |workspace, window, cx| {
            workspace.activate_item(
                first.read(cx).active_item().unwrap().as_ref(),
                true,
                true,
                window,
                cx,
            );
            let item = file(3, "c.txt", cx);
            workspace.open_item_beside(Box::new(item), SplitDirection::Right, window, cx)
        });
        cx.run_until_parked();
        assert_eq!(home(&canvas, &first, cx), first_home);
        assert_eq!(home(&canvas, &between, cx), second_home);
        let pushed_home = home(&canvas, &second, cx);
        assert_ne!(pushed_home, second_home);
        assert_eq!(pushed_home.size(), second_home.size());
    }

    #[gpui::test]
    async fn test_dragging_a_header_moves_a_window(cx: &mut TestAppContext) {
        let (workspace, [first, second], cx) = workspace_with_files(["a.txt", "b.txt"], cx).await;
        let canvas = canvas_of(&workspace, cx);
        let first_home = home(&canvas, &first, cx);
        let second_home = home(&canvas, &second, cx);

        // Dropping a window between grid lines snaps it to the closest ones.
        let start = screen_bounds(&canvas, &first, cx);
        let grip = start.origin + point(start.size.width / 2., px(10.));
        drag(
            grip,
            grip + point(px(0.), CELL_SIZE * 3.3),
            MouseButton::Left,
            cx,
        );
        assert_eq!(
            home(&canvas, &first, cx),
            GridBounds {
                y: first_home.y + 3,
                ..first_home
            }
        );
        assert_eq!(home(&canvas, &second, cx), second_home);
        workspace.read_with(cx, |workspace, _| {
            assert_eq!(workspace.active_pane(), &first);
        });

        // Dragging it into the other one pushes that aside.
        let start = screen_bounds(&canvas, &first, cx);
        let grip = start.origin + point(start.size.width / 2., px(10.));
        drag(
            grip,
            grip + point(CELL_SIZE * 4., px(0.)),
            MouseButton::Left,
            cx,
        );
        assert_eq!(home(&canvas, &first, cx).x, first_home.x + 4);
        let pushed_home = home(&canvas, &second, cx);
        assert_ne!(pushed_home, second_home);
        assert_eq!(pushed_home.size(), second_home.size());
    }

    #[gpui::test]
    async fn test_resizing_a_window_pushes_its_neighbor(cx: &mut TestAppContext) {
        let (workspace, [first, second], cx) = workspace_with_files(["a.txt", "b.txt"], cx).await;
        let canvas = canvas_of(&workspace, cx);
        let first_home = home(&canvas, &first, cx);
        let second_home = home(&canvas, &second, cx);

        let edge = screen_bounds(&canvas, &first, cx);
        let edge = point(edge.right(), edge.center().y);
        drag(
            edge,
            edge + point(CELL_SIZE * 2., px(0.)),
            MouseButton::Left,
            cx,
        );
        assert_eq!(
            home(&canvas, &first, cx),
            GridBounds {
                width: first_home.width + 2,
                ..first_home
            }
        );
        assert_eq!(
            home(&canvas, &second, cx),
            GridBounds {
                x: second_home.x + 2,
                ..second_home
            }
        );

        cx.dispatch_action(ResetPaneSizes);
        assert_eq!(home(&canvas, &first, cx).size(), DEFAULT_WINDOW_SIZE);
    }

    #[gpui::test]
    async fn test_escape_cancels_a_drag(cx: &mut TestAppContext) {
        let (workspace, [first, second], cx) = workspace_with_files(["a.txt", "b.txt"], cx).await;
        let canvas = canvas_of(&workspace, cx);
        let homes = [&first, &second].map(|pane| home(&canvas, pane, cx));

        let grip = screen_bounds(&canvas, &first, cx).origin + point(px(100.), px(10.));
        let target = grip + point(CELL_SIZE * 8., CELL_SIZE * 2.);
        cx.simulate_mouse_down(grip, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_move(target, MouseButton::Left, Modifiers::default());
        cx.simulate_keystrokes("escape");
        cx.simulate_mouse_up(target, MouseButton::Left, Modifiers::default());
        cx.run_until_parked();
        assert_eq!([&first, &second].map(|pane| home(&canvas, pane, cx)), homes);
    }

    #[gpui::test]
    async fn test_clicking_a_title_item_activates_its_window(cx: &mut TestAppContext) {
        struct TitleItem {
            active_item: Option<EntityId>,
        }

        impl Render for TitleItem {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div().debug_selector(|| "TITLE-ITEM".into()).size_4()
            }
        }

        impl StatusItemView for TitleItem {
            fn set_active_pane_item(
                &mut self,
                active_pane_item: Option<&dyn ItemHandle>,
                _: &mut Window,
                _: &mut Context<Self>,
            ) {
                self.active_item = active_pane_item.map(|item| item.item_id());
            }

            fn hide_setting(&self, _: &App) -> Option<HideStatusItem> {
                None
            }
        }

        let (workspace, [first, second], cx) = workspace_with_files(["a.txt", "b.txt"], cx).await;
        let canvas = canvas_of(&workspace, cx);
        let title_item = cx.new(|_| TitleItem { active_item: None });
        let title_items = first.read_with(cx, |pane, _| pane.title_items().cloned().unwrap());
        title_items.update_in(cx, |title_items, window, cx| {
            title_items.add_item(title_item.clone(), window, cx);
        });
        cx.run_until_parked();
        let file = first.read_with(cx, |pane, _| pane.active_item().unwrap().item_id());
        title_item.read_with(cx, |title_item, _| {
            assert_eq!(title_item.active_item, Some(file));
        });

        let active_pane = |cx: &VisualTestContext| {
            workspace.read_with(cx, |workspace, _| workspace.active_pane().clone())
        };
        assert_eq!(active_pane(cx), second);

        let window_bounds = screen_bounds(&canvas, &first, cx);
        let item_bounds = cx.debug_bounds("TITLE-ITEM").unwrap();
        assert!(window_bounds.contains(&item_bounds.center()));
        assert!(item_bounds.left() > window_bounds.center().x);
        cx.update(|window, cx| {
            let event = MouseDownEvent {
                position: item_bounds.center(),
                button: MouseButton::Left,
                ..Default::default()
            };
            window.dispatch_event(event.to_platform_input(), cx);
            // The button can be released before anything else happens.
            assert_eq!(workspace.read(cx).active_pane(), &first);
        });
        cx.run_until_parked();
        assert_eq!(active_pane(cx), first);
    }

    #[gpui::test]
    async fn test_zooming_and_panning(cx: &mut TestAppContext) {
        let (workspace, [first, _], cx) = workspace_with_files(["a.txt", "b.txt"], cx).await;
        let canvas = canvas_of(&workspace, cx);
        let camera = |cx: &VisualTestContext| canvas.read_with(cx, |canvas, _| canvas.camera());
        let over_window = screen_bounds(&canvas, &first, cx).center();
        let position_on_canvas = |position: Point<Pixels>, cx: &VisualTestContext| {
            canvas.read_with(cx, |canvas, _| {
                canvas.camera.to_canvas(position - canvas.viewport.origin)
            })
        };

        // Zooming keeps what's under the mouse in place.
        let initial_camera = camera(cx);
        let under_mouse = position_on_canvas(over_window, cx);
        let notch = |lines: f32| ScrollDelta::Lines(point(0., lines));
        scroll(over_window, notch(-3.), Modifiers::control(), cx);
        assert!((camera(cx).zoom - 1. / ZOOM_STEP).abs() < 0.001);
        let distance = position_on_canvas(over_window, cx) - under_mouse;
        assert!(distance.x.abs() < px(0.1) && distance.y.abs() < px(0.1));
        scroll(over_window, notch(3.), Modifiers::control(), cx);
        assert_eq!(camera(cx).zoom, 1.);

        // Windows get to scroll their own content, unless alt is held.
        let before = camera(cx);
        scroll(over_window, notch(-3.), Modifiers::default(), cx);
        assert_eq!(camera(cx), before);
        scroll(over_window, notch(-3.), Modifiers::alt(), cx);
        let after = camera(cx);
        assert_eq!(after.origin.x, before.origin.x);
        assert!(after.origin.y > before.origin.y);

        // The canvas follows the mouse while it's dragged with the middle button.
        let before = camera(cx);
        let distance = point(px(-50.), px(70.));
        drag(over_window, over_window + distance, MouseButton::Middle, cx);
        assert_eq!(camera(cx).origin, before.origin - distance);

        // The left button does the same with alt held.
        let before = camera(cx);
        let bounds = screen_bounds(&canvas, &first, cx);
        drag_with_modifiers(
            bounds.center(),
            bounds.center() - distance,
            MouseButton::Left,
            Modifiers::alt(),
            cx,
        );
        assert_eq!(camera(cx).origin, before.origin + distance);
        drag_with_modifiers(
            bounds.center(),
            bounds.center() + distance,
            MouseButton::Left,
            Modifiers::alt(),
            cx,
        );
        assert_eq!(camera(cx), before);

        // Three fingers move the canvas along.
        let before = camera(cx);
        cx.simulate_event(SwipeEvent {
            position: over_window,
            delta: distance,
            modifiers: Modifiers::default(),
            phase: TouchPhase::Moved,
        });
        assert_eq!(camera(cx).origin, before.origin - distance);
        assert_ne!(camera(cx), initial_camera);
    }

    #[gpui::test]
    async fn test_windows_get_clicks_that_do_not_pan(cx: &mut TestAppContext) {
        struct ClickCounter {
            clicks: Vec<(MouseButton, Modifiers, usize)>,
        }

        impl Render for ClickCounter {
            fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                let on_click = |this: &mut Self, event: &gpui::ClickEvent| {
                    let button = if event.is_middle_click() {
                        MouseButton::Middle
                    } else {
                        MouseButton::Left
                    };
                    this.clicks
                        .push((button, event.modifiers(), event.click_count()));
                };
                div()
                    .id("click-counter")
                    .debug_selector(|| "CLICK-COUNTER".into())
                    .size_4()
                    .on_click(cx.listener(move |this, event, _, _| on_click(this, event)))
                    .on_aux_click(cx.listener(move |this, event, _, _| on_click(this, event)))
            }
        }

        impl StatusItemView for ClickCounter {
            fn set_active_pane_item(
                &mut self,
                _: Option<&dyn ItemHandle>,
                _: &mut Window,
                _: &mut Context<Self>,
            ) {
            }

            fn hide_setting(&self, _: &App) -> Option<HideStatusItem> {
                None
            }
        }

        let (workspace, [file], cx) = workspace_with_files(["a.txt"], cx).await;
        let canvas = canvas_of(&workspace, cx);
        let counter = cx.new(|_| ClickCounter { clicks: Vec::new() });
        let title_items = file.read_with(cx, |pane, _| pane.title_items().cloned().unwrap());
        title_items.update_in(cx, |title_items, window, cx| {
            title_items.add_item(counter.clone(), window, cx);
        });
        cx.run_until_parked();

        let camera = canvas.read_with(cx, |canvas, _| canvas.camera());
        let position = cx.debug_bounds("CLICK-COUNTER").unwrap().center();
        let clicks = [
            (MouseButton::Left, Modifiers::alt(), 1),
            (MouseButton::Middle, Modifiers::none(), 1),
            (MouseButton::Left, Modifiers::none(), 1),
        ];
        for (button, modifiers, _) in clicks {
            cx.simulate_mouse_down(position, button, modifiers);
            cx.simulate_mouse_up(position, button, modifiers);
            cx.run_until_parked();
        }
        assert_eq!(
            counter.read_with(cx, |counter, _| counter.clicks.clone()),
            clicks
        );
        assert_eq!(canvas.read_with(cx, |canvas, _| canvas.camera()), camera);

        // Without its binding, the gesture is up to the window as well.
        cx.update(|_, cx| {
            cx.bind_keys([gpui::KeyBinding::new(
                "alt-drag",
                gpui::NoAction {},
                Some("Canvas"),
            )]);
        });
        let distance = point(px(30.), px(30.));
        drag_with_modifiers(
            position,
            position + distance,
            MouseButton::Left,
            Modifiers::alt(),
            cx,
        );
        assert_eq!(canvas.read_with(cx, |canvas, _| canvas.camera()), camera);
    }

    #[gpui::test]
    async fn test_activating_a_window_brings_it_into_view(cx: &mut TestAppContext) {
        let (workspace, [first, .., last], cx) =
            workspace_with_files(["a.txt", "b.txt", "c.txt", "d.txt", "e.txt"], cx).await;
        let canvas = canvas_of(&workspace, cx);
        let is_visible = |pane: &Entity<Pane>, cx: &VisualTestContext| {
            canvas.read_with(cx, |canvas, _| {
                let bounds = canvas.window_bounds(pane).unwrap().to_canvas();
                let visible = canvas.visible_bounds();
                visible.contains(&bounds.origin) && visible.contains(&bounds.bottom_right())
            })
        };
        assert!(is_visible(&last, cx));
        assert!(!is_visible(&first, cx));

        workspace.update_in(cx, |workspace, window, cx| {
            let item = first.read(cx).active_item().unwrap();
            workspace.activate_item(item.as_ref(), true, true, window, cx);
        });
        cx.run_until_parked();
        assert!(is_visible(&first, cx));
        assert!(!is_visible(&last, cx));
    }

    #[gpui::test]
    async fn test_closing_windows(cx: &mut TestAppContext) {
        let (workspace, [_, second, _], cx) =
            workspace_with_files(["a.txt", "b.txt", "c.txt"], cx).await;
        let canvas = canvas_of(&workspace, cx);
        workspace.update_in(cx, |workspace, window, cx| {
            let item = second.read(cx).active_item().unwrap();
            workspace.activate_item(item.as_ref(), true, true, window, cx);
        });
        cx.run_until_parked();

        cx.dispatch_action(CloseOtherItems::default());
        cx.run_until_parked();
        workspace.read_with(cx, |workspace, cx| {
            assert_eq!(canvas.read(cx).windows(), std::slice::from_ref(&second));
            assert_eq!(workspace.active_pane(), &second);
        });

        cx.dispatch_action(CloseAllItems::default());
        cx.run_until_parked();
        workspace.read_with(cx, |workspace, cx| {
            assert!(canvas.read(cx).is_empty());
            assert_eq!(workspace.active_pane(), workspace.main_pane());
        });
    }

    #[gpui::test]
    async fn test_titles_tell_files_with_the_same_name_apart(cx: &mut TestAppContext) {
        let (workspace, [], cx) = workspace_with_files([], cx).await;
        let [first, second] = [vec!["c", "a/c"], vec!["c", "b/c"]].map(|descriptions| {
            cx.new(|cx| {
                let mut item = TestItem::new(cx).on_canvas();
                item.tab_descriptions = Some(descriptions);
                item
            })
        });
        let first_window = workspace.update_in(cx, |workspace, window, cx| {
            workspace.open_item(Box::new(first.clone()), None, true, window, cx)
        });
        cx.run_until_parked();
        first.read_with(cx, |item, _| assert_eq!(item.tab_detail.get(), Some(0)));

        workspace.update_in(cx, |workspace, window, cx| {
            workspace.open_item(Box::new(second.clone()), None, true, window, cx)
        });
        cx.run_until_parked();
        first.read_with(cx, |item, _| assert_eq!(item.tab_detail.get(), Some(1)));
        second.read_with(cx, |item, _| assert_eq!(item.tab_detail.get(), Some(1)));

        first_window
            .update_in(cx, |pane, window, cx| {
                pane.close_active_item(&Default::default(), window, cx)
            })
            .await
            .unwrap();
        cx.run_until_parked();
        second.read_with(cx, |item, _| assert_eq!(item.tab_detail.get(), Some(0)));
    }
}
