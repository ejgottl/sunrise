//! Starts the simulator inside a web page.

use eframe::web_sys;
use std::cell::RefCell;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Wake, Waker};
use wasm_bindgen::prelude::*;

/// Draws the simulator into a canvas. `on_ready` is called with nothing when it is running, or
/// with a message if it could not start.
#[wasm_bindgen]
pub fn start(canvas: web_sys::HtmlCanvasElement, on_ready: JsCallback) {
    run(async move {
        let started = eframe::WebRunner::new()
            .start(
                canvas,
                eframe::WebOptions::default(),
                Box::new(|cc| Ok(Box::new(crate::app::App::new(cc, Default::default())))),
            )
            .await;
        match started {
            Ok(()) => on_ready.call(&JsValue::UNDEFINED, &JsValue::UNDEFINED),
            Err(e) => on_ready.call(&JsValue::UNDEFINED, &JsValue::from_str(&format!("{e:?}"))),
        }
    });
}

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_name = Function, typescript_type = "(error?: string) => void")]
    pub type JsCallback;
    #[wasm_bindgen(method)]
    fn call(this: &JsCallback, this_arg: &JsValue, argument: &JsValue);

    #[wasm_bindgen(js_name = queueMicrotask)]
    fn queue_microtask(task: &JsValue);

    /// Sends the page an "error" event.
    #[wasm_bindgen(js_name = reportError)]
    fn report_error(error: &JsValue);
}

/// Tells the page when the browser takes the graphics device away, for example after a driver restart.
/// Nothing can be drawn after that.
pub fn tell_when_graphics_stop(device: &eframe::wgpu::Device) {
    device.set_device_lost_callback(|reason, message| {
        if reason != eframe::wgpu::DeviceLostReason::Destroyed {
            report_error(&JsValue::from_str(&format!("graphics lost: {message}")));
        }
    });
}

static STOPPED: AtomicBool = AtomicBool::new(false);

/// Called by the page once nothing can be drawn any more, so that the launch does not go on unseen.
#[wasm_bindgen]
pub fn stop() {
    STOPPED.store(true, Ordering::Relaxed);
}

pub fn stopped() -> bool {
    STOPPED.load(Ordering::Relaxed)
}

// Starting up is the only thing here that has to wait for the browser, so this runs one future
// instead of adding the `wasm-bindgen-futures` crate to the project.

type Task = Pin<Box<dyn Future<Output = ()>>>;

thread_local! {
    static TASK: RefCell<Option<Task>> = const { RefCell::new(None) };
}

struct PollAgain;

impl Wake for PollAgain {
    fn wake(self: Arc<Self>) {
        // Later rather than now, because this can be called while the task is being polled.
        queue_microtask(&Closure::once_into_js(poll));
    }
}

fn poll() {
    // Taken out while polling. A finished task is not put back.
    let Some(mut task) = TASK.take() else { return };
    let waker = Waker::from(Arc::new(PollAgain));
    if task
        .as_mut()
        .poll(&mut Context::from_waker(&waker))
        .is_pending()
    {
        TASK.set(Some(task));
    }
}

fn run(task: impl Future<Output = ()> + 'static) {
    TASK.set(Some(Box::pin(task)));
    poll();
}
