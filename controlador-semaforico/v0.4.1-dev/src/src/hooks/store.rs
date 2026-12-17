//! Árvore de objetos do controlador (a configuração que persiste) e a sua gravação em disco.
//!
//! Cada documento é guardado pela rota canônica em que o firmware o expõe (`/Cabinet`, `/Clock/Config`,
//! `/VirtualControllers/1/TrafficPlans`, ...). Rotas filhas de objeto (`/Cabinet/Config`, `/VirtualControllers/1/State`)
//! e itens de lista (`/VirtualControllers/1/TrafficPlans/3`) são lidos e escritos dentro do documento pai.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

/// Documentos do controlador, por rota.
#[derive(Debug, Clone, Default)]
pub struct Tree {
    docs: BTreeMap<String, Value>,
}

/// Onde uma rota cai na árvore.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Slot {
    /// O documento inteiro.
    Doc(String),
    /// Um campo (caminho de chaves) dentro de um documento objeto.
    Field(String, Vec<String>),
    /// O item de `Id` dado dentro de um documento lista (ou de uma lista dentro dele).
    Item(String, Vec<String>, i64),
}

impl Tree {
    pub fn new(docs: BTreeMap<String, Value>) -> Self {
        Self { docs }
    }

    pub fn docs(&self) -> &BTreeMap<String, Value> {
        &self.docs
    }

    pub fn get_doc(&self, route: &str) -> Option<&Value> {
        self.docs.get(route)
    }

    pub fn doc_mut(&mut self, route: &str) -> Option<&mut Value> {
        self.docs.get_mut(route)
    }

    pub fn set_doc(&mut self, route: &str, value: Value) {
        self.docs.insert(route.to_owned(), value);
    }

    /// Acha o documento que atende `route`: ele mesmo, ou o ancestral mais próximo e o resto do caminho.
    pub fn locate(&self, route: &str) -> Option<Slot> {
        if self.docs.contains_key(route) {
            return Some(Slot::Doc(route.to_owned()));
        }
        let parts: Vec<&str> = route.trim_start_matches('/').split('/').collect();
        for cut in (1..parts.len()).rev() {
            let parent = format!("/{}", parts[..cut].join("/"));
            let Some(doc) = self.docs.get(&parent) else {
                continue;
            };
            let rest: Vec<String> = parts[cut..].iter().map(|part| (*part).to_owned()).collect();
            // Lista: o último segmento numérico é o Id do item; os anteriores, chaves até a lista.
            if let Some((last, keys)) = rest.split_last()
                && let Ok(id) = last.parse::<i64>()
                && descend(doc, keys).is_some_and(Value::is_array)
            {
                return Some(Slot::Item(parent, keys.to_vec(), id));
            }
            if descend(doc, &rest).is_some() {
                return Some(Slot::Field(parent, rest));
            }
            return None;
        }
        None
    }

    /// Valor de uma posição.
    pub fn read(&self, slot: &Slot) -> Option<Value> {
        match slot {
            Slot::Doc(route) => self.docs.get(route).cloned(),
            Slot::Field(route, keys) => descend(self.docs.get(route)?, keys).cloned(),
            Slot::Item(route, keys, id) => find_item(descend(self.docs.get(route)?, keys)?, *id).cloned(),
        }
    }

    /// Referência mutável a uma posição.
    pub fn slot_mut(&mut self, slot: &Slot) -> Option<&mut Value> {
        match slot {
            Slot::Doc(route) => self.docs.get_mut(route),
            Slot::Field(route, keys) => descend_mut(self.docs.get_mut(route)?, keys),
            Slot::Item(route, keys, id) => {
                let list = descend_mut(self.docs.get_mut(route)?, keys)?.as_array_mut()?;
                list.iter_mut().find(|item| item_id(item) == Some(*id))
            }
        }
    }

    /// Grava todas as rotas num JSON (escrita atômica por renomeação).
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let object: Map<String, Value> = self.docs.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        let text = serde_json::to_string_pretty(&Value::Object(object)).map_err(std::io::Error::other)?;
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, text)?;
        std::fs::rename(tmp, path)
    }

    /// Lê o que [`Tree::save`] gravou; `None` se não houver arquivo legível.
    pub fn load(path: &Path) -> Option<BTreeMap<String, Value>> {
        let text = std::fs::read_to_string(path).ok()?;
        let Value::Object(object) = serde_json::from_str(&text).ok()? else {
            return None;
        };
        Some(object.into_iter().collect())
    }
}

/// Arquivo de estado de uma serial dentro de `--state-dir`.
pub fn state_file(dir: &Path, serial: &str) -> PathBuf {
    let safe: String = serial.chars().filter(char::is_ascii_alphanumeric).collect();
    dir.join(format!("controller-{safe}.json"))
}

/// Identificador de um item de lista: `Id`, ou `VirtualControllerId` nas demandas especiais.
pub fn item_id(item: &Value) -> Option<i64> {
    item.get("Id")
        .or_else(|| item.get("VirtualControllerId"))
        .and_then(Value::as_i64)
}

fn find_item(list: &Value, id: i64) -> Option<&Value> {
    list.as_array()?.iter().find(|item| item_id(item) == Some(id))
}

/// Desce por chaves de objeto; numa lista, o segmento é o identificador do item.
pub fn descend<'a>(mut value: &'a Value, keys: &[String]) -> Option<&'a Value> {
    for key in keys {
        value = match value {
            Value::Object(map) => map.get(key)?,
            Value::Array(list) => {
                let id = key.parse::<i64>().ok()?;
                list.iter().find(|item| item_id(item) == Some(id))?
            }
            _ => return None,
        };
    }
    Some(value)
}

fn descend_mut<'a>(mut value: &'a mut Value, keys: &[String]) -> Option<&'a mut Value> {
    for key in keys {
        value = match value {
            Value::Object(map) => map.get_mut(key)?,
            Value::Array(list) => {
                let id = key.parse::<i64>().ok()?;
                list.iter_mut().find(|item| item_id(item) == Some(id))?
            }
            _ => return None,
        };
    }
    Some(value)
}

/// Aplica um PUT do firmware: num objeto, cada campo dado substitui o atual (recursivamente em sub-objetos) e os
/// campos desconhecidos são ignorados; numa lista de itens com `Id`, cada item dado é aplicado ao de mesmo `Id`; nos
/// demais casos, o valor é trocado se o tipo bate. Devolve `false` se nada do corpo cabia no destino.
pub fn apply_put(target: &mut Value, patch: &Value) -> bool {
    match (target, patch) {
        (Value::Object(current), Value::Object(changes)) => {
            let mut touched = false;
            for (key, value) in changes {
                if let Some(slot) = current.get_mut(key) {
                    touched |= apply_put(slot, value);
                }
            }
            touched
        }
        (Value::Array(current), Value::Array(changes))
            if !changes.is_empty()
                && changes.iter().all(|item| item_id(item).is_some())
                && current.iter().all(|item| item_id(item).is_some()) =>
        {
            let mut touched = false;
            for change in changes {
                if let Some(slot) = current.iter_mut().find(|item| item_id(item) == item_id(change)) {
                    touched |= apply_put(slot, change);
                }
            }
            touched
        }
        (slot, value) if same_kind(slot, value) => {
            *slot = value.clone();
            true
        }
        _ => false,
    }
}

fn same_kind(a: &Value, b: &Value) -> bool {
    matches!(
        (a, b),
        (Value::Bool(_), Value::Bool(_))
            | (Value::Number(_), Value::Number(_))
            | (Value::String(_), Value::String(_))
            | (Value::Array(_), Value::Array(_))
            | (Value::Null, _)
    )
}

/// Próximo `Id` livre de uma lista (o menor a partir de 1).
pub fn next_id(list: &[Value]) -> i64 {
    (1..)
        .find(|id| !list.iter().any(|item| item_id(item) == Some(*id)))
        .unwrap_or(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn tree() -> Tree {
        let mut docs = BTreeMap::new();
        docs.insert(
            "/Cabinet".to_owned(),
            json!({"Config": {"InternalLights": 0}, "State": {"DoorIsOpen": false}}),
        );
        docs.insert(
            "/VirtualControllers/1/TrafficPlans".to_owned(),
            json!([{"Id": 1}, {"Id": 3}]),
        );
        Tree::new(docs)
    }

    #[test]
    fn locates_children_and_items() {
        let tree = tree();
        assert_eq!(tree.locate("/Cabinet"), Some(Slot::Doc("/Cabinet".to_owned())));
        assert_eq!(
            tree.locate("/Cabinet/Config"),
            Some(Slot::Field("/Cabinet".to_owned(), vec!["Config".to_owned()]))
        );
        let item = tree.locate("/VirtualControllers/1/TrafficPlans/3").unwrap();
        assert_eq!(tree.read(&item), Some(json!({"Id": 3})));
        assert_eq!(tree.locate("/Cabinet/Nope"), None);
        assert_eq!(tree.locate("/Nope"), None);
    }

    #[test]
    fn put_merges_known_fields() {
        let mut value = json!({"Config": {"ForceSafeMode": true}, "State": {"Mode": 0}});
        assert!(apply_put(
            &mut value,
            &json!({"Config": {"ForceSafeMode": false}, "Extra": 1})
        ));
        assert_eq!(value["Config"]["ForceSafeMode"], json!(false));
        assert!(value.get("Extra").is_none());
        assert!(!apply_put(&mut value, &json!({"Config": {"ForceSafeMode": "x"}})));
    }
}
