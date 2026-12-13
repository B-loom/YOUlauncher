//! Item models of resource packs made before 1.21.4 (YOUlauncher): an item model file
//! (`models/item/<id>.json`) whose `overrides` pick another model when the stack's
//! `custom_model_data` reaches a value. 26.3 reads only the client item definitions
//! (`items/<id>.json`), so such a pack drew every custom item as its base item. A server that
//! speaks an older version (the server version option) sends the pack made for that version,
//! and its custom swords, tools and menu icons all showed as plain items.
//!
//! [`with_overrides`] folds the overrides into the item's definition: a `range_dispatch` on
//! `custom_model_data` (the protocol adapter already turns an old server's integer into
//! `floats[0]`) whose fallback is the definition's own model. An old client applied the last
//! override that matched, in file order; an override followed by one with a threshold not
//! above its own never won, so dropping it leaves rising thresholds, where `range_dispatch`'s
//! "highest threshold not above the value" is the same choice. Overrides that test anything
//! else (`pulling`, `damage`, `cast`…) have no single property to dispatch on and are left out.

use serde_json::{Map, Value, json};

/// `definition` (an `items/<id>.json`) with the `custom_model_data` overrides of `model` (the
/// pack's `models/item/<id>.json`) in front of its model; `None` when `model` has none.
pub fn with_overrides(definition: &Value, model: &Value) -> Option<Value> {
    let overrides = model.get("overrides")?.as_array()?;
    let mut picks: Vec<(f64, String)> = overrides
        .iter()
        .filter_map(|o| {
            let predicate = o.get("predicate")?.as_object()?;
            if predicate.len() != 1 {
                return None;
            }
            let threshold = predicate.get("custom_model_data")?.as_f64()?;
            let target = o.get("model")?.as_str()?;
            Some((threshold, identifier(target)))
        })
        .collect();
    // Keep an override only if no later one has a threshold at or below its own.
    let mut kept: Vec<(f64, String)> = Vec::new();
    while let Some((threshold, target)) = picks.pop() {
        if kept.last().is_none_or(|(later, _)| threshold < *later) {
            kept.push((threshold, target));
        }
    }
    kept.reverse();
    if kept.is_empty() {
        return None;
    }
    let mut out: Map<String, Value> = definition.as_object()?.clone();
    let fallback = out.remove("model")?;
    let entries: Vec<Value> = kept
        .into_iter()
        .map(|(threshold, target)| {
            json!({"threshold": threshold, "model": {"type": "minecraft:model", "model": target}})
        })
        .collect();
    out.insert(
        "model".into(),
        json!({
            "type": "minecraft:range_dispatch",
            "property": "minecraft:custom_model_data",
            "index": 0,
            "entries": entries,
            "fallback": fallback,
        }),
    );
    Some(Value::Object(out))
}

/// A model reference of an old pack, with the `minecraft` namespace it implied.
fn identifier(name: &str) -> String {
    if name.contains(':') {
        name.to_owned()
    } else {
        format!("minecraft:{name}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn definition() -> Value {
        json!({"model": {"type": "minecraft:model", "model": "minecraft:item/diamond_sword"}, "hand_animation_on_swap": false})
    }

    #[test]
    fn custom_model_data_overrides_become_a_range_dispatch() {
        let model = json!({"parent": "item/handheld", "overrides": [
            {"predicate": {"custom_model_data": 1}, "model": "item/swords/ruby"},
            {"predicate": {"custom_model_data": 2}, "model": "evolu:item/swords/jade"},
            {"predicate": {"custom_model_data": 3, "damaged": 1}, "model": "item/swords/broken"}
        ]});
        let out = with_overrides(&definition(), &model).unwrap();
        assert_eq!(out["hand_animation_on_swap"], false);
        let dispatch = &out["model"];
        assert_eq!(dispatch["type"], "minecraft:range_dispatch");
        assert_eq!(dispatch["property"], "minecraft:custom_model_data");
        assert_eq!(dispatch["fallback"]["model"], "minecraft:item/diamond_sword");
        let entries = dispatch["entries"].as_array().unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0]["threshold"], 1.0);
        assert_eq!(entries[0]["model"]["model"], "minecraft:item/swords/ruby");
        assert_eq!(entries[1]["model"]["model"], "evolu:item/swords/jade");
        // It decodes as a 26.3 item definition.
        crate::item_model::ClientItem::decode(&out).unwrap();
    }

    #[test]
    fn an_override_a_later_one_shadows_is_dropped() {
        // An old client applied the last match: with 5 then 3, a stack at 6 drew the 3 model.
        let model = json!({"overrides": [
            {"predicate": {"custom_model_data": 5}, "model": "item/five"},
            {"predicate": {"custom_model_data": 3}, "model": "item/three"},
            {"predicate": {"custom_model_data": 7}, "model": "item/seven"}
        ]});
        let out = with_overrides(&definition(), &model).unwrap();
        let entries = out["model"]["entries"].as_array().unwrap();
        let thresholds: Vec<f64> = entries.iter().map(|e| e["threshold"].as_f64().unwrap()).collect();
        assert_eq!(thresholds, [3.0, 7.0]);
    }

    #[test]
    fn a_model_without_custom_model_data_overrides_is_left_alone() {
        assert!(with_overrides(&definition(), &json!({"parent": "item/generated"})).is_none());
        let bow = json!({"overrides": [{"predicate": {"pulling": 1}, "model": "item/bow_pulling_0"}]});
        assert!(with_overrides(&definition(), &bow).is_none());
    }
}
