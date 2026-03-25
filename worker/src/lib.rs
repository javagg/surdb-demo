use std::cell::RefCell;

use shared::{Person, WorkerRequest, WorkerResponse};
use surrealdb::engine::local::{Db, IndxDb};
use surrealdb::types::{RecordId, RecordIdKey, SurrealValue};
use surrealdb::Surreal;
use wasm_bindgen::prelude::*;
use web_sys::DedicatedWorkerGlobalScope;

thread_local! {
    static DB: RefCell<Option<Surreal<Db>>> = RefCell::new(None);
}

fn record_id_string(id: &RecordId) -> String {
    let key = match &id.key {
        RecordIdKey::String(s) => s.clone(),
        RecordIdKey::Number(n) => n.to_string(),
        other => format!("{:?}", other),
    };
    format!("{}:{}", id.table, key)
}

fn global() -> DedicatedWorkerGlobalScope {
    js_sys::global().unchecked_into()
}

fn post(resp: &WorkerResponse) {
    let json = serde_json::to_string(resp).unwrap();
    global()
        .post_message(&JsValue::from_str(&json))
        .unwrap();
}

fn db() -> Surreal<Db> {
    DB.with(|d| d.borrow().as_ref().expect("DB not initialized").clone())
}

#[derive(Debug, SurrealValue)]
struct NewPerson {
    name: String,
    age: i64,
}

#[derive(Debug, SurrealValue)]
struct PersonRecord {
    id: RecordId,
    name: String,
    age: i64,
}

async fn handle(req: WorkerRequest) -> WorkerResponse {
    let db = db();
    match req {
        WorkerRequest::CreatePerson { name, age } => {
            let input = NewPerson {
                name,
                age: age as i64,
            };
            let res: Result<Option<PersonRecord>, _> =
                db.create("person").content(input).await;
            match res {
                Ok(_) => WorkerResponse::Success,
                Err(e) => WorkerResponse::Error {
                    message: e.to_string(),
                },
            }
        }
        WorkerRequest::ListPersons => {
            let res: Result<Vec<PersonRecord>, _> = db.select("person").await;
            match res {
                Ok(records) => WorkerResponse::PersonList {
                    persons: records
                        .into_iter()
                        .map(|r| Person {
                            id: record_id_string(&r.id),
                            name: r.name,
                            age: r.age as u32,
                        })
                        .collect(),
                },
                Err(e) => WorkerResponse::Error {
                    message: e.to_string(),
                },
            }
        }
        WorkerRequest::DeletePerson { id } => {
            let key = id.strip_prefix("person:").unwrap_or(&id);
            let record_id = RecordId::new("person", key);
            let res: Result<Option<PersonRecord>, _> = db.delete(&record_id).await;
            match res {
                Ok(_) => WorkerResponse::Success,
                Err(e) => WorkerResponse::Error {
                    message: e.to_string(),
                },
            }
        }
    }
}

#[wasm_bindgen(start)]
pub fn start() {
    wasm_bindgen_futures::spawn_local(async {
        let db = match Surreal::new::<IndxDb>("surdb_demo_worker").await {
            Ok(db) => db,
            Err(err) => {
                post(&WorkerResponse::Error {
                    message: format!("Failed to init SurrealDB: {err}"),
                });
                return;
            }
        };

        if let Err(err) = db.use_ns("demo").use_db("demo").await {
            post(&WorkerResponse::Error {
                message: format!("Failed to set namespace/database: {err}"),
            });
            return;
        }

        DB.with(|d| *d.borrow_mut() = Some(db));

        let cb = Closure::wrap(Box::new(|e: web_sys::MessageEvent| {
            let data = e.data().as_string().unwrap_or_default();
            wasm_bindgen_futures::spawn_local(async move {
                match serde_json::from_str::<WorkerRequest>(&data) {
                    Ok(req) => post(&handle(req).await),
                    Err(e) => post(&WorkerResponse::Error {
                        message: format!("Parse error: {e}"),
                    }),
                }
            });
        }) as Box<dyn FnMut(web_sys::MessageEvent)>);

        global().set_onmessage(Some(cb.as_ref().unchecked_ref()));
        cb.forget();

        post(&WorkerResponse::Ready);
    });
}
