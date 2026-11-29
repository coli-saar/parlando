//! Typed labels for submitted actions in the session timeline.
//!
//! The grouper hands over bundles whose `action` is the public JSON an actor submitted.
//! This module reads that JSON against the installed game's declared action [`Schema`]
//! and produces an [`ActionLabel`]: the chain of variant names, which the dashboard
//! shows in bold, and the remaining fields in a compact constructor notation such as
//! `engine: E1, op: couple(count: 1, kind: boxcar, load: empty)`.
//!
//! The installation serves one game version, but stored sessions may predate it. Any
//! subvalue that does not match its declared schema is therefore shown as compact JSON
//! at that position, so a label never hides data and never fails.

use parlando_game_sdk::{EnumRepresentation, Field, Schema, Variant, VariantPayload};
use serde::Serialize;
use serde_json::{Map, Value};
use std::borrow::Cow;

/// The dashboard's two-part rendering of one action.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub(super) struct ActionLabel {
    /// Variant names from the outermost action enum inwards, joined by ` › `. A variant
    /// whose only field is another enum value is collapsed into this chain, so
    /// `{"type":"edit","edit":{"type":"insert_op",…}}` is named `edit › insert_op`.
    /// Empty when the action is not an enum value of the declared schema.
    pub name: String,
    /// The innermost variant's fields, or the whole value when `name` is empty.
    pub fields: String,
}

/// Labels a submitted action. A top-level `player` field equal to the bundle's `actor`
/// role is omitted, because the dashboard already shows the actor in the row's gutter.
pub(super) fn label_action(schema: &Schema, action: &Value, actor: Option<&str>) -> ActionLabel {
    let mut names = Vec::new();
    let (mut schema, mut value) = (schema, Cow::Borrowed(action));
    loop {
        let Some((variant, payload)) = decode_variant(schema, &value) else {
            return ActionLabel {
                name: names.join(" › "),
                fields: render(schema, &value),
            };
        };
        names.push(variant.name.clone());
        let wrapped = sole_enum_value(&variant.payload, payload.as_deref())
            .map(|(inner_schema, inner)| (inner_schema, inner.clone()));
        if let Some((inner_schema, inner)) = wrapped {
            drop(payload);
            schema = inner_schema;
            value = Cow::Owned(inner);
            continue;
        }
        let fields = match (&variant.payload, payload.as_deref()) {
            (VariantPayload::Struct(fields), Some(Value::Object(object))) => {
                render_fields(fields, object, actor)
            }
            (declared, payload) => render_payload(declared, payload),
        };
        return ActionLabel {
            name: names.join(" › "),
            fields: fields.unwrap_or_else(|| payload.map_or_else(String::new, |p| json(&p))),
        };
    }
}

/// Returns the single enum-typed value a variant carries, if that is all it carries.
/// Such wrappers add a level of nesting without information beyond their name.
fn sole_enum_value<'s, 'v>(
    payload: &'s VariantPayload,
    value: Option<&'v Value>,
) -> Option<(&'s Schema, &'v Value)> {
    let (schema, inner) = match (payload, value?) {
        (VariantPayload::Newtype(schema), inner) => (schema.as_ref(), inner),
        (VariantPayload::Tuple(schemas), Value::Array(items)) if schemas.len() == 1 => {
            (&schemas[0], items.first()?)
        }
        (VariantPayload::Struct(fields), Value::Object(object))
            if fields.len() == 1 && object.len() == 1 =>
        {
            (&fields[0].schema, object.get(&fields[0].name)?)
        }
        _ => return None,
    };
    (matches!(schema, Schema::Enum { .. }) && decode_variant(schema, inner).is_some())
        .then_some((schema, inner))
}

/// Identifies the variant of an enum value and extracts its payload as public JSON.
/// An internally tagged payload is the object without its tag; a unit variant has none.
fn decode_variant<'s, 'v>(
    schema: &'s Schema,
    value: &'v Value,
) -> Option<(&'s Variant, Option<Cow<'v, Value>>)> {
    let Schema::Enum {
        representation,
        variants,
    } = schema
    else {
        return None;
    };
    let named = |name: &str| variants.iter().find(|variant| variant.name == name);
    match (representation, value) {
        (EnumRepresentation::External, Value::String(name)) => Some((named(name)?, None)),
        (EnumRepresentation::External, Value::Object(object)) if object.len() == 1 => {
            let (name, payload) = object.iter().next()?;
            Some((named(name)?, Some(Cow::Borrowed(payload))))
        }
        (EnumRepresentation::Internal { tag }, Value::Object(object)) => {
            let variant = named(object.get(tag)?.as_str()?)?;
            let mut rest = object.clone();
            rest.remove(tag);
            let payload = (!rest.is_empty() || !matches!(variant.payload, VariantPayload::Unit))
                .then_some(Cow::Owned(Value::Object(rest)));
            Some((variant, payload))
        }
        (EnumRepresentation::Adjacent { tag, content }, Value::Object(object)) => {
            let variant = named(object.get(tag)?.as_str()?)?;
            Some((variant, object.get(content).map(Cow::Borrowed)))
        }
        _ => None,
    }
}

/// Renders a variant payload without its name, or `None` when it does not match.
fn render_payload(declared: &VariantPayload, payload: Option<&Value>) -> Option<String> {
    match (declared, payload) {
        (VariantPayload::Unit, None) => Some(String::new()),
        (VariantPayload::Newtype(schema), Some(value)) => Some(render(schema, value)),
        (VariantPayload::Tuple(schemas), Some(Value::Array(items)))
            if schemas.len() == items.len() =>
        {
            Some(join(schemas.iter().zip(items).map(|(s, v)| render(s, v))))
        }
        (VariantPayload::Struct(fields), Some(Value::Object(object))) => {
            render_fields(fields, object, None)
        }
        _ => None,
    }
}

/// Renders declared fields as `name: value`, skipping absent or null optional fields
/// and a `player` field naming `actor`. Undeclared keys make the object a mismatch.
fn render_fields(
    fields: &[Field],
    object: &Map<String, Value>,
    actor: Option<&str>,
) -> Option<String> {
    if object
        .keys()
        .any(|key| fields.iter().all(|field| &field.name != key))
    {
        return None;
    }
    Some(join(fields.iter().filter_map(|field| {
        let value = object.get(&field.name).unwrap_or(&Value::Null);
        let optional = matches!(field.schema, Schema::Option(_)) || field.omit_none;
        if (value.is_null() && optional)
            || (field.name == "player" && actor.is_some() && value.as_str() == actor)
        {
            return None;
        }
        Some(format!("{}: {}", field.name, render(&field.schema, value)))
    })))
}

/// Renders one value of a declared shape, falling back to compact JSON on mismatch.
fn render(schema: &Schema, value: &Value) -> String {
    try_render(schema, value).unwrap_or_else(|| json(value))
}

/// Renders a value when it matches its schema.
fn try_render(schema: &Schema, value: &Value) -> Option<String> {
    Some(match (schema, value) {
        (Schema::Dynamic, value) => render_dynamic(value),
        (Schema::Null, Value::Null) => "null".to_string(),
        (Schema::Bool, Value::Bool(flag)) => flag.to_string(),
        (Schema::I64, Value::Number(n)) if n.is_i64() => n.to_string(),
        (Schema::U64, Value::Number(n)) if n.is_u64() => n.to_string(),
        (Schema::F64, Value::Number(n)) => n.to_string(),
        (Schema::String, Value::String(text)) => scalar_text(text),
        (Schema::Option(_), Value::Null) => "none".to_string(),
        (Schema::Option(inner), value) => try_render(inner, value)?,
        (Schema::List(item), Value::Array(items)) => {
            format!("[{}]", join(items.iter().map(|v| render(item, v))))
        }
        (Schema::Tuple(schemas), Value::Array(items)) if schemas.len() == items.len() => {
            format!(
                "({})",
                join(schemas.iter().zip(items).map(|(s, v)| render(s, v)))
            )
        }
        (Schema::Map(entry), Value::Object(object)) => format!(
            "{{{}}}",
            join(
                object
                    .iter()
                    .map(|(k, v)| format!("{}: {}", scalar_text(k), render(entry, v)))
            )
        ),
        (Schema::Struct(fields), Value::Object(object)) => {
            format!("{{{}}}", render_fields(fields, object, None)?)
        }
        (Schema::Enum { .. }, value) => {
            let (variant, payload) = decode_variant(schema, value)?;
            let inner = render_payload(&variant.payload, payload.as_deref())?;
            if inner.is_empty() {
                variant.name.clone()
            } else {
                format!("{}({inner})", variant.name)
            }
        }
        _ => return None,
    })
}

/// Renders schema-less JSON in the same notation as declared records.
fn render_dynamic(value: &Value) -> String {
    match value {
        Value::String(text) => scalar_text(text),
        Value::Array(items) => format!("[{}]", join(items.iter().map(render_dynamic))),
        Value::Object(object) => format!(
            "{{{}}}",
            join(
                object
                    .iter()
                    .map(|(k, v)| format!("{}: {}", scalar_text(k), render_dynamic(v)))
            )
        ),
        other => other.to_string(),
    }
}

/// Shows a string bare unless it is empty or contains the notation's delimiters.
fn scalar_text(text: &str) -> String {
    if text.is_empty() || text.contains([',', ':', '(', ')', '[', ']', '{', '}', '"']) {
        json(&Value::String(text.to_string()))
    } else {
        text.to_string()
    }
}

/// Joins rendered parts with the notation's separator.
fn join(parts: impl Iterator<Item = String>) -> String {
    parts.collect::<Vec<_>>().join(", ")
}

/// Serializes a value as one-line JSON for mismatched positions.
fn json(value: &Value) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Builds an internally tagged enum schema from `(name, fields)` pairs.
    fn internal(variants: Vec<(&str, Vec<(&str, Schema)>)>) -> Schema {
        Schema::Enum {
            representation: EnumRepresentation::Internal {
                tag: "type".to_string(),
            },
            variants: variants
                .into_iter()
                .map(|(name, fields)| Variant {
                    name: name.to_string(),
                    payload: if fields.is_empty() {
                        VariantPayload::Unit
                    } else {
                        VariantPayload::Struct(
                            fields
                                .into_iter()
                                .map(|(name, schema)| Field {
                                    name: name.to_string(),
                                    schema,
                                    omit_none: false,
                                })
                                .collect(),
                        )
                    },
                })
                .collect(),
        }
    }

    /// Mirrors the nested shape of Night Freight's note edits.
    fn freight_actions() -> Schema {
        let kind = Schema::Enum {
            representation: EnumRepresentation::External,
            variants: vec![Variant {
                name: "boxcar".into(),
                payload: VariantPayload::Unit,
            }],
        };
        let load = internal(vec![
            ("empty", vec![]),
            ("goods", vec![("cargo", Schema::String)]),
        ]);
        let op = internal(vec![(
            "couple",
            vec![("count", Schema::U64), ("kind", kind), ("load", load)],
        )]);
        let edit = internal(vec![(
            "insert_op",
            vec![
                ("engine", Schema::String),
                ("stop", Schema::U64),
                ("index", Schema::U64),
                ("op", op),
            ],
        )]);
        internal(vec![
            ("edit", vec![("edit", edit)]),
            (
                "set_ready",
                vec![("ready", Schema::Bool), ("player", Schema::String)],
            ),
            (
                "note",
                vec![("text", Schema::Option(Box::new(Schema::String)))],
            ),
        ])
    }

    #[test]
    fn collapses_enum_wrappers_and_renders_nested_variants() {
        let action = json!({"type":"edit","edit":{"engine":"E1","index":0,
            "op":{"count":1,"kind":"boxcar","load":{"type":"empty"},"type":"couple"},
            "stop":0,"type":"insert_op"}});
        assert_eq!(
            label_action(&freight_actions(), &action, Some("A")),
            ActionLabel {
                name: "edit › insert_op".into(),
                fields:
                    "engine: E1, stop: 0, index: 0, op: couple(count: 1, kind: boxcar, load: empty)"
                        .into(),
            }
        );
    }

    #[test]
    fn hides_the_acting_player_and_null_options() {
        let schema = freight_actions();
        let ready = label_action(
            &schema,
            &json!({"type":"set_ready","ready":true,"player":"B"}),
            Some("B"),
        );
        assert_eq!(
            (ready.name.as_str(), ready.fields.as_str()),
            ("set_ready", "ready: true")
        );
        let other = label_action(
            &schema,
            &json!({"type":"set_ready","ready":true,"player":"A"}),
            Some("B"),
        );
        assert_eq!(other.fields, "ready: true, player: A");
        let note = label_action(&schema, &json!({"type":"note","text":null}), None);
        assert_eq!((note.name.as_str(), note.fields.as_str()), ("note", ""));
    }

    #[test]
    fn shows_mismatched_positions_as_json() {
        let schema = freight_actions();
        let action = json!({"type":"edit","edit":{"type":"insert_op","engine":"E1","stop":"late",
            "index":0,"op":{"type":"couple","count":1,"kind":"boxcar","load":{"type":"empty"}}}});
        assert_eq!(
            label_action(&schema, &action, None).fields,
            "engine: E1, stop: \"late\", index: 0, op: couple(count: 1, kind: boxcar, load: empty)"
        );
        let unknown = json!({"type":"teleport","to":"Mars"});
        assert_eq!(
            label_action(&schema, &unknown, None),
            ActionLabel {
                name: String::new(),
                fields: r#"{"to":"Mars","type":"teleport"}"#.into()
            }
        );
        assert_eq!(
            label_action(
                &Schema::Dynamic,
                &json!({"type":"open","door":"a, b"}),
                None
            )
            .fields,
            r#"{door: "a, b", type: open}"#
        );
    }
}
