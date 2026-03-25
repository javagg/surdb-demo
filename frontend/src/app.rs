use std::cell::{Cell, RefCell};
use std::rc::Rc;

use eframe::egui;
use shared::{Person, WorkerRequest, WorkerResponse};

use crate::worker_bridge::WorkerBridge;

pub struct MyApp {
    worker: WorkerBridge,
    persons: Rc<RefCell<Vec<Person>>>,
    needs_refresh: Rc<Cell<bool>>,
    input_name: String,
    input_age: String,
    status: Rc<RefCell<String>>,
}

impl MyApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let persons: Rc<RefCell<Vec<Person>>> = Rc::default();
        let needs_refresh = Rc::new(Cell::new(false));
        let status = Rc::new(RefCell::new("Connecting to worker...".into()));

        let p = persons.clone();
        let nr = needs_refresh.clone();
        let s = status.clone();
        let ctx = cc.egui_ctx.clone();

        let worker = WorkerBridge::new(move |resp| {
            match resp {
                WorkerResponse::Ready => {
                    *s.borrow_mut() = "Worker ready".into();
                    nr.set(true);
                }
                WorkerResponse::PersonList { persons } => {
                    *p.borrow_mut() = persons;
                    *s.borrow_mut() = "OK".into();
                }
                WorkerResponse::Success => {
                    nr.set(true);
                }
                WorkerResponse::Error { message } => {
                    *s.borrow_mut() = format!("Error: {message}");
                }
            }
            ctx.request_repaint();
        });

        Self {
            worker,
            persons,
            needs_refresh,
            input_name: String::new(),
            input_age: "25".into(),
            status,
        }
    }
}

impl eframe::App for MyApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.needs_refresh.get() {
            self.needs_refresh.set(false);
            self.worker.send(WorkerRequest::ListPersons);
        }

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("SurrealDB WASM Demo");
            ui.label(format!("Status: {}", self.status.borrow()));
            ui.separator();

            // Input area
            ui.horizontal(|ui| {
                ui.label("Name:");
                ui.text_edit_singleline(&mut self.input_name);
                ui.label("Age:");
                ui.text_edit_singleline(&mut self.input_age);
                if ui.button("Add").clicked() {
                    if let Ok(age) = self.input_age.parse::<u32>() {
                        let name = self.input_name.trim().to_string();
                        if !name.is_empty() {
                            self.worker
                                .send(WorkerRequest::CreatePerson { name, age });
                            self.input_name.clear();
                        }
                    }
                }
            });

            ui.separator();
            ui.heading("Records");

            let persons = self.persons.borrow().clone();
            if persons.is_empty() {
                ui.label("No records yet. Add a person above.");
            }

            let mut to_delete = None;
            for person in &persons {
                ui.horizontal(|ui| {
                    ui.monospace(&person.id);
                    ui.label(format!("{}, age {}", person.name, person.age));
                    if ui.button("Delete").clicked() {
                        to_delete = Some(person.id.clone());
                    }
                });
            }

            if let Some(id) = to_delete {
                self.worker.send(WorkerRequest::DeletePerson { id });
            }
        });
    }
}
