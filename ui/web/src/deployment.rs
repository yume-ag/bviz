//! The config of the deployment serving the page.

use bviz_links::config::{Config, ConfigError};
use js_sys::Uint8Array;
use std::time::Duration;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    AbortController, RequestCache, RequestCredentials, RequestInit, RequestMode, RequestRedirect,
    Response,
};

/// Where the config stands, beside the page.
const CONFIG: &str = "bviz-config.json";

/// How long bviz waits for the config, a small file from the server that has
/// just served the page, before it goes on as if none could be fetched.
const CONFIG_WAIT: Duration = Duration::from_secs(10);

/// The deployment's config, fetched afresh from the page's own origin alone.
pub async fn deployment_config() -> Result<Config, ConfigError> {
    let window = web_sys::window().ok_or_else(|| ConfigError::Unfetched("no window".into()))?;
    let controller = (AbortController::new())
        .map_err(|error| ConfigError::Unfetched(crate::js_message(error)))?;
    let expire = Closure::once_into_js({
        let controller = controller.clone();
        move || controller.abort()
    });
    // A timer the browser does not set leaves the fetch to wait for as long
    // as the browser does.
    (window.set_timeout_with_callback_and_timeout_and_arguments_0(
        expire.unchecked_ref(),
        CONFIG_WAIT.as_millis() as i32,
    ))
    .ok();
    let unfetched = |error| {
        ConfigError::Unfetched(if controller.signal().aborted() {
            format!("no answer within {} seconds", CONFIG_WAIT.as_secs())
        } else {
            crate::js_message(error)
        })
    };
    let init = RequestInit::new();
    init.set_signal(Some(&controller.signal()));
    init.set_mode(RequestMode::SameOrigin);
    init.set_credentials(RequestCredentials::SameOrigin);
    init.set_cache(RequestCache::NoCache);
    init.set_redirect(RequestRedirect::Error);
    let response: Response = JsFuture::from(window.fetch_with_str_and_init(CONFIG, &init))
        .await
        .map_err(unfetched)?
        .unchecked_into();
    let body = if response.ok() {
        let buffer = response.array_buffer().map_err(unfetched)?;
        Uint8Array::new(&JsFuture::from(buffer).await.map_err(unfetched)?).to_vec()
    } else {
        Vec::new()
    };
    Config::served(response.status(), &body)
}
