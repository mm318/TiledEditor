//! Where the windows on the canvas are, and how they make room for each other.
//!
//! Windows at rest take up whole grid cells and never overlap. While one is moved or resized it
//! follows the pointer freely, pushing the others ahead of it. Those spring back once it has
//! passed, and whatever is still displaced when it's released stays where it is.

use gpui::{Axis, Bounds, CursorStyle, EntityId, Pixels, Point, Size, point, px, size};
use schemars::JsonSchema;
use serde::Deserialize;
use std::{collections::VecDeque, time::Duration};

pub const CELL_SIZE: Pixels = px(32.);
pub(crate) const DEFAULT_WINDOW_SIZE: Size<i32> = Size {
    width: 24,
    height: 20,
};
pub(crate) const MIN_WINDOW_SIZE: Size<i32> = Size {
    width: 8,
    height: 5,
};

/// How fast windows return to where they belong, in 1/s. They cover most of the way in about
/// `3 / SPRING_FREQUENCY` seconds.
const SPRING_FREQUENCY: f32 = 18.;
/// Bounds that overlap by less than this only touch.
const TOUCHING: Pixels = px(0.01);
const AT_REST: Pixels = px(0.25);

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SplitDirection {
    Up,
    Down,
    Left,
    Right,
}

impl std::fmt::Display for SplitDirection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SplitDirection::Up => write!(f, "up"),
            SplitDirection::Down => write!(f, "down"),
            SplitDirection::Left => write!(f, "left"),
            SplitDirection::Right => write!(f, "right"),
        }
    }
}

impl SplitDirection {
    pub fn all() -> [Self; 4] {
        [Self::Up, Self::Down, Self::Left, Self::Right]
    }

    pub fn edge(&self, rect: Bounds<Pixels>) -> Pixels {
        match self {
            Self::Up => rect.origin.y,
            Self::Down => rect.bottom_left().y,
            Self::Left => rect.bottom_left().x,
            Self::Right => rect.bottom_right().x,
        }
    }

    pub fn axis(&self) -> Axis {
        match self {
            Self::Up | Self::Down => Axis::Vertical,
            Self::Left | Self::Right => Axis::Horizontal,
        }
    }

    pub fn opposite(&self) -> SplitDirection {
        match self {
            Self::Down => Self::Up,
            Self::Up => Self::Down,
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }
}

/// Bounds in grid cells.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GridBounds {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl GridBounds {
    pub fn new(origin: Point<i32>, size: Size<i32>) -> Self {
        Self {
            x: origin.x,
            y: origin.y,
            width: size.width,
            height: size.height,
        }
    }

    pub fn size(&self) -> Size<i32> {
        size(self.width, self.height)
    }

    pub fn to_canvas(self) -> Bounds<Pixels> {
        Bounds::new(
            point(CELL_SIZE * self.x as f32, CELL_SIZE * self.y as f32),
            size(
                CELL_SIZE * self.width as f32,
                CELL_SIZE * self.height as f32,
            ),
        )
    }

    /// Snaps the edges of `bounds` to the grid.
    fn from_canvas(bounds: Bounds<Pixels>) -> Self {
        let left = nearest_cell(bounds.left());
        let top = nearest_cell(bounds.top());
        Self {
            x: left,
            y: top,
            width: (nearest_cell(bounds.right()) - left).max(MIN_WINDOW_SIZE.width),
            height: (nearest_cell(bounds.bottom()) - top).max(MIN_WINDOW_SIZE.height),
        }
    }

    fn overlaps(&self, other: &Self) -> bool {
        self.x < other.x + other.width
            && other.x < self.x + self.width
            && self.y < other.y + other.height
            && other.y < self.y + self.height
    }
}

pub(crate) fn nearest_cell(position: Pixels) -> i32 {
    (position / CELL_SIZE).round() as i32
}

/// The edges of a window that are being dragged to resize it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ResizeEdges {
    pub(crate) left: bool,
    pub(crate) right: bool,
    pub(crate) top: bool,
    pub(crate) bottom: bool,
}

impl ResizeEdges {
    /// Where to grab a window with the given bounds to resize it, with later areas on top. They
    /// extend by `reach` to the outside, and by `inner_reach` over the contents of the window.
    pub(crate) fn handles(
        bounds: Bounds<Pixels>,
        reach: Pixels,
        inner_reach: Pixels,
    ) -> [(Self, Bounds<Pixels>); 8] {
        let outer = bounds.dilate(reach);
        let inner = bounds.inset(inner_reach);
        // Corners reach further than edges, since they're harder to hit.
        let corner = reach + inner_reach * 3.;
        [
            (false, false, true, false),
            (false, false, false, true),
            (true, false, false, false),
            (false, true, false, false),
            (true, false, true, false),
            (false, true, true, false),
            (true, false, false, true),
            (false, true, false, true),
        ]
        .map(|(left, right, top, bottom)| {
            let edges = Self {
                left,
                right,
                top,
                bottom,
            };
            let mut area = outer;
            let (width, height) = if edges.is_corner() {
                (corner, corner)
            } else {
                (inner.left() - outer.left(), inner.top() - outer.top())
            };
            if left || right {
                area.size.width = width;
            }
            if top || bottom {
                area.size.height = height;
            }
            if right {
                area.origin.x = outer.right() - width;
            }
            if bottom {
                area.origin.y = outer.bottom() - height;
            }
            (edges, area)
        })
    }

    fn is_corner(&self) -> bool {
        (self.left || self.right) && (self.top || self.bottom)
    }

    pub(crate) fn cursor_style(&self) -> CursorStyle {
        if !self.is_corner() {
            if self.left || self.right {
                CursorStyle::ResizeLeftRight
            } else {
                CursorStyle::ResizeUpDown
            }
        } else if self.left == self.top {
            CursorStyle::ResizeUpLeftDownRight
        } else {
            CursorStyle::ResizeUpRightDownLeft
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Grab {
    /// Holds the distance from the window's origin to the pointer.
    Move(Point<Pixels>),
    /// Holds the distance from the dragged edges to the pointer.
    Resize(ResizeEdges, Point<Pixels>),
}

#[derive(Clone, Copy, Debug)]
struct HeldWindow {
    id: EntityId,
    grab: Grab,
}

#[derive(Debug)]
struct Window {
    id: EntityId,
    /// Where the window rests.
    home: GridBounds,
    /// Where the window is, which differs from `home` while it's held, pushed or on its way back.
    bounds: Bounds<Pixels>,
    /// In canvas pixels per second.
    velocity: Point<f32>,
    /// Whether the held window displaces this one, directly or through others.
    pushed: bool,
}

#[derive(Debug, Default)]
pub(crate) struct CanvasLayout {
    windows: Vec<Window>,
    held: Option<HeldWindow>,
}

impl CanvasLayout {
    #[cfg(test)]
    fn ids(&self) -> impl Iterator<Item = EntityId> {
        self.windows.iter().map(|window| window.id)
    }

    pub(crate) fn home(&self, id: EntityId) -> Option<GridBounds> {
        self.window(id).map(|window| window.home)
    }

    pub(crate) fn bounds(&self, id: EntityId) -> Option<Bounds<Pixels>> {
        self.window(id).map(|window| window.bounds)
    }

    pub(crate) fn held(&self) -> Option<EntityId> {
        self.held.map(|held| held.id)
    }

    /// The edges by which the held window is being resized, unless it's being moved.
    pub(crate) fn held_edges(&self) -> Option<ResizeEdges> {
        match self.held?.grab {
            Grab::Move(_) => None,
            Grab::Resize(edges, _) => Some(edges),
        }
    }

    /// Where the held window would end up if it was released now.
    pub(crate) fn landing_spot(&self) -> Option<GridBounds> {
        let held = self.held?;
        let window = self.window(held.id)?;
        Some(match held.grab {
            Grab::Move(_) => GridBounds {
                x: nearest_cell(window.bounds.origin.x),
                y: nearest_cell(window.bounds.origin.y),
                ..window.home
            },
            Grab::Resize(..) => GridBounds::from_canvas(window.bounds),
        })
    }

    /// The smallest bounds that contain all windows.
    pub(crate) fn content_bounds(&self) -> Option<Bounds<Pixels>> {
        self.windows
            .iter()
            .map(|window| window.bounds)
            .reduce(|content, bounds| content.union(&bounds))
    }

    /// The window at a position, if any.
    pub(crate) fn window_at(&self, position: Point<Pixels>) -> Option<EntityId> {
        self.held()
            .filter(|id| {
                self.bounds(*id)
                    .is_some_and(|bounds| bounds.contains(&position))
            })
            .or_else(|| {
                self.windows
                    .iter()
                    .find(|window| window.bounds.contains(&position))
                    .map(|window| window.id)
            })
    }

    /// The windows in reading order: from left to right, and from top to bottom.
    pub(crate) fn reading_order(&self) -> Vec<EntityId> {
        let mut windows = self
            .windows
            .iter()
            .map(|window| (window.home.y, window.home.x, window.id))
            .collect::<Vec<_>>();
        windows.sort_unstable();
        windows.into_iter().map(|(_, _, id)| id).collect()
    }

    /// The window to go to from `id` in a direction.
    pub(crate) fn neighbor(&self, id: EntityId, direction: SplitDirection) -> Option<EntityId> {
        let from = self.home(id)?.to_canvas();
        self.windows
            .iter()
            .filter(|window| window.id != id)
            .filter_map(|window| {
                let to = window.home.to_canvas();
                let (distance, gap) = match direction {
                    SplitDirection::Left => (from.left() - to.right(), vertical_gap(&from, &to)),
                    SplitDirection::Right => (to.left() - from.right(), vertical_gap(&from, &to)),
                    SplitDirection::Up => (from.top() - to.bottom(), horizontal_gap(&from, &to)),
                    SplitDirection::Down => (to.top() - from.bottom(), horizontal_gap(&from, &to)),
                };
                // Prefer what's straight ahead over what's closer but off to the side, and then
                // what lines up best.
                let offset = match direction {
                    SplitDirection::Left | SplitDirection::Right => (from.top() - to.top()).abs(),
                    SplitDirection::Up | SplitDirection::Down => (from.left() - to.left()).abs(),
                };
                (distance >= -TOUCHING).then(|| (distance + gap * 3. + offset * 0.1, window.id))
            })
            .min_by(|(left, _), (right, _)| left.as_f32().total_cmp(&right.as_f32()))
            .map(|(_, id)| id)
    }

    /// Finds room for a new window next to `anchor`, or else in the middle of the `visible` part
    /// of the canvas. Nothing has to move to make room for it.
    pub(crate) fn free_spot(
        &self,
        window_size: Size<i32>,
        anchor: Option<EntityId>,
        visible: Bounds<Pixels>,
    ) -> GridBounds {
        let anchor = anchor.and_then(|id| self.home(id));
        let center = anchor.map_or(visible, GridBounds::to_canvas).center();
        let centered = GridBounds::new(
            point(
                nearest_cell(center.x - CELL_SIZE * window_size.width as f32 / 2.),
                nearest_cell(center.y - CELL_SIZE * window_size.height as f32 / 2.),
            ),
            window_size,
        );

        let mut candidates = vec![centered];
        for GridBounds {
            x,
            y,
            width,
            height,
        } in self.windows.iter().map(|window| window.home)
        {
            let columns = [x + width, x - window_size.width];
            let rows = [y + height, y - window_size.height];
            for column in columns {
                candidates.push(GridBounds::new(point(column, y), window_size));
                candidates.push(GridBounds::new(
                    point(column, y + height - window_size.height),
                    window_size,
                ));
            }
            for row in rows {
                candidates.push(GridBounds::new(point(x, row), window_size));
                candidates.push(GridBounds::new(
                    point(x + width - window_size.width, row),
                    window_size,
                ));
            }
        }

        let cost = |candidate: &GridBounds| {
            let bounds = candidate.to_canvas();
            let offset = bounds.center() - center;
            // Text windows are usually read side by side, so rows fill up before columns do.
            let distance = offset.x.as_f32().hypot(offset.y.as_f32() * 1.5);
            let hidden = 1. - area(&bounds.intersect(&visible)) / area(&bounds);
            let before = if offset.x < Pixels::ZERO || offset.y < Pixels::ZERO {
                CELL_SIZE.as_f32() * 2.
            } else {
                0.
            };
            distance + before + hidden * CELL_SIZE.as_f32() * 12.
        };
        candidates
            .into_iter()
            .filter(|candidate| {
                self.windows
                    .iter()
                    .all(|window| !window.home.overlaps(candidate))
            })
            .min_by(|left, right| cost(left).total_cmp(&cost(right)))
            // There's always room next to the outermost windows.
            .unwrap_or(centered)
    }

    /// Adds a window, pushing aside those that are in its place.
    pub(crate) fn insert(&mut self, id: EntityId, home: GridBounds) {
        self.remove(id);
        self.windows.push(Window {
            id,
            home,
            bounds: home.to_canvas(),
            velocity: Point::default(),
            pushed: false,
        });
        self.make_room_for(id);
    }

    pub(crate) fn remove(&mut self, id: EntityId) {
        self.windows.retain(|window| window.id != id);
        if self.held() == Some(id) {
            self.held = None;
        }
    }

    /// Moves a window to other cells, pushing aside those that are in the way.
    pub(crate) fn set_home(&mut self, id: EntityId, home: GridBounds) {
        if let Some(window) = self.window_mut(id) {
            window.home = GridBounds {
                width: home.width.max(MIN_WINDOW_SIZE.width),
                height: home.height.max(MIN_WINDOW_SIZE.height),
                ..home
            };
            self.make_room_for(id);
        }
    }

    pub(crate) fn swap(&mut self, first: EntityId, second: EntityId) {
        let (Some(first_home), Some(second_home)) = (self.home(first), self.home(second)) else {
            return;
        };
        if let Some(window) = self.window_mut(second) {
            window.home = GridBounds {
                x: first_home.x,
                y: first_home.y,
                ..second_home
            };
        }
        self.set_home(
            first,
            GridBounds {
                x: second_home.x,
                y: second_home.y,
                ..first_home
            },
        );
    }

    /// Moves a window past all others in a direction.
    pub(crate) fn move_to_border(&mut self, id: EntityId, direction: SplitDirection) {
        let Some(home) = self.home(id) else {
            return;
        };
        let others = || {
            self.windows
                .iter()
                .filter(|window| window.id != id)
                .map(|window| window.home)
        };
        let destination = match direction {
            SplitDirection::Left => others().map(|other| other.x).min().map(|x| GridBounds {
                x: x - home.width,
                ..home
            }),
            SplitDirection::Right => others()
                .map(|other| other.x + other.width)
                .max()
                .map(|x| GridBounds { x, ..home }),
            SplitDirection::Up => others().map(|other| other.y).min().map(|y| GridBounds {
                y: y - home.height,
                ..home
            }),
            SplitDirection::Down => others()
                .map(|other| other.y + other.height)
                .max()
                .map(|y| GridBounds { y, ..home }),
        };
        if let Some(destination) = destination {
            self.set_home(id, destination);
        }
    }

    /// Takes hold of a window to move it.
    pub(crate) fn start_moving(&mut self, id: EntityId, pointer: Point<Pixels>) {
        if let Some(bounds) = self.bounds(id) {
            self.hold(id, Grab::Move(pointer - bounds.origin));
        }
    }

    /// Takes hold of a window's edges to resize it.
    pub(crate) fn start_resizing(
        &mut self,
        id: EntityId,
        edges: ResizeEdges,
        pointer: Point<Pixels>,
    ) {
        if let Some(bounds) = self.bounds(id) {
            let grabbed = point(
                if edges.left {
                    bounds.left()
                } else {
                    bounds.right()
                },
                if edges.top {
                    bounds.top()
                } else {
                    bounds.bottom()
                },
            );
            self.hold(id, Grab::Resize(edges, pointer - grabbed));
        }
    }

    fn hold(&mut self, id: EntityId, grab: Grab) {
        self.held = Some(HeldWindow { id, grab });
        for window in &mut self.windows {
            window.pushed = false;
            if window.id == id {
                window.velocity = Point::default();
            }
        }
    }

    /// Moves or resizes the held window so that it stays under the pointer.
    pub(crate) fn drag_to(&mut self, pointer: Point<Pixels>) {
        let Some(held) = self.held else {
            return;
        };
        let Some(from) = self.bounds(held.id) else {
            return;
        };
        let to = match held.grab {
            Grab::Move(offset) => Bounds::new(pointer - offset, from.size),
            Grab::Resize(edges, offset) => {
                let pointer = pointer - offset;
                let min_size = GridBounds::new(Point::default(), MIN_WINDOW_SIZE)
                    .to_canvas()
                    .size;
                let mut top_left = from.origin;
                let mut bottom_right = from.bottom_right();
                if edges.left {
                    top_left.x = pointer.x.min(bottom_right.x - min_size.width);
                } else if edges.right {
                    bottom_right.x = pointer.x.max(top_left.x + min_size.width);
                }
                if edges.top {
                    top_left.y = pointer.y.min(bottom_right.y - min_size.height);
                } else if edges.bottom {
                    bottom_right.y = pointer.y.max(top_left.y + min_size.height);
                }
                Bounds::from_corners(top_left, bottom_right)
            }
        };

        // A fast pointer jumps far between events. In small steps the window still pushes what it
        // runs into, rather than ending up on the other side of it.
        let distance = [
            to.left() - from.left(),
            to.right() - from.right(),
            to.top() - from.top(),
            to.bottom() - from.bottom(),
        ]
        .into_iter()
        .fold(Pixels::ZERO, |distance, edge| distance.max(edge.abs()));
        let steps = (distance / (CELL_SIZE / 2.)).ceil().clamp(1., 500.);
        for step in 1..=steps as usize {
            let progress = step as f32 / steps;
            let bounds = Bounds::new(
                from.origin + (to.origin - from.origin) * progress,
                from.size
                    + size(
                        (to.size.width - from.size.width) * progress,
                        (to.size.height - from.size.height) * progress,
                    ),
            );
            if let Some(window) = self.window_mut(held.id) {
                window.bounds = if step as f32 == steps { to } else { bounds };
            }
            self.push_aside(held.id);
        }
    }

    /// Lets go of the held window, which settles on the grid. Windows it still displaces stay
    /// where it pushed them.
    pub(crate) fn release(&mut self) {
        let Some(landing_spot) = self.landing_spot() else {
            return;
        };
        let Some(held) = self.held.take() else {
            return;
        };
        for window in &mut self.windows {
            if window.id == held.id {
                window.home = landing_spot;
            } else if window.pushed {
                window.home.x = nearest_cell(window.bounds.origin.x);
                window.home.y = nearest_cell(window.bounds.origin.y);
            }
        }
        self.make_room_for(held.id);
        for window in &mut self.windows {
            window.pushed = false;
        }
    }

    /// Lets go of the held window and puts everything back where it was.
    pub(crate) fn cancel(&mut self) {
        self.held = None;
        for window in &mut self.windows {
            window.pushed = false;
        }
    }

    /// Advances the animation of windows that aren't where they belong. Returns whether there's
    /// more to animate.
    pub(crate) fn animate(&mut self, elapsed: Duration) -> bool {
        let held = self.held();
        let before = self
            .windows
            .iter()
            .map(|window| window.bounds)
            .collect::<Vec<_>>();
        let elapsed = elapsed.as_secs_f32();
        for window in &mut self.windows {
            if Some(window.id) != held {
                window.spring_home(elapsed);
            }
        }
        if let Some(held) = held {
            self.push_aside(held);
        }
        self.windows.iter().zip(before).any(|(window, before)| {
            let moved = (window.bounds.origin - before.origin).map(|distance| distance.abs());
            let resized = (window.bounds.size - before.size).map(|distance| distance.abs());
            moved.x.max(moved.y).max(resized.width).max(resized.height) > TOUCHING
        })
    }

    /// Finishes all animations.
    pub(crate) fn settle(&mut self) {
        let held = self.held();
        for window in &mut self.windows {
            if Some(window.id) != held {
                window.bounds = window.home.to_canvas();
                window.velocity = Point::default();
            }
        }
        if let Some(held) = held {
            self.push_aside(held);
        }
    }

    fn window(&self, id: EntityId) -> Option<&Window> {
        self.windows.iter().find(|window| window.id == id)
    }

    fn window_mut(&mut self, id: EntityId) -> Option<&mut Window> {
        self.windows.iter_mut().find(|window| window.id == id)
    }

    /// Moves windows out of the way of where `id` is now.
    fn push_aside(&mut self, id: EntityId) {
        let mut bounds = self
            .windows
            .iter()
            .map(|window| window.bounds)
            .collect::<Vec<_>>();
        let displacement = |window: &Window| {
            let offset = window.bounds.origin - window.home.to_canvas().origin;
            offset.x.as_f32().hypot(offset.y.as_f32())
        };
        let mut order = (0..self.windows.len()).collect::<Vec<_>>();
        order.sort_by(|left, right| {
            let (left, right) = (&self.windows[*left], &self.windows[*right]);
            (left.id != id)
                .cmp(&(right.id != id))
                .then_with(|| displacement(left).total_cmp(&displacement(right)))
        });
        let pushed = separate(&mut bounds, &order);
        for ((window, bounds), pushed) in self.windows.iter_mut().zip(bounds).zip(pushed) {
            if bounds.origin.x != window.bounds.origin.x {
                window.velocity.x = 0.;
            }
            if bounds.origin.y != window.bounds.origin.y {
                window.velocity.y = 0.;
            }
            window.bounds = bounds;
            window.pushed = pushed;
        }
    }

    /// Moves the homes of other windows out of the way of the home of `id`.
    fn make_room_for(&mut self, id: EntityId) {
        let mut homes = self
            .windows
            .iter()
            .map(|window| window.home.to_canvas())
            .collect::<Vec<_>>();
        let mut order = (0..self.windows.len()).collect::<Vec<_>>();
        order.sort_by_key(|index| self.windows[*index].id != id);
        separate(&mut homes, &order);
        for (window, home) in self.windows.iter_mut().zip(homes) {
            // Whole cells are exact in floating point, so this doesn't round.
            window.home.x = nearest_cell(home.origin.x);
            window.home.y = nearest_cell(home.origin.y);
        }
    }
}

impl Window {
    /// Moves toward `home` like a critically damped spring, which is as fast as it gets without
    /// overshooting.
    fn spring_home(&mut self, elapsed: f32) {
        let home = self.home.to_canvas();
        let decay = (-SPRING_FREQUENCY * elapsed).exp();
        let spring = |position: Pixels, target: Pixels, velocity: &mut f32| {
            let offset = (position - target).as_f32();
            let change = (*velocity + SPRING_FREQUENCY * offset) * elapsed;
            *velocity = (*velocity - SPRING_FREQUENCY * change) * decay;
            let offset = (offset + change) * decay;
            if offset.abs() < AT_REST.as_f32() && velocity.abs() < AT_REST.as_f32() * 10. {
                *velocity = 0.;
                target
            } else {
                target + px(offset)
            }
        };
        self.bounds.origin.x = spring(self.bounds.origin.x, home.origin.x, &mut self.velocity.x);
        self.bounds.origin.y = spring(self.bounds.origin.y, home.origin.y, &mut self.velocity.y);

        let approach = |length: Pixels, target: Pixels| {
            let offset = (length - target) * decay;
            if offset.abs() < AT_REST {
                target
            } else {
                target + offset
            }
        };
        self.bounds.size.width = approach(self.bounds.size.width, home.size.width);
        self.bounds.size.height = approach(self.bounds.size.height, home.size.height);
    }
}

fn area(bounds: &Bounds<Pixels>) -> f32 {
    bounds.size.width.max(Pixels::ZERO).as_f32() * bounds.size.height.max(Pixels::ZERO).as_f32()
}

fn vertical_gap(first: &Bounds<Pixels>, second: &Bounds<Pixels>) -> Pixels {
    (first.top().max(second.top()) - first.bottom().min(second.bottom())).max(Pixels::ZERO)
}

fn horizontal_gap(first: &Bounds<Pixels>, second: &Bounds<Pixels>) -> Pixels {
    (first.left().max(second.left()) - first.right().min(second.right())).max(Pixels::ZERO)
}

fn overlap(first: &Bounds<Pixels>, second: &Bounds<Pixels>) -> bool {
    first.left() + TOUCHING < second.right()
        && second.left() + TOUCHING < first.right()
        && first.top() + TOUCHING < second.bottom()
        && second.top() + TOUCHING < first.bottom()
}

/// Moves bounds so that none overlap. Those early in `order` have precedence: the first one
/// doesn't move, and others only do if they overlap something that comes before them or that was
/// pushed into them. Returns which ones the first one displaced, directly or through others.
fn separate(bounds: &mut [Bounds<Pixels>], order: &[usize]) -> Vec<bool> {
    let mut displaced = vec![false; bounds.len()];
    let mut settled: Vec<usize> = Vec::with_capacity(bounds.len());
    let mut is_settled = vec![false; bounds.len()];
    for (rank, &seed) in order.iter().enumerate() {
        if is_settled[seed] {
            continue;
        }
        let blocking = settled
            .iter()
            .copied()
            .find(|&other| overlap(&bounds[seed], &bounds[other]));
        if let Some(blocking) = blocking {
            let direction = shortest_way_out(&bounds[seed], &bounds[blocking]);
            move_clear(bounds, seed, &settled, direction);
        }
        settled.push(seed);
        is_settled[seed] = true;

        let mut pushers = VecDeque::from([seed]);
        while let Some(pusher) = pushers.pop_front() {
            let mut hit = (0..bounds.len())
                .filter(|&other| !is_settled[other] && overlap(&bounds[pusher], &bounds[other]))
                .collect::<Vec<_>>();
            // Nearer windows go first, so that they stay nearer.
            let center = bounds[pusher].center();
            let distance = |index: usize| {
                let offset = bounds[index].center() - center;
                offset.x.as_f32().hypot(offset.y.as_f32())
            };
            hit.sort_by(|&left, &right| distance(left).total_cmp(&distance(right)));
            for other in hit {
                let direction = shortest_way_out(&bounds[other], &bounds[pusher]);
                move_clear(bounds, other, &settled, direction);
                settled.push(other);
                is_settled[other] = true;
                displaced[other] = rank == 0;
                pushers.push_back(other);
            }
        }
    }
    displaced
}

fn shortest_way_out(bounds: &Bounds<Pixels>, obstacle: &Bounds<Pixels>) -> SplitDirection {
    let ways = [
        (SplitDirection::Right, obstacle.right() - bounds.left()),
        (SplitDirection::Left, bounds.right() - obstacle.left()),
        (SplitDirection::Down, obstacle.bottom() - bounds.top()),
        (SplitDirection::Up, bounds.bottom() - obstacle.top()),
    ];
    let mut shortest = ways[0];
    for way in ways {
        if way.1 < shortest.1 {
            shortest = way;
        }
    }
    shortest.0
}

/// Moves one of the bounds in a direction until it's clear of all `obstacles`.
fn move_clear(
    bounds: &mut [Bounds<Pixels>],
    index: usize,
    obstacles: &[usize],
    direction: SplitDirection,
) {
    while let Some(obstacle) = obstacles
        .iter()
        .map(|&obstacle| bounds[obstacle])
        .find(|obstacle| overlap(&bounds[index], obstacle))
    {
        let moved = &mut bounds[index];
        match direction {
            SplitDirection::Left => moved.origin.x = obstacle.left() - moved.size.width,
            SplitDirection::Right => moved.origin.x = obstacle.right(),
            SplitDirection::Up => moved.origin.y = obstacle.top() - moved.size.height,
            SplitDirection::Down => moved.origin.y = obstacle.bottom(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::{Rng as _, rngs::StdRng};

    const FRAME: Duration = Duration::from_millis(16);

    fn id(index: u64) -> EntityId {
        EntityId::from(index)
    }

    fn grid(x: i32, y: i32, width: i32, height: i32) -> GridBounds {
        GridBounds {
            x,
            y,
            width,
            height,
        }
    }

    fn layout(homes: &[GridBounds]) -> CanvasLayout {
        let mut layout = CanvasLayout::default();
        for (index, home) in homes.iter().enumerate() {
            layout.insert(id(index as u64 + 1), *home);
        }
        for (index, home) in homes.iter().enumerate() {
            assert_eq!(layout.home(id(index as u64 + 1)), Some(*home));
        }
        layout
    }

    fn cells(x: f32, y: f32) -> Point<Pixels> {
        point(CELL_SIZE * x, CELL_SIZE * y)
    }

    fn animate_until_at_rest(layout: &mut CanvasLayout) {
        for _ in 0..200 {
            if !layout.animate(FRAME) {
                return;
            }
        }
        panic!("windows never came to rest: {layout:?}");
    }

    fn origin_in_cells(layout: &CanvasLayout, id: EntityId) -> (f32, f32) {
        let origin = layout.bounds(id).unwrap().origin;
        (origin.x / CELL_SIZE, origin.y / CELL_SIZE)
    }

    #[track_caller]
    fn assert_no_overlaps(layout: &CanvasLayout) {
        for (index, window) in layout.windows.iter().enumerate() {
            for other in &layout.windows[index + 1..] {
                assert!(
                    !window.home.overlaps(&other.home),
                    "{window:?} overlaps {other:?}"
                );
                assert!(
                    !overlap(&window.bounds, &other.bounds),
                    "{window:?} overlaps {other:?}"
                );
            }
        }
    }

    #[test]
    fn test_moving_pushes_neighbors_which_stay_pushed_on_release() {
        let mut layout = layout(&[
            grid(0, 0, 10, 10),
            grid(10, 0, 10, 10),
            grid(20, 0, 10, 10),
            grid(0, 20, 10, 10),
        ]);

        layout.start_moving(id(1), cells(5., 0.));
        layout.drag_to(cells(9.3, 0.));
        assert_eq!(origin_in_cells(&layout, id(1)), (4.3, 0.));
        assert_eq!(origin_in_cells(&layout, id(2)), (14.3, 0.));
        assert_eq!(origin_in_cells(&layout, id(3)), (24.3, 0.));

        animate_until_at_rest(&mut layout);
        assert_eq!(origin_in_cells(&layout, id(2)), (14.3, 0.));
        assert_eq!(layout.home(id(2)), Some(grid(10, 0, 10, 10)));

        layout.release();
        animate_until_at_rest(&mut layout);
        assert_eq!(layout.home(id(1)), Some(grid(4, 0, 10, 10)));
        assert_eq!(layout.home(id(2)), Some(grid(14, 0, 10, 10)));
        assert_eq!(layout.home(id(3)), Some(grid(24, 0, 10, 10)));
        assert_eq!(layout.home(id(4)), Some(grid(0, 20, 10, 10)));
        assert_no_overlaps(&layout);
    }

    #[test]
    fn test_pushed_windows_return_once_the_moved_one_has_passed() {
        let mut layout = layout(&[grid(0, 0, 10, 10), grid(12, 8, 10, 10)]);

        layout.start_moving(id(1), cells(0., 0.));
        layout.drag_to(cells(4., 0.));
        assert_eq!(origin_in_cells(&layout, id(2)), (14., 8.));

        layout.drag_to(cells(4., -4.));
        layout.drag_to(cells(30., -4.));
        animate_until_at_rest(&mut layout);
        assert_eq!(origin_in_cells(&layout, id(2)), (12., 8.));

        layout.release();
        animate_until_at_rest(&mut layout);
        assert_eq!(layout.home(id(1)), Some(grid(30, -4, 10, 10)));
        assert_eq!(layout.home(id(2)), Some(grid(12, 8, 10, 10)));
    }

    #[test]
    fn test_fast_moves_dont_skip_windows() {
        let mut layout = layout(&[grid(0, 0, 10, 10), grid(12, 0, 10, 10)]);

        layout.start_moving(id(1), cells(0., 0.));
        layout.drag_to(cells(40., 0.));
        assert_eq!(origin_in_cells(&layout, id(2)), (50., 0.));
    }

    #[test]
    fn test_cancel_restores_everything() {
        let mut layout = layout(&[grid(0, 0, 10, 10), grid(10, 0, 10, 10)]);

        layout.start_moving(id(1), cells(0., 0.));
        layout.drag_to(cells(7., 2.));
        layout.cancel();
        animate_until_at_rest(&mut layout);
        assert_eq!(origin_in_cells(&layout, id(1)), (0., 0.));
        assert_eq!(origin_in_cells(&layout, id(2)), (10., 0.));
    }

    #[test]
    fn test_resizing_moves_neighbors_without_resizing_them() {
        let mut layout = layout(&[grid(0, 0, 10, 10), grid(10, 0, 10, 10)]);

        let right = ResizeEdges {
            right: true,
            ..Default::default()
        };
        layout.start_resizing(id(1), right, cells(10., 5.));
        layout.drag_to(cells(15.4, 9.));
        assert_eq!(origin_in_cells(&layout, id(2)), (15.4, 0.));
        layout.release();
        animate_until_at_rest(&mut layout);
        assert_eq!(layout.home(id(1)), Some(grid(0, 0, 15, 10)));
        assert_eq!(layout.home(id(2)), Some(grid(15, 0, 10, 10)));

        let top_left = ResizeEdges {
            left: true,
            top: true,
            ..Default::default()
        };
        layout.start_resizing(id(1), top_left, cells(0., 0.));
        layout.drag_to(cells(100., 100.));
        layout.release();
        animate_until_at_rest(&mut layout);
        assert_eq!(
            layout.home(id(1)),
            Some(grid(
                15 - MIN_WINDOW_SIZE.width,
                10 - MIN_WINDOW_SIZE.height,
                MIN_WINDOW_SIZE.width,
                MIN_WINDOW_SIZE.height
            ))
        );
    }

    #[test]
    fn test_resize_handles() {
        let bounds = Bounds::new(point(px(100.), px(100.)), size(px(200.), px(100.)));
        let handles = ResizeEdges::handles(bounds, px(5.), px(2.));
        let handle_at = |x: f32, y: f32| {
            handles
                .iter()
                .rev()
                .find(|(_, area)| area.contains(&point(px(x), px(y))))
                .map(|(edges, _)| [edges.left, edges.right, edges.top, edges.bottom])
        };
        assert_eq!(handle_at(200., 150.), None);
        assert_eq!(handle_at(103., 150.), None);
        assert_eq!(handle_at(90., 150.), None);
        assert_eq!(handle_at(98., 150.), Some([true, false, false, false]));
        assert_eq!(handle_at(303., 150.), Some([false, true, false, false]));
        assert_eq!(handle_at(200., 101.), Some([false, false, true, false]));
        assert_eq!(handle_at(200., 204.), Some([false, false, false, true]));
        assert_eq!(handle_at(97., 104.), Some([true, false, true, false]));
        assert_eq!(handle_at(296., 203.), Some([false, true, false, true]));
    }

    #[test]
    fn test_new_windows_go_next_to_the_anchor() {
        let mut layout = CanvasLayout::default();
        let visible = grid(0, 0, 60, 40).to_canvas();
        let window_size = size(20, 16);

        let first = layout.free_spot(window_size, None, visible);
        assert_eq!(first, grid(20, 12, 20, 16));
        layout.insert(id(1), first);

        let second = layout.free_spot(window_size, Some(id(1)), visible);
        assert_eq!(second, grid(40, 12, 20, 16));
        layout.insert(id(2), second);

        let third = layout.free_spot(window_size, Some(id(1)), visible);
        assert_eq!(third, grid(0, 12, 20, 16));
        layout.insert(id(3), third);

        let fourth = layout.free_spot(window_size, Some(id(1)), visible);
        assert_eq!(fourth, grid(20, 28, 20, 16));
        assert_no_overlaps(&layout);
    }

    #[test]
    fn test_navigation() {
        let layout = layout(&[
            grid(0, 0, 10, 10),
            grid(10, 0, 10, 20),
            grid(0, 10, 10, 10),
            grid(30, 2, 10, 10),
        ]);
        assert_eq!(
            layout.neighbor(id(1), SplitDirection::Right),
            Some(id(2)),
            "the adjacent window"
        );
        assert_eq!(layout.neighbor(id(1), SplitDirection::Down), Some(id(3)));
        assert_eq!(layout.neighbor(id(1), SplitDirection::Left), None);
        assert_eq!(layout.neighbor(id(1), SplitDirection::Up), None);
        assert_eq!(layout.neighbor(id(3), SplitDirection::Right), Some(id(2)));
        assert_eq!(layout.neighbor(id(2), SplitDirection::Right), Some(id(4)));
        assert_eq!(layout.neighbor(id(2), SplitDirection::Left), Some(id(1)));
        assert_eq!(layout.neighbor(id(4), SplitDirection::Left), Some(id(2)));
        assert_eq!(layout.reading_order(), [id(1), id(2), id(4), id(3)]);
    }

    #[test]
    fn test_swap_and_move_to_border() {
        let mut layout = layout(&[grid(0, 0, 10, 10), grid(10, 0, 20, 10), grid(0, 10, 10, 10)]);

        layout.swap(id(1), id(2));
        layout.settle();
        assert_eq!(layout.home(id(1)), Some(grid(10, 0, 10, 10)));
        assert_no_overlaps(&layout);

        layout.move_to_border(id(1), SplitDirection::Left);
        layout.settle();
        assert_no_overlaps(&layout);
        assert!(
            layout
                .ids()
                .all(|other| layout.home(id(1)).unwrap().x <= layout.home(other).unwrap().x)
        );
    }

    #[gpui::test(iterations = 50)]
    fn test_random_interactions(mut rng: StdRng) {
        let mut layout = CanvasLayout::default();
        let visible = grid(0, 0, 60, 40).to_canvas();
        for index in 0..rng.random_range(2..20) {
            let window_size = size(rng.random_range(8..30), rng.random_range(5..30));
            let anchor = (index > 0).then(|| id(rng.random_range(0..index)));
            let spot = layout.free_spot(window_size, anchor, visible);
            layout.insert(id(index), spot);
            assert_eq!(layout.home(id(index)), Some(spot));
        }
        assert_no_overlaps(&layout);

        let ids = layout.ids().collect::<Vec<_>>();
        for _ in 0..10 {
            let held = ids[rng.random_range(0..ids.len())];
            let mut pointer = layout.bounds(held).unwrap().origin;
            if rng.random_bool(0.5) {
                layout.start_moving(held, pointer);
            } else {
                let edges = ResizeEdges {
                    left: true,
                    top: true,
                    ..Default::default()
                };
                layout.start_resizing(held, edges, pointer);
            }
            for _ in 0..rng.random_range(1..20) {
                pointer += point(
                    px(rng.random_range(-300.0..300.)),
                    px(rng.random_range(-300.0..300.)),
                );
                layout.drag_to(pointer);
                layout.animate(FRAME);
                for (index, window) in layout.windows.iter().enumerate() {
                    for other in &layout.windows[index + 1..] {
                        assert!(!overlap(&window.bounds, &other.bounds));
                    }
                }
            }
            if rng.random_bool(0.8) {
                layout.release();
            } else {
                layout.cancel();
            }
            animate_until_at_rest(&mut layout);
            assert_no_overlaps(&layout);
            for window in &layout.windows {
                assert_eq!(window.bounds, window.home.to_canvas());
            }
        }
    }
}
