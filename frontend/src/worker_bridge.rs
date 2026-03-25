use shared::{WorkerRequest, WorkerResponse};
use wasm_bindgen::prelude::*;
use web_sys::Worker;

pub struct WorkerBridge {
    worker: Worker,
}

impl WorkerBridge {
    pub fn new(on_message: impl Fn(WorkerResponse) + 'static) -> Self {
        let opts = web_sys::WorkerOptions::new();
        opts.set_type(web_sys::WorkerType::Module);
        let worker = Worker::new_with_options("./static/worker_bootstrap.js", &opts)
            .expect("Failed to create worker");

        let cb = Closure::wrap(Box::new(move |e: web_sys::MessageEvent| {
            if let Some(data) = e.data().as_string() {
                if let Ok(resp) = serde_json::from_str::<WorkerResponse>(&data) {
                    on_message(resp);
                }
            }
        }) as Box<dyn FnMut(web_sys::MessageEvent)>);

        worker.set_onmessage(Some(cb.as_ref().unchecked_ref()));
        cb.forget();

        Self { worker }
    }

    pub fn send(&self, req: WorkerRequest) {
        let json = serde_json::to_string(&req).unwrap();
        self.worker
            .post_message(&JsValue::from_str(&json))
            .unwrap();
    }
}
