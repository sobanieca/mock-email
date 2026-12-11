//! The ports the server listens on, set once at start.

use std::sync::OnceLock;

pub struct Context {
    pub smtp_port: u16,
    pub web_port: u16,
}

static CONTEXT: OnceLock<Context> = OnceLock::new();

pub fn init(context: Context) {
    let _ = CONTEXT.set(context);
}

pub fn get() -> &'static Context {
    CONTEXT.get().expect("context::init was not called")
}
