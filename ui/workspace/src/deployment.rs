//! The config of the deployment bviz runs in, which governs what every window
//! fetches.

use bviz_links::config::Config;
use gpui::{App, Global};

struct Deployment(Config);

impl Global for Deployment {}

pub fn set_deployment_config(config: Config, cx: &mut App) {
    cx.set_global(Deployment(config));
}

/// The deployment's config, which trusts no origin until one is set.
pub fn deployment_config(cx: &App) -> Config {
    (cx.try_global::<Deployment>()).map_or_else(Config::default, |deployment| deployment.0.clone())
}
