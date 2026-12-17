pub mod mods;
pub mod plugin;
pub mod vfs;

use std::collections::HashMap;
use std::rc::Rc;

#[derive(Clone, Debug, PartialEq, Default)]
pub enum Value {
    #[default]
    Nil,
    Bool(bool),
    Num(f64),
    Str(Rc<str>),
    List(Rc<Vec<Value>>),
    Vec3([f64; 3]),
}

impl Value {
    pub fn as_num(&self) -> Option<f64> {
        match self {
            Value::Num(n) => Some(*n),
            Value::Bool(b) => Some(f64::from(u8::from(*b))),
            _ => None,
        }
    }
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }
    pub fn truthy(&self) -> bool {
        !matches!(self, Value::Nil | Value::Bool(false))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ScriptError {
    pub file: String,
    pub line: u32,
    pub message: String,
}

pub trait ScriptHost {
    fn call(&mut self, name: &str, args: &[Value]) -> Result<Value, String>;
}

pub struct ScriptEngine {
    sources: HashMap<String, String>,
    errors: Vec<ScriptError>,
}

impl ScriptEngine {
    pub fn new() -> ScriptEngine {
        ScriptEngine { sources: HashMap::new(), errors: Vec::new() }
    }
    pub fn load(&mut self, name: &str, source: &str) -> Result<(), ScriptError> {
        self.sources.insert(name.to_string(), source.to_string());
        Ok(())
    }
    pub fn start(&mut self, name: &str, entry: &str, args: &[Value]) -> Option<u32> {
        let _ = (name, entry, args);
        None
    }
    pub fn fire_event(&mut self, event: &str, args: &[Value]) {
        let _ = (event, args);
    }
    pub fn update(&mut self, dt: f32, host: &mut dyn ScriptHost) {
        let _ = (dt, host);
    }
    pub fn is_running(&self, id: u32) -> bool {
        let _ = id;
        false
    }
    pub fn stop(&mut self, id: u32) {
        let _ = id;
    }
    pub fn take_errors(&mut self) -> Vec<ScriptError> {
        std::mem::take(&mut self.errors)
    }
}

impl Default for ScriptEngine {
    fn default() -> Self {
        ScriptEngine::new()
    }
}
