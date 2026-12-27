//! Subtrees drawn in a coordinate space of their own, such as the contents of a zoomable canvas.
//!
//! Inside [`Window::with_transform`], layout, painting, hitboxes and mouse events all use the
//! subtree's local coordinates, in which it doesn't move or grow when the transform changes.
//! Recordings of cached views therefore stay valid while a canvas pans and zooms: replaying one
//! only maps the recorded primitives from the transform they were last drawn with to the new one.

use super::Frame;
use crate::util::round_to_device_pixel;
use crate::{
    AtlasKey, Bounds, ContentMask, EntityId, Pixels, Point, ScaledPixels, Size,
    TransformationMatrix, Window, point,
};
use std::ops::Range;

/// Identifies a transformed subtree from one frame to the next.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TransformId {
    owner: EntityId,
    part: TransformPart,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum TransformPart {
    /// The subtree itself.
    Contents,
    /// Elements that the subtree deferred, which may extend past its clip.
    Deferred,
    /// Deferred elements that keep their size when the subtree is scaled. This has the bits of the
    /// local position that they stay attached to.
    Unscaled { x: u32, y: u32 },
}

impl From<EntityId> for TransformId {
    fn from(owner: EntityId) -> Self {
        Self {
            owner,
            part: TransformPart::Contents,
        }
    }
}

impl TransformId {
    /// The transform for elements attached to a local position of a subtree, which is part of the
    /// ID, given the transform of anything else that the subtree deferred.
    fn unscaled(&self, deferred: &ElementTransform) -> Option<ElementTransform> {
        let TransformPart::Unscaled { x, y } = self.part else {
            return None;
        };
        let anchor = point(Pixels(f32::from_bits(x)), Pixels(f32::from_bits(y)));
        Some(ElementTransform {
            origin: deferred.point_to_window(anchor) - anchor,
            scale: 1.,
            settled: true,
            ..*deferred
        })
    }
}

/// How a subtree's local coordinates map to the window. See [`Window::with_transform`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ElementTransform {
    /// Where the subtree's local origin is in the window.
    pub origin: Point<Pixels>,
    /// The size of a local pixel in window pixels.
    pub scale: f32,
    /// The part of the window the subtree may paint and receive mouse events in.
    pub clip: Bounds<Pixels>,
    /// Whether the scale is final. Until it is, cached views are stretched to the current scale
    /// rather than redrawn, which keeps zooming smooth at the cost of blurry text.
    pub settled: bool,
}

impl ElementTransform {
    /// Maps a position in the window to the subtree's coordinates.
    pub fn point_to_local(&self, position: Point<Pixels>) -> Point<Pixels> {
        (position - self.origin) / self.scale
    }

    /// Maps a position in the subtree's coordinates to the window.
    pub fn point_to_window(&self, position: Point<Pixels>) -> Point<Pixels> {
        position * self.scale + self.origin
    }

    /// Maps bounds in the window to the subtree's coordinates.
    pub fn bounds_to_local(&self, bounds: Bounds<Pixels>) -> Bounds<Pixels> {
        Bounds::new(
            self.point_to_local(bounds.origin),
            bounds.size.map(|length| length / self.scale),
        )
    }

    /// Maps bounds in the subtree's coordinates to the window.
    pub fn bounds_to_window(&self, bounds: Bounds<Pixels>) -> Bounds<Pixels> {
        Bounds::new(
            self.point_to_window(bounds.origin),
            bounds.size.map(|length| length * self.scale),
        )
    }

    fn device_origin(&self, scale_factor: f32) -> Point<ScaledPixels> {
        self.origin
            .map(|coordinate| ScaledPixels(round_to_device_pixel(coordinate.0, scale_factor)))
    }
}

/// Where the scene places the primitives inserted into it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SceneTransform {
    pub(crate) offset: Point<ScaledPixels>,
    pub(crate) clip: Bounds<ScaledPixels>,
}

/// Maps primitives from where they were last drawn to where they belong now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ReplayTransform {
    pub(crate) scale: f32,
    pub(crate) offset: Point<ScaledPixels>,
}

impl ReplayTransform {
    pub(crate) const IDENTITY: Self = Self {
        scale: 1.,
        offset: Point {
            x: ScaledPixels(0.),
            y: ScaledPixels(0.),
        },
    };

    fn between(previous: &ElementTransform, next: &ElementTransform, scale_factor: f32) -> Self {
        let scale = if previous.scale == next.scale {
            1.
        } else {
            next.scale / previous.scale
        };
        let previous_origin = previous.device_origin(scale_factor);
        let next_origin = next.device_origin(scale_factor);
        Self {
            scale,
            offset: point(
                next_origin.x - previous_origin.x * scale,
                next_origin.y - previous_origin.y * scale,
            ),
        }
    }

    pub(crate) fn map_point(&self, position: Point<ScaledPixels>) -> Point<ScaledPixels> {
        point(
            position.x * self.scale + self.offset.x,
            position.y * self.scale + self.offset.y,
        )
    }

    pub(crate) fn map_bounds(&self, bounds: Bounds<ScaledPixels>) -> Bounds<ScaledPixels> {
        Bounds::new(
            self.map_point(bounds.origin),
            bounds.size.map(|length| length * self.scale),
        )
    }

    /// Maps a transformation of primitives so that it has the same effect on mapped primitives.
    pub(crate) fn map_matrix(&self, matrix: TransformationMatrix) -> TransformationMatrix {
        let [[xx, xy], [yx, yy]] = matrix.rotation_scale;
        let [x, y] = matrix.translation;
        let Point {
            x: ScaledPixels(offset_x),
            y: ScaledPixels(offset_y),
        } = self.offset;
        TransformationMatrix {
            translation: [
                x * self.scale + (offset_x - (xx * offset_x + xy * offset_y)),
                y * self.scale + (offset_y - (yx * offset_x + yy * offset_y)),
            ],
            ..matrix
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ActiveTransform {
    pub(super) id: TransformId,
    pub(super) transform: ElementTransform,
}

impl Window {
    /// Draws a subtree in its own coordinate space, where it starts at the origin and is `size`
    /// large. Call this with the same `id` for both the prepaint and paint of the subtree.
    ///
    /// Within `f`, [`Self::mouse_position`], hitboxes and the events passed to mouse listeners
    /// are in local coordinates. Transforms can't be nested.
    pub fn with_transform<R>(
        &mut self,
        id: impl Into<TransformId>,
        transform: ElementTransform,
        size: Size<Pixels>,
        f: impl FnOnce(&mut Self) -> R,
    ) -> R {
        self.invalidator.debug_assert_paint_or_prepaint();
        debug_assert!(
            self.active_transform.is_none(),
            "transforms can't be nested"
        );
        let id = id.into();
        self.next_frame.insert_transform(id, transform);
        self.next_frame.insert_transform(
            TransformId {
                part: TransformPart::Deferred,
                ..id
            },
            ElementTransform {
                clip: Bounds::new(Point::default(), self.viewport_size),
                ..transform
            },
        );
        // A canvas redraws itself for every step of a pan. Unlike other cached views, those in a
        // transformed subtree can't depend on more of their surroundings than their cache key has.
        let refreshing = std::mem::replace(&mut self.refreshing, self.refreshing_window);
        let result = self.with_active_transform(Some(id), |window| {
            window.element_offset_stack.push(Point::default());
            // The window's own clip is applied where the subtree meets the scene, so that a
            // recording also covers what is scrolled out of view.
            window.content_mask_stack.push(ContentMask {
                bounds: Bounds::new(Point::default(), size),
            });
            let result = f(window);
            window.content_mask_stack.pop();
            window.element_offset_stack.pop();
            result
        });
        self.refreshing = refreshing;
        result
    }

    /// Runs `f` in the coordinate space `id` has in the frame being drawn.
    pub(super) fn with_active_transform<R>(
        &mut self,
        id: Option<TransformId>,
        f: impl FnOnce(&mut Self) -> R,
    ) -> R {
        let active = id.and_then(|id| {
            let transform = *self.next_frame.transforms.get(&id)?;
            Some(ActiveTransform { id, transform })
        });
        let scene_transform = active.map(|active| SceneTransform {
            offset: active.transform.device_origin(self.scale_factor),
            clip: active
                .transform
                .clip
                .map(|length| ScaledPixels(round_to_device_pixel(length.0, self.scale_factor))),
        });
        let previous = std::mem::replace(&mut self.active_transform, active);
        let previous_scene_transform = self.next_frame.scene.set_transform(scene_transform);
        let result = f(self);
        self.next_frame
            .scene
            .set_transform(previous_scene_transform);
        self.active_transform = previous;
        result
    }

    /// Runs an event listener in the coordinate space `id` has on screen.
    pub(crate) fn with_rendered_transform<R>(
        &mut self,
        id: Option<TransformId>,
        f: impl FnOnce(&mut Self, Option<&ElementTransform>) -> R,
    ) -> R {
        let Some((id, transform)) =
            id.and_then(|id| Some((id, *self.rendered_frame.transforms.get(&id)?)))
        else {
            return f(self, None);
        };
        let previous = self
            .active_transform
            .replace(ActiveTransform { id, transform });
        let result = f(self, Some(&transform));
        self.active_transform = previous;
        result
    }

    pub(crate) fn active_transform_id(&self) -> Option<TransformId> {
        self.active_transform.map(|active| active.id)
    }

    /// The transform for elements deferred now, which draw over the subtree they came from.
    pub(super) fn deferred_transform_id(&self) -> Option<TransformId> {
        self.active_transform_id().map(|id| match id.part {
            TransformPart::Contents | TransformPart::Deferred => TransformId {
                part: TransformPart::Deferred,
                ..id
            },
            TransformPart::Unscaled { .. } => id,
        })
    }

    /// Like [`Self::deferred_transform_id`], but for elements that aren't scaled along with the
    /// subtree. They stay in place relative to `anchor`, a local position.
    pub(super) fn unscaled_transform_id(&mut self, anchor: Point<Pixels>) -> Option<TransformId> {
        let deferred_id = self.deferred_transform_id()?;
        if matches!(deferred_id.part, TransformPart::Unscaled { .. }) {
            return Some(deferred_id);
        }
        let deferred = *self.next_frame.transforms.get(&deferred_id)?;
        let id = TransformId {
            part: TransformPart::Unscaled {
                x: anchor.x.0.to_bits(),
                y: anchor.y.0.to_bits(),
            },
            ..deferred_id
        };
        let transform = id.unscaled(&deferred)?;
        self.next_frame.insert_transform(id, transform);
        Some(id)
    }

    pub(super) fn replay_transform(&self) -> ReplayTransform {
        self.active_transform
            .and_then(|active| {
                let previous = self.rendered_frame.transforms.get(&active.id)?;
                Some(ReplayTransform::between(
                    previous,
                    &active.transform,
                    self.scale_factor,
                ))
            })
            .unwrap_or(ReplayTransform::IDENTITY)
    }

    pub(super) fn point_to_window(&self, position: Point<Pixels>) -> Point<Pixels> {
        self.active_transform.map_or(position, |active| {
            active.transform.point_to_window(position)
        })
    }

    pub(crate) fn bounds_to_window(&self, bounds: Bounds<Pixels>) -> Bounds<Pixels> {
        self.active_transform
            .map_or(bounds, |active| active.transform.bounds_to_window(bounds))
    }

    pub(super) fn bounds_to_local(&self, bounds: Bounds<Pixels>) -> Bounds<Pixels> {
        self.active_transform
            .map_or(bounds, |active| active.transform.bounds_to_local(bounds))
    }

    /// The size of a pixel of the coordinate space being drawn in, in window pixels. This is 1
    /// outside of [`Self::with_transform`].
    pub fn transform_scale(&self) -> f32 {
        self.active_transform
            .map_or(1., |active| active.transform.scale)
    }

    /// The number of device pixels in a pixel of the coordinate space being drawn in.
    ///
    /// Use this rather than [`Self::scale_factor`] to turn coordinates into [`ScaledPixels`].
    /// Layout should use the scale factor, so that it doesn't depend on the transform.
    pub fn paint_scale_factor(&self) -> f32 {
        self.scale_factor * self.transform_scale()
    }

    /// The bounds of the window's drawable area in the coordinate space being drawn in.
    ///
    /// Outside of [`Self::with_transform`], these start at the origin and have the size returned
    /// by [`Self::viewport_size`].
    pub fn viewport_bounds(&self) -> Bounds<Pixels> {
        let bounds = Bounds::new(Point::default(), self.viewport_size);
        self.bounds_to_local(bounds)
    }

    /// The position of the mouse in the coordinate space `id` has in the latest frame, for
    /// callbacks that run outside of it.
    pub(crate) fn mouse_position_within(&self, id: Option<TransformId>) -> Point<Pixels> {
        id.and_then(|id| {
            self.next_frame
                .transforms
                .get(&id)
                .or_else(|| self.rendered_frame.transforms.get(&id))
        })
        .map_or(self.mouse_position, |transform| {
            transform.point_to_local(self.mouse_position)
        })
    }

    /// The position of the mouse relative to the window, even within [`Self::with_transform`].
    pub fn window_mouse_position(&self) -> Point<Pixels> {
        self.mouse_position
    }

    /// Drops the text that zooming rasterized at scales which are no longer on screen.
    pub(super) fn evict_unused_glyph_scales(&mut self) {
        let transforms = &self.rendered_frame.transforms;
        if transforms.values().any(|transform| !transform.settled) {
            // Cached views may still show text of the scale they were last drawn at.
            self.settled_glyph_scales = None;
            return;
        }
        let mut scales = transforms
            .values()
            .map(|transform| self.scale_factor * transform.scale)
            .collect::<Vec<_>>();
        scales.sort_by(f32::total_cmp);
        scales.dedup();
        if self.settled_glyph_scales.as_ref() == Some(&scales) {
            return;
        }
        let scale_factor = self.scale_factor;
        self.sprite_atlas.remove_where(&mut |key| match key {
            AtlasKey::Glyph(params) => {
                params.scale_factor != scale_factor && !scales.contains(&params.scale_factor)
            }
            AtlasKey::Svg(_) | AtlasKey::Image(_) => false,
        });
        self.sprite_atlas.take_glyphs_invalidated();
        self.glyph_cache.clear();
        self.settled_glyph_scales = Some(scales);
    }
}

impl Frame {
    fn insert_transform(&mut self, id: TransformId, transform: ElementTransform) {
        if self.transforms.insert(id, transform).is_none() {
            self.transform_ids.push(id);
        }
    }

    pub(super) fn truncate_transforms(&mut self, len: usize) {
        for id in self
            .transform_ids
            .drain(len.min(self.transform_ids.len())..)
        {
            self.transforms.remove(&id);
        }
    }

    /// Carries over the transforms within a replayed part of `previous`.
    pub(super) fn reuse_transforms(&mut self, previous: &Frame, range: Range<usize>) {
        for id in previous.transform_ids.get(range).unwrap_or_default() {
            let deferred_id = TransformId {
                part: TransformPart::Deferred,
                ..*id
            };
            let moved = self
                .transforms
                .get(&deferred_id)
                .and_then(|deferred| id.unscaled(deferred));
            if let Some(transform) = moved.or_else(|| previous.transforms.get(id).copied()) {
                self.insert_transform(*id, transform);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        AnyElement, BoxShadow, Context, ElementTransform, Entity, IntoElement, Modifiers,
        MouseButton, MouseDownEvent, PathBuilder, Pixels, Point, Render, ScrollDelta, ScrollEvent,
        Size, StyleRefinement, TestAppContext, VisualTestContext, Window, anchored, canvas,
        deferred, div, point, prelude::*, px, rgb, size,
    };
    use std::{cell::RefCell, rc::Rc};

    const CONTENT_SIZE: Size<Pixels> = Size {
        width: Pixels(200.),
        height: Pixels(100.),
    };

    #[derive(Default)]
    struct Content {
        renders: usize,
        mouse_downs: Vec<Point<Pixels>>,
        scrolls: Vec<Point<Pixels>>,
        menu_position: Option<Point<Pixels>>,
        menu_mouse_downs: Vec<Point<Pixels>>,
    }

    impl Render for Content {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            self.renders += 1;
            div()
                .id("content")
                .size_full()
                .bg(rgb(0x202020))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, event: &MouseDownEvent, window, _| {
                        assert_eq!(window.mouse_position(), event.position);
                        this.mouse_downs.push(event.position);
                    }),
                )
                .on_scroll(cx.listener(|this, event: &ScrollEvent, _, _| {
                    if let ScrollDelta::Pixels(delta) = event.delta {
                        this.scrolls.push(delta);
                    }
                }))
                .child(
                    div()
                        .absolute()
                        .left(px(10.))
                        .top(px(10.))
                        .size(px(30.))
                        .border_2()
                        .border_color(rgb(0xffffff))
                        .rounded(px(5.))
                        .shadow(vec![
                            BoxShadow::new(px(1.), px(2.), crate::red()).blur_radius(px(4.)),
                        ])
                        .bg(rgb(0x00ff00)),
                )
                .child(
                    canvas(
                        |_, _, _| {},
                        |bounds, _, window, _| {
                            let mut builder = PathBuilder::fill();
                            builder.move_to(bounds.origin);
                            builder.curve_to(bounds.bottom_right(), bounds.top_right());
                            builder.line_to(bounds.bottom_left());
                            builder.close();
                            if let Ok(path) = builder.build() {
                                window.paint_path(path, rgb(0x0000ff));
                            }
                        },
                    )
                    .absolute()
                    .left(px(150.))
                    .top(px(20.))
                    .size(px(40.)),
                )
                .children(self.menu_position.map(|position| {
                    let menu = div()
                        .id("menu")
                        .occlude()
                        .w(px(80.))
                        .h(px(60.))
                        .bg(rgb(0xff0000))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, event: &MouseDownEvent, _, _| {
                                this.menu_mouse_downs.push(event.position);
                            }),
                        );
                    deferred(anchored().position(position).child(menu)).unscaled_at(position)
                }))
        }
    }

    struct Root {
        transform: ElementTransform,
        content: Entity<Content>,
    }

    impl Render for Root {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let id = self.content.entity_id();
            let content = self.content.clone();
            let transform = self.transform;
            canvas(
                move |_, window, cx| {
                    window.with_transform(id, transform, CONTENT_SIZE, |window| {
                        let mut element: AnyElement = content
                            .cached(StyleRefinement::default().size_full())
                            .into_any_element();
                        element.prepaint_as_root(Point::default(), CONTENT_SIZE.into(), window, cx);
                        element
                    })
                },
                move |_, mut element, window, cx| {
                    window.with_transform(id, transform, CONTENT_SIZE, |window| {
                        element.paint(window, cx)
                    })
                },
            )
            .size_full()
        }
    }

    fn transform(origin: Point<Pixels>, scale: f32) -> ElementTransform {
        ElementTransform {
            origin,
            scale,
            clip: crate::Bounds::new(point(px(20.), px(30.)), size(px(300.), px(200.))),
            settled: true,
        }
    }

    fn scene_text(window: &Window) -> String {
        let scene = &window.rendered_frame.scene;
        let (mut paints, mut curves, mut tiles) = (Vec::new(), Vec::new(), Vec::new());
        for path in &scene.paths {
            path.append_to(&mut paints, &mut curves, &mut tiles);
        }
        format!(
            "{:#?}{:#?}{paints:#?}{curves:#?}{tiles:#?}",
            scene.quads, scene.shadows
        )
    }

    /// Compares scenes whose coordinates may differ by up to `tolerance` device pixels.
    #[track_caller]
    fn assert_same_scene(left: &str, right: &str, tolerance: f32) {
        let is_number =
            |character: char| character.is_ascii_digit() || matches!(character, '.' | '-' | 'e');
        assert_eq!(left.lines().count(), right.lines().count());
        for (left, right) in left.lines().zip(right.lines()) {
            let [left_words, right_words] = [left, right].map(|line| {
                line.split(|character| !is_number(character))
                    .filter_map(|word| word.parse::<f32>().ok())
                    .collect::<Vec<_>>()
            });
            let [left_text, right_text] = [left, right].map(|line| line.replace(is_number, ""));
            assert_eq!(left_text, right_text);
            assert_eq!(left_words.len(), right_words.len());
            for (left_number, right_number) in left_words.iter().zip(&right_words) {
                assert!(
                    (left_number - right_number).abs() <= tolerance,
                    "{left} differs from {right}"
                );
            }
        }
    }

    /// Draws the root with `transform`, returning the scene.
    fn draw_with(
        root: &Entity<Root>,
        transform: ElementTransform,
        cx: &mut VisualTestContext,
    ) -> String {
        root.update(cx, |root, cx| {
            root.transform = transform;
            cx.notify();
        });
        cx.run_until_parked();
        cx.update(|window, _| scene_text(window))
    }

    fn redraw(cx: &mut VisualTestContext) -> String {
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        cx.update(|window, _| scene_text(window))
    }

    fn renders(root: &Entity<Root>, cx: &mut VisualTestContext) -> usize {
        root.read_with(cx, |root, cx| root.content.read(cx).renders)
    }

    fn setup(
        initial: ElementTransform,
        cx: &mut TestAppContext,
    ) -> (Entity<Root>, &mut VisualTestContext) {
        let (root, cx) = cx.add_window_view(|_, cx| Root {
            transform: initial,
            content: cx.new(|_| Content::default()),
        });
        cx.run_until_parked();
        (root, cx)
    }

    #[gpui::test]
    fn scales_and_moves_what_is_painted(cx: &mut TestAppContext) {
        let (_, cx) = setup(transform(point(px(40.), px(50.)), 1.5), cx);
        cx.update(|window, _| {
            let scale_factor = window.scale_factor();
            let quads = &window.rendered_frame.scene.quads;
            let background = quads.first().unwrap();
            assert_eq!(
                background.bounds.origin,
                point(px(40.), px(50.)).scale(scale_factor)
            );
            assert_eq!(
                background.bounds.size,
                size(px(300.), px(150.)).scale(scale_factor)
            );
            let child = quads
                .iter()
                .find(|quad| quad.border_widths.top.0 > 0.)
                .unwrap();
            assert_eq!(
                child.bounds.origin,
                point(px(55.), px(65.)).scale(scale_factor)
            );
            assert_eq!(
                child.bounds.size,
                size(px(45.), px(45.)).scale(scale_factor)
            );
            assert_eq!(child.border_widths.top, px(3.).scale(scale_factor));
            assert_eq!(child.corner_radii.top_left, px(7.5).scale(scale_factor));
        });
    }

    #[gpui::test]
    fn panning_replays_cached_views_where_they_moved(cx: &mut TestAppContext) {
        let (root, cx) = setup(transform(point(px(40.), px(50.)), 1.5), cx);
        // Some of these hide part or all of the content behind the clip, and later reveal it.
        for origin in [
            point(px(-35.5), px(47.)),
            point(px(-1000.), px(50.)),
            point(px(21.), px(-33.5)),
            point(px(60.), px(80.)),
        ] {
            let before = renders(&root, cx);
            let replayed = draw_with(&root, transform(origin, 1.5), cx);
            assert_eq!(renders(&root, cx), before, "panning must not redraw");
            let redrawn = redraw(cx);
            assert!(renders(&root, cx) > before);
            assert_same_scene(&replayed, &redrawn, 0.01);
        }
    }

    #[gpui::test]
    fn menus_keep_their_size(cx: &mut TestAppContext) {
        let menu_position = point(px(20.), px(80.));
        let (root, cx) = setup(transform(point(px(40.), px(50.)), 0.5), cx);
        root.update(cx, |root, cx| {
            root.content.update(cx, |content, cx| {
                content.menu_position = Some(menu_position);
                cx.notify();
            });
        });
        cx.run_until_parked();

        // The last one replays the menu along with the rest.
        for (origin, scale) in [
            (point(px(40.), px(50.)), 0.5),
            (point(px(60.), px(20.)), 2.),
            (point(px(90.), px(70.)), 2.),
        ] {
            let before = renders(&root, cx);
            draw_with(&root, transform(origin, scale), cx);
            if origin.x == px(90.) {
                assert_eq!(renders(&root, cx), before);
            }
            let menu_origin = origin + menu_position * scale;
            cx.update(|window, _| {
                let scale_factor = window.scale_factor();
                let menu_size = size(px(80.), px(60.)).scale(scale_factor);
                let menu = window
                    .rendered_frame
                    .scene
                    .quads
                    .iter()
                    .find(|quad| quad.bounds.size == menu_size)
                    .unwrap();
                assert_eq!(menu.bounds.origin, menu_origin.scale(scale_factor));
            });

            let position_in_menu = point(px(70.), px(50.));
            cx.simulate_click(menu_origin + position_in_menu, Modifiers::default());
            root.update(cx, |root, cx| {
                root.content.update(cx, |content, _| {
                    let mouse_downs = std::mem::take(&mut content.menu_mouse_downs);
                    assert_eq!(mouse_downs, [menu_position + position_in_menu]);
                    assert_eq!(content.mouse_downs, []);
                })
            });
        }
    }

    #[gpui::test]
    fn zooming_stretches_cached_views_until_it_settles(cx: &mut TestAppContext) {
        let (root, cx) = setup(transform(point(px(40.), px(50.)), 1.), cx);
        let before = renders(&root, cx);
        for scale in [1.25, 1.5, 2.] {
            let zooming = ElementTransform {
                settled: false,
                ..transform(point(px(40.), px(50.)), scale)
            };
            draw_with(&root, zooming, cx);
        }
        assert_eq!(renders(&root, cx), before);
        let quads = |window: &mut Window, _: &mut crate::App| {
            format!("{:#?}", window.rendered_frame.scene.quads)
        };
        let stretched = cx.update(quads);
        draw_with(&root, transform(point(px(40.), px(50.)), 2.), cx);
        assert_eq!(renders(&root, cx), before + 1);
        // Redrawing also snaps every edge to a device pixel at the new scale.
        assert_same_scene(&stretched, &cx.update(quads), 2.01);
    }

    #[gpui::test]
    fn mouse_events_use_local_coordinates(cx: &mut TestAppContext) {
        let (root, cx) = setup(transform(point(px(40.), px(50.)), 2.), cx);
        // Move the content without redrawing it, so its listeners are replayed.
        draw_with(&root, transform(point(px(60.), px(70.)), 2.), cx);

        cx.simulate_click(point(px(80.), px(100.)), Modifiers::default());
        // Beyond the clip, although the content extends there.
        cx.simulate_click(point(px(330.), px(100.)), Modifiers::default());
        // Within the clip, but beside the content.
        cx.simulate_click(point(px(50.), px(100.)), Modifiers::default());
        cx.simulate_event(ScrollEvent {
            position: point(px(80.), px(100.)),
            delta: ScrollDelta::Pixels(point(px(0.), px(-30.))),
            ..Default::default()
        });
        root.read_with(cx, |root, cx| {
            let content = root.content.read(cx);
            assert_eq!(content.mouse_downs, [point(px(10.), px(15.))]);
            assert_eq!(content.scrolls, [point(px(0.), px(-15.))]);
        });
    }

    #[gpui::test]
    fn cached_views_survive_a_redraw_of_the_view_around_the_transform(cx: &mut TestAppContext) {
        struct Outer(Entity<Root>);

        impl Render for Outer {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div().size_full().child(
                    self.0
                        .clone()
                        .cached(StyleRefinement::default().size_full()),
                )
            }
        }

        let (outer, cx) = cx.add_window_view(|_, cx| {
            Outer(cx.new(|cx| Root {
                transform: transform(point(px(40.), px(50.)), 2.),
                content: cx.new(|_| Content::default()),
            }))
        });
        cx.run_until_parked();
        let root = outer.read_with(cx, |outer, _| outer.0.clone());
        let before = renders(&root, cx);
        draw_with(&root, transform(point(px(60.), px(70.)), 2.), cx);
        assert_eq!(renders(&root, cx), before);
        redraw(cx);
        assert_eq!(renders(&root, cx), before + 1);
    }

    #[gpui::test]
    fn transforms_within_a_replayed_view_are_kept(cx: &mut TestAppContext) {
        struct Outer {
            root: Entity<Root>,
            positions: Rc<RefCell<Vec<Point<Pixels>>>>,
        }

        impl Render for Outer {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let positions = self.positions.clone();
                div()
                    .size_full()
                    .on_mouse_down(MouseButton::Left, move |event, _, _| {
                        positions.borrow_mut().push(event.position)
                    })
                    .child(
                        self.root
                            .clone()
                            .cached(StyleRefinement::default().size_full()),
                    )
            }
        }

        let positions = Rc::new(RefCell::new(Vec::new()));
        let (outer, cx) = cx.add_window_view(|_, cx| Outer {
            root: cx.new(|cx| Root {
                transform: transform(point(px(40.), px(50.)), 2.),
                content: cx.new(|_| Content::default()),
            }),
            positions: positions.clone(),
        });
        cx.run_until_parked();
        let drawn = cx.update(|window, _| scene_text(window));
        for _ in 0..2 {
            outer.update(cx, |_, cx| cx.notify());
            cx.run_until_parked();
            assert_eq!(cx.update(|window, _| scene_text(window)), drawn);
        }
        outer.read_with(cx, |outer, cx| {
            assert_eq!(outer.root.read(cx).content.read(cx).renders, 1);
        });

        cx.simulate_click(point(px(80.), px(100.)), Modifiers::default());
        assert_eq!(*positions.borrow(), [point(px(80.), px(100.))]);
        outer.read_with(cx, |outer, cx| {
            let content = outer.root.read(cx).content.read(cx);
            assert_eq!(content.mouse_downs, [point(px(20.), px(25.))]);
        });
    }
}
