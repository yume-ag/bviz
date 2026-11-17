//! bviz in the browser, where there is no command line to name documents: the
//! window opens empty, and tells the page once it stands.

use bviz_ui_workspace::Workspace;
use gpui::{App, WeakEntity, Window};

pub fn main() {
    bviz_alloc::start_on_main_thread();
    bviz_ui_web::report_crashes();
    bviz_switches::set_from_fragment(&bviz_ui_web::fragment());
    bviz_ui_web::when_threads_start(|| {
        crate::open_window(|workspace, window, cx| {
            bviz_ui_web::ready();
            configure(workspace, window, cx);
        })
    });
}

/// Fetches the deployment's config, telling in `workspace` why one served
/// cannot be used, which leaves every origin untrusted.
fn configure(workspace: WeakEntity<Workspace>, window: &mut Window, cx: &mut App) {
    window
        .spawn(cx, async move |cx| {
            let loaded = bviz_ui_web::deployment_config().await;
            (workspace.update_in(cx, |workspace, _, cx| {
                let config = match loaded {
                    Ok(config) => config,
                    Err(error) => {
                        let told = format!(
                            "bviz-config.json cannot be used, so bviz trusts no other site: {error}"
                        );
                        workspace.tell(told, cx);
                        Default::default()
                    }
                };
                bviz_ui_workspace::set_deployment_config(config, cx);
            }))
            .ok();
        })
        .detach();
}
