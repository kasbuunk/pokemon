//! pksave-app: the Pokémon SRM Editor GUI (egui/eframe) over the
//! `pksave` save-editing library.
//!
//! One codebase, two targets: a native desktop binary and a
//! `wasm32-unknown-unknown` build bootstrapped by trunk (see `index.html`
//! and `Trunk.toml` at the crate root).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod doc;
mod editor;
mod error;
mod gen1;
mod gen2;
mod history;
mod io;
mod screens;
#[cfg(not(target_arch = "wasm32"))]
mod sdcard;
mod storage;
mod theme;
mod widgets;

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    env_logger::init();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1100.0, 740.0])
            .with_min_inner_size([480.0, 480.0])
            .with_title("Pokémon SRM Editor"),
        ..Default::default()
    };
    // The app id stays "pksave" on purpose: it is invisible to users
    // (Wayland app_id / X11 WM_CLASS / persistence key) and changing it
    // would orphan existing window-state; the visible name is set via
    // .with_title above and update_window_title in app.rs.
    eframe::run_native(
        "pksave",
        options,
        Box::new(|cc| Ok(Box::new(app::App::with_settings(cc.storage)))),
    )
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use eframe::wasm_bindgen::JsCast as _;

    console_error_panic_hook::set_once();
    eframe::WebLogger::init(log::LevelFilter::Warn).ok();
    register_beforeunload_guard();

    let web_options = eframe::WebOptions::default();
    wasm_bindgen_futures::spawn_local(async {
        let document = web_sys::window()
            .and_then(|w| w.document())
            .expect("no document");
        let canvas = document
            .get_element_by_id("pksave_canvas")
            .expect("index.html must have a canvas with id pksave_canvas")
            .dyn_into::<web_sys::HtmlCanvasElement>()
            .expect("pksave_canvas is not a canvas element");

        let start_result = eframe::WebRunner::new()
            .start(
                canvas,
                web_options,
                Box::new(|cc| Ok(Box::new(app::App::with_settings(cc.storage)))),
            )
            .await;

        if let Err(e) = start_result {
            log::error!("failed to start eframe: {e:?}");
        }
    });
}

/// Register a `beforeunload` listener once; it consults the dirty flag
/// kept in sync by [`app::publish_dirty`] and asks the browser to warn
/// before the tab closes while there are unsaved changes.
#[cfg(target_arch = "wasm32")]
fn register_beforeunload_guard() {
    use eframe::wasm_bindgen::closure::Closure;
    use eframe::wasm_bindgen::JsCast as _;

    let closure = Closure::<dyn FnMut(web_sys::BeforeUnloadEvent)>::new(
        |event: web_sys::BeforeUnloadEvent| {
            if app::is_dirty_published() {
                event.prevent_default();
                // Legacy API still required by some browsers to show the prompt.
                event.set_return_value("You have unsaved changes.");
            }
        },
    );
    if let Some(window) = web_sys::window() {
        let _ = window
            .add_event_listener_with_callback("beforeunload", closure.as_ref().unchecked_ref());
    }
    closure.forget();
}
