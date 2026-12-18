//! Documentos do dispositivo por caminho canônico.
//!
//! Uma linha de base imutável (`Arc<Baseline>`) é lida uma vez e compartilhada por todas as instâncias, já com os bytes
//! serializados em cache. Cada instância guarda só o que mudou (`Overlay`, cópia na escrita): ler um caminho que ela
//! nunca escreveu serve a linha de base. Com 2000 instâncias, o custo de uma instância intocada é um `HashMap` vazio.

use std::collections::HashMap;
use std::sync::Arc;

use serde_json::{Map, Value};

/// Um documento e os bytes que o dispositivo põe no fio para ele.
#[derive(Debug, PartialEq)]
pub struct Doc {
    pub value: Value,
    pub wire: Box<[u8]>,
}

impl Doc {
    pub fn new(value: Value) -> Arc<Self> {
        let wire = serde_json::to_vec(&value).unwrap_or_default().into_boxed_slice();
        Arc::new(Self { value, wire })
    }
}

/// Os documentos iniciais, compartilhados.
#[derive(Debug)]
pub struct Baseline {
    docs: HashMap<String, Arc<Doc>>,
}

impl Baseline {
    /// Lê o JSON `{caminho: documento}`.
    pub fn parse(text: &str) -> Result<Self, String> {
        let value: Value = serde_json::from_str(text).map_err(|err| format!("baseline: {err}"))?;
        let Value::Object(map) = value else {
            return Err("baseline: expected an object of documents".to_owned());
        };
        Ok(Self {
            docs: map.into_iter().map(|(path, doc)| (path, Doc::new(doc))).collect(),
        })
    }

    pub fn get(&self, path: &str) -> Option<&Arc<Doc>> {
        self.docs.get(path)
    }

    /// Troca um documento antes de compartilhar a linha de base (preenchimento em tempo de execução).
    pub fn set(&mut self, path: &str, value: Value) {
        self.docs.insert(path.to_owned(), Doc::new(value));
    }
}

/// O que uma instância mudou: `None` marca um documento apagado.
#[derive(Debug, Default)]
pub struct Overlay {
    changed: HashMap<Box<str>, Option<Arc<Doc>>>,
    /// Conta as escritas (marca de estado sujo para `--state-dir`).
    generation: u64,
}

impl Overlay {
    pub fn get<'a>(&'a self, base: &'a Baseline, path: &str) -> Option<&'a Arc<Doc>> {
        match self.changed.get(path) {
            Some(changed) => changed.as_ref(),
            None => base.get(path),
        }
    }

    pub fn put(&mut self, path: &str, value: Value) {
        self.changed.insert(path.into(), Some(Doc::new(value)));
        self.generation += 1;
    }

    pub fn delete(&mut self, path: &str) {
        self.changed.insert(path.into(), None);
        self.generation += 1;
    }

    /// Quantas escritas a instância já fez.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Os documentos próprios, por caminho (`None` = apagado), em ordem de caminho.
    pub fn entries(&self) -> Vec<(&str, Option<&Value>)> {
        let mut list: Vec<(&str, Option<&Value>)> = self
            .changed
            .iter()
            .map(|(path, doc)| (&**path, doc.as_ref().map(|d| &d.value)))
            .collect();
        list.sort_by_key(|(path, _)| *path);
        list
    }

    /// Quantos documentos esta instância tem próprios (para medir).
    pub fn len(&self) -> usize {
        self.changed.len()
    }

    pub fn is_empty(&self) -> bool {
        self.changed.is_empty()
    }
}

/// Largura em bytes de um campo de texto de tamanho fixo, pelo nome da chave e da chave pai. `Some(0)` é um campo sem
/// largura que, vazio, sai como `" "`.
pub fn text_width(users: bool, parent: Option<&str>, key: &str) -> Option<usize> {
    match (parent, key) {
        (_, "Description") if users => Some(20),
        (_, "Description") => Some(40),
        (_, "Username" | "Password") => Some(12),
        (_, "Model") => Some(20),
        (_, "HardwareVersion" | "FirmwareVersion") => Some(10),
        (_, "DevelopVersion") => Some(5),
        (Some("Static"), "Address" | "Mask" | "Gateway" | "DNS") => Some(16),
        (Some("VirtualSlotConfig"), "IP") => Some(16),
        (Some("ClientConn"), "Hostname") => Some(0),
        _ => None,
    }
}

/// Completa `text` com espaços até `width` bytes (corta no limite de caractere se passar). Vazio sai como `" "`.
pub fn pad(text: &str, width: usize) -> String {
    if text.is_empty() {
        return " ".to_owned();
    }
    let mut end = text.len();
    if width > 0 && end > width {
        end = width;
        while !text.is_char_boundary(end) {
            end -= 1;
        }
    }
    let mut out = String::with_capacity(width.max(end));
    out.push_str(&text[..end]);
    while out.len() < width {
        out.push(' ');
    }
    out
}

/// Escreve `body` no formato de `template`, como o dispositivo faz num PUT: o registro inteiro é trocado, a ordem e o
/// conjunto de chaves são os do modelo, campo ausente ou de tipo errado vira zero (o dispositivo deixa lixo de memória;
/// aqui sai zero), listas têm o tamanho do modelo e textos de largura fixa são completados com espaços.
pub fn conform(template: &Value, body: Option<&Value>, users: bool) -> Value {
    conform_in(template, body, users, None, None)
}

fn conform_in(template: &Value, body: Option<&Value>, users: bool, parent: Option<&str>, key: Option<&str>) -> Value {
    match template {
        Value::Object(fields) => {
            let mut out = Map::with_capacity(fields.len());
            for (name, inner) in fields {
                let given = body.and_then(Value::as_object).and_then(|b| b.get(name));
                out.insert(name.clone(), conform_in(inner, given, users, key, Some(name)));
            }
            Value::Object(out)
        }
        Value::Array(items) => {
            let given = body.and_then(Value::as_array);
            Value::Array(
                items
                    .iter()
                    .enumerate()
                    .map(|(i, inner)| conform_in(inner, given.and_then(|g| g.get(i)), users, parent, key))
                    .collect(),
            )
        }
        Value::Bool(_) => Value::Bool(body.and_then(Value::as_bool).unwrap_or(false)),
        Value::Number(_) => {
            let n = body
                .and_then(|b| b.as_i64().or_else(|| b.as_f64().map(|f| f as i64)))
                .unwrap_or(0);
            Value::from(n)
        }
        Value::String(_) => {
            let text = body.and_then(Value::as_str).unwrap_or("");
            match key.and_then(|k| text_width(users, parent, k)) {
                Some(width) => Value::String(pad(text, width)),
                None => Value::String(text.to_owned()),
            }
        }
        Value::Null => body.cloned().unwrap_or(Value::Null),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn given_untouched_overlay_when_reading_then_baseline_is_served_and_shared() {
        let base = Baseline::parse(r#"{"/GPS":{"Latitude":1}}"#).unwrap();
        let overlay = Overlay::default();
        let doc = overlay.get(&base, "/GPS").unwrap();
        assert!(Arc::ptr_eq(doc, base.get("/GPS").unwrap()));
        assert_eq!(&*doc.wire, br#"{"Latitude":1}"#);
    }

    #[test]
    fn given_write_and_delete_when_reading_then_overlay_wins() {
        let base = Baseline::parse(r#"{"/A":{"x":1},"/B":{"y":2}}"#).unwrap();
        let mut overlay = Overlay::default();
        overlay.put("/A", json!({"x": 5}));
        overlay.delete("/B");
        assert_eq!(overlay.get(&base, "/A").unwrap().value, json!({"x": 5}));
        assert!(overlay.get(&base, "/B").is_none());
        assert_eq!(base.get("/A").unwrap().value, json!({"x": 1}));
    }

    #[test]
    fn given_key_order_when_serializing_then_template_order_is_kept() {
        let base = Baseline::parse(r#"{"/C":{"Enable":true,"Description":"x"}}"#).unwrap();
        assert_eq!(&*base.get("/C").unwrap().wire, br#"{"Enable":true,"Description":"x"}"#);
    }

    #[test]
    fn given_mistyped_field_when_conforming_then_whole_record_is_replaced() {
        // r2#62 / r1 seq 2833: {"Enable":"yes"} devolve 200 e grava Enable:false; a Description some (lixo no
        // dispositivo, espaço aqui).
        let template = json!({"Enable": true, "Description": "Controlador Virtual 1"});
        let out = conform(&template, Some(&json!({"Enable": "yes"})), false);
        assert_eq!(out, json!({"Enable": false, "Description": " "}));
    }

    #[test]
    fn given_short_description_when_conforming_then_padded_to_byte_width() {
        // BEHAVIOR.md §9: "Dois estágios" sai com 40 bytes (39 caracteres).
        let template = json!({"Id": 1, "Description": ""});
        let out = conform(
            &template,
            Some(&json!({"Id": 1, "Description": "Dois estágios"})),
            false,
        );
        let text = out["Description"].as_str().unwrap();
        assert_eq!(text.len(), 40);
        assert_eq!(text.chars().count(), 39);
    }

    #[test]
    fn given_user_record_when_conforming_then_user_widths_apply() {
        let template = json!({"Id": 1, "Description": "", "Username": "", "Password": "", "Permission": 1});
        let out = conform(
            &template,
            Some(&json!({"Id": 2, "Description": "op", "Username": "op", "Password": "p"})),
            true,
        );
        assert_eq!(out["Description"].as_str().unwrap().len(), 20);
        assert_eq!(out["Username"].as_str().unwrap().len(), 12);
        assert_eq!(out["Permission"], 0);
    }

    #[test]
    fn given_array_shorter_than_template_when_conforming_then_rest_is_zero() {
        let template = json!([[false, false, false], [false, false, false], [false, false, false]]);
        let out = conform(&template, Some(&json!([[true, true], [true, true]])), false);
        assert_eq!(
            out,
            json!([[true, true, false], [true, true, false], [false, false, false]])
        );
        // r1 seq 2832: um objeto no lugar da tabela também é aceito.
        let out = conform(&template, Some(&json!({"nope": 1})), false);
        assert_eq!(
            out,
            json!([[false, false, false], [false, false, false], [false, false, false]])
        );
    }

    #[test]
    fn given_long_text_when_padding_then_cut_at_char_boundary() {
        assert_eq!(pad("ação", 2), "a ");
        assert_eq!(pad("", 40), " ");
        assert_eq!(pad("abc", 0), "abc");
    }
}
