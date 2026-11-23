use crate::{Error, Result};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    sync::{Arc, RwLock},
};

pub type Terminated = Arc<dyn Fn() -> Result<()> + Send + Sync>;

#[derive(Default)]
pub struct Lifecycle(RwLock<Vec<Terminated>>);

impl Lifecycle {
    pub fn on_terminated(&self, listener: Terminated) -> Result<()> {
        self.0
            .write()
            .map_err(|_| Error::Backend("lifecycle lock poisoned".into()))?
            .push(listener);
        Ok(())
    }

    pub fn terminate(&self) -> Result<()> {
        let listeners = self
            .0
            .read()
            .map_err(|_| Error::Backend("lifecycle lock poisoned".into()))?
            .clone();
        for listener in listeners {
            listener()?;
        }
        Ok(())
    }
}

#[derive(Default)]
pub struct About(RwLock<BTreeMap<String, Value>>);

impl About {
    pub fn add(&self, section: &str, values: Value) -> Result<()> {
        self.0
            .write()
            .map_err(|_| Error::Backend("diagnostics lock poisoned".into()))?
            .insert(section.into(), values);
        Ok(())
    }

    pub fn sections(&self) -> Result<BTreeMap<String, Value>> {
        Ok(self
            .0
            .read()
            .map_err(|_| Error::Backend("diagnostics lock poisoned".into()))?
            .clone())
    }
}
