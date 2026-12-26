use gpui::{Action, IntoElement, ParentElement, RenderOnce};
use ui::prelude::*;

/// Shown above a native thread while no language model provider is usable.
#[derive(IntoElement, RegisterComponent)]
pub struct ProviderOnboardingCard;

impl RenderOnce for ProviderOnboardingCard {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.theme().colors();

        div().p_2p5().bg(colors.editor_background).child(
            v_flex()
                .min_w_0()
                .px_4()
                .py_3()
                .gap_2()
                .rounded_lg()
                .elevation_2(cx)
                .bg(colors.panel_background)
                .child(Headline::new("Connect a Model").size(HeadlineSize::Small))
                .child(
                    Label::new(
                        "The CodeCraft agent needs a language model. Add an API key, sign in to a \
                         provider, or run a model locally.",
                    )
                    .color(Color::Muted),
                )
                .child(
                    Button::new("configure-providers", "Configure Providers")
                        .full_width()
                        .style(ButtonStyle::Outlined)
                        .on_click(|_, window, cx| {
                            window.dispatch_action(
                                codecraft_actions::agent::OpenSettings.boxed_clone(),
                                cx,
                            );
                        }),
                ),
        )
    }
}

impl Component for ProviderOnboardingCard {
    fn scope() -> ComponentScope {
        ComponentScope::Onboarding
    }

    fn name() -> &'static str {
        "Provider Onboarding Card"
    }

    fn description() -> &'static str {
        "Points to the provider settings when no language model provider is configured yet."
    }

    fn preview(_window: &mut Window, _cx: &mut App) -> AnyElement {
        div()
            .w(px(400.))
            .child(ProviderOnboardingCard)
            .into_any_element()
    }
}
