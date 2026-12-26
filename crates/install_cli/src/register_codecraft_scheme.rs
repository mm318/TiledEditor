use client::CODECRAFT_URL_SCHEME;
use gpui::{AsyncApp, actions};

actions!(
    cli,
    [
        /// Registers the codecraft:// URL scheme handler.
        RegisterCodecraftScheme
    ]
);

pub async fn register_codecraft_scheme(cx: &AsyncApp) -> anyhow::Result<()> {
    cx.update(|cx| cx.register_url_scheme(CODECRAFT_URL_SCHEME))
        .await
}
