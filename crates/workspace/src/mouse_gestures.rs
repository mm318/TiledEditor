//! Gestures of the mouse, which are bound to actions in the keymap in the same way as keys.

use gpui::{Action, App, KeyContext, Keystroke, Modifiers, actions};

actions!(
    mouse,
    [
        /// Moves around on the canvas.
        PanCanvas,
        /// Zooms in and out of the canvas.
        ZoomCanvas,
        /// Adds a cursor, or removes the one that's there.
        AddCursor,
        /// Selects text in addition to what's already selected.
        AddSelection,
        /// Selects a block of text.
        SelectColumns,
        /// Selects a block of text, starting from the cursor.
        ExtendColumns,
        /// Goes to the definition of the symbol, or opens the link.
        GoToDefinition,
        /// Goes to the type definition of the symbol, or opens the link.
        GoToTypeDefinition,
        /// Opens the definition of the symbol in another view.
        GoToDefinitionInAnotherView,
        /// Opens the type definition of the symbol in another view.
        GoToTypeDefinitionInAnotherView,
    ]
);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseGesture {
    /// A click of the left mouse button.
    Click,
    /// Moving the mouse with the left button held.
    Drag,
    /// Moving the mouse with the middle button held.
    MiddleDrag,
    /// Turning the scroll wheel, or scrolling on a touchpad.
    Scroll,
}

impl MouseGesture {
    pub const ALL: [Self; 4] = [Self::Click, Self::Drag, Self::MiddleDrag, Self::Scroll];

    /// What stands for the gesture in the keymap, in place of a key.
    pub fn key(self) -> &'static str {
        match self {
            Self::Click => "click",
            Self::Drag => "drag",
            Self::MiddleDrag => "middledrag",
            Self::Scroll => "scroll",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|gesture| gesture.key() == key)
    }

    /// Whether the gesture always does the same without modifiers, so that it can't be bound.
    pub fn needs_modifiers(self) -> bool {
        matches!(self, Self::Click | Self::Drag)
    }

    /// The gestures that an action can be bound to. There are none if it isn't one for the mouse.
    pub fn for_action(name: &str) -> &'static [Self] {
        if name == PanCanvas::name_for_type() {
            &[Self::Drag, Self::MiddleDrag, Self::Scroll]
        } else if name == ZoomCanvas::name_for_type() {
            &[Self::Scroll]
        } else if [
            AddSelection::name_for_type(),
            SelectColumns::name_for_type(),
            ExtendColumns::name_for_type(),
        ]
        .contains(&name)
        {
            &[Self::Drag]
        } else if [
            AddCursor::name_for_type(),
            GoToDefinition::name_for_type(),
            GoToTypeDefinition::name_for_type(),
            GoToDefinitionInAnotherView::name_for_type(),
            GoToTypeDefinitionInAnotherView::name_for_type(),
        ]
        .contains(&name)
        {
            &[Self::Click]
        } else {
            &[]
        }
    }

    pub fn keystroke(self, modifiers: Modifiers) -> Keystroke {
        Keystroke {
            modifiers: Modifiers {
                function: false,
                ..modifiers
            },
            key: self.key().into(),
            key_char: None,
        }
    }

    /// The action that the keymap has for the gesture.
    pub fn action(
        self,
        modifiers: Modifiers,
        context: KeyContext,
        cx: &App,
    ) -> Option<Box<dyn Action>> {
        let keystroke = self.keystroke(modifiers);
        if self.needs_modifiers() && !keystroke.modifiers.modified() {
            return None;
        }
        let mut workspace_context = KeyContext::new_with_defaults(cx.platform_info().os);
        workspace_context.add("Workspace");
        let (bindings, _) = cx
            .key_bindings()
            .borrow()
            .bindings_for_input(&[keystroke], &[workspace_context, context]);
        bindings
            .first()
            .map(|binding| binding.action().boxed_clone())
    }
}

/// Binds the gestures as in the default keymap.
#[cfg(any(test, feature = "test-support"))]
pub fn bind_default_gestures(cx: &mut App) {
    let bindings =
        settings::KeymapFile::load_asset_allow_partial_failure(settings::DEFAULT_KEYMAP_PATH, cx)
            .expect("the default keymap can be loaded")
            .into_iter()
            .filter(|binding| !MouseGesture::for_action(binding.action().name()).is_empty())
            .collect::<Vec<_>>();
    cx.bind_keys(bindings);
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{KeyBinding, TestAppContext};

    fn action_name(
        gesture: MouseGesture,
        modifiers: Modifiers,
        context: &str,
        cx: &mut TestAppContext,
    ) -> Option<&'static str> {
        let context = KeyContext::parse(context).unwrap();
        cx.update(|cx| Some(gesture.action(modifiers, context, cx)?.name()))
    }

    #[gpui::test]
    fn test_default_gestures(cx: &mut TestAppContext) {
        crate::tests::init_test(cx);
        cx.update(|cx| {
            for binding in cx.key_bindings().borrow().bindings() {
                let gesture = MouseGesture::from_key(binding.keystrokes()[0].key()).unwrap();
                let action = binding.action().name();
                assert!(
                    MouseGesture::for_action(action).contains(&gesture),
                    "{action} can't be bound to {gesture:?}"
                );
            }
        });

        let secondary = cx.update(|cx| Modifiers::secondary_key(cx));
        for (gesture, modifiers, context, action) in [
            (
                MouseGesture::Drag,
                Modifiers::alt(),
                "Canvas",
                Some("mouse::PanCanvas"),
            ),
            (
                MouseGesture::MiddleDrag,
                Modifiers::none(),
                "Canvas",
                Some("mouse::PanCanvas"),
            ),
            (
                MouseGesture::Scroll,
                Modifiers::alt(),
                "Canvas",
                Some("mouse::PanCanvas"),
            ),
            (
                MouseGesture::Scroll,
                secondary,
                "Canvas",
                Some("mouse::ZoomCanvas"),
            ),
            (MouseGesture::Scroll, Modifiers::none(), "Canvas", None),
            (
                MouseGesture::Click,
                secondary,
                "Editor",
                Some("mouse::AddCursor"),
            ),
            (
                MouseGesture::Drag,
                secondary,
                "Editor",
                Some("mouse::AddSelection"),
            ),
            (
                MouseGesture::Click,
                Modifiers::alt(),
                "Editor",
                Some("mouse::GoToDefinition"),
            ),
            (MouseGesture::Drag, Modifiers::alt(), "Editor", None),
        ] {
            assert_eq!(
                action_name(gesture, modifiers, context, cx),
                action,
                "{gesture:?} with {modifiers:?}"
            );
        }
    }

    #[gpui::test]
    fn test_changing_gestures(cx: &mut TestAppContext) {
        crate::tests::init_test(cx);
        cx.update(|cx| {
            cx.bind_keys([
                KeyBinding::new("alt-drag", gpui::NoAction {}, Some("Canvas")),
                KeyBinding::new("shift-drag", PanCanvas, Some("Canvas")),
                KeyBinding::new("drag", PanCanvas, Some("Canvas")),
            ]);
        });
        let drag = |modifiers, cx: &mut _| action_name(MouseGesture::Drag, modifiers, "Canvas", cx);
        assert_eq!(drag(Modifiers::alt(), cx), None);
        assert_eq!(drag(Modifiers::shift(), cx), Some("mouse::PanCanvas"));
        let with_function_key = Modifiers {
            function: true,
            ..Modifiers::shift()
        };
        assert_eq!(drag(with_function_key, cx), Some("mouse::PanCanvas"));
        // Dragging selects text and moves windows.
        assert_eq!(drag(Modifiers::none(), cx), None);
    }
}
