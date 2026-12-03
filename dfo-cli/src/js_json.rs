//! The `JSON.parse(fs.readFileSync(path, 'utf8'))` half shared by the save and capture readers.
//!
//! V8 decodes the bytes as UTF-8 with replacement (an invalid byte becomes U+FFFD), and `JSON.parse` accepts a
//! `\uXXXX` escape for an unpaired surrogate, keeping that lone UTF-16 unit in the string. A [`Value::Str`] is a Rust
//! `String` and cannot hold a lone surrogate, so this reader performs the same decode and substitutes U+FFFD for an
//! unpaired surrogate escape before parsing. A valid pair and an escaped backslash (`"\\ud800"`, which is the literal
//! text) are left untouched.
//!
//! RESIDUAL DIFFERENCE: a save, `SaveInfo.txt`, `config.json` or capture whose string carries an unpaired surrogate
//! escape loads on both sides, but the JS keeps the lone unit where this port prints U+FFFD. Every other byte of the
//! document (including a valid pair) reads identically, so no number moves. Documented in `docs/BEHAVIOUR.md`.

use dfo_core::value::Value;
use serde::de::DeserializeSeed;
use serde_json::Value as JsonValue;

/// Decode UTF-8 the way Node's `readFileSync(path, 'utf8')` does, repair unpaired surrogate escapes, then parse into a
/// [`Value`] with a node budget, straight through a `Deserialize` visitor: the node cap is enforced WHILE the document
/// is read, so a 64 MiB `[0,0,0,...]` is refused before a full `serde_json::Value` tree (several GB) exists. A document
/// past [`MAX_JSON_NODES`] is an ordinary read error, the way a malformed document is.
pub fn parse_bytes(bytes: &[u8]) -> Result<Value, String> {
    let text = String::from_utf8_lossy(bytes);
    let repaired = repair_lone_surrogates(&text);
    let mut de = serde_json::Deserializer::from_str(&repaired);
    let budget = std::cell::Cell::new(0usize);
    let value = ValueSeed {
        nodes: &budget,
        limit: MAX_JSON_NODES,
    }
    .deserialize(&mut de)
    .map_err(|e| e.to_string())?;
    de.end().map_err(|e| e.to_string())?;
    Ok(value)
}

/// A `serde` budget the visitor below spends as it reads: every value costs one, a string also its bytes. It is a
/// pointer so the recursive seeds share one count, and it is checked BEFORE a node is added, so the tree stops growing
/// at the cap.
struct ValueSeed<'a> {
    nodes: &'a std::cell::Cell<usize>,
    limit: usize,
}

impl<'de> serde::de::DeserializeSeed<'de> for ValueSeed<'_> {
    type Value = Value;

    fn deserialize<D>(self, deserializer: D) -> Result<Value, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        deserializer.deserialize_any(self)
    }
}

impl<'de> serde::de::Visitor<'de> for ValueSeed<'_> {
    type Value = Value;

    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("any JSON value")
    }

    fn visit_unit<E: serde::de::Error>(self) -> Result<Value, E> {
        self.spend(1)?;
        Ok(Value::Null)
    }

    fn visit_bool<E: serde::de::Error>(self, b: bool) -> Result<Value, E> {
        self.spend(1)?;
        Ok(Value::Bool(b))
    }

    fn visit_i64<E: serde::de::Error>(self, n: i64) -> Result<Value, E> {
        self.spend(1)?;
        Ok(Value::Num(n as f64))
    }

    fn visit_u64<E: serde::de::Error>(self, n: u64) -> Result<Value, E> {
        self.spend(1)?;
        Ok(Value::Num(n as f64))
    }

    fn visit_f64<E: serde::de::Error>(self, n: f64) -> Result<Value, E> {
        self.spend(1)?;
        Ok(Value::Num(n))
    }

    fn visit_str<E: serde::de::Error>(self, s: &str) -> Result<Value, E> {
        self.spend(1 + s.len())?;
        Ok(Value::Str(s.to_owned()))
    }

    fn visit_seq<A>(self, mut seq: A) -> Result<Value, A::Error>
    where
        A: serde::de::SeqAccess<'de>,
    {
        self.spend(1)?;
        let mut items = Vec::with_capacity(seq.size_hint().unwrap_or(0).min(1024));
        while let Some(v) = seq.next_element_seed(ValueSeed {
            nodes: self.nodes,
            limit: self.limit,
        })? {
            items.push(v);
        }
        Ok(Value::Arr(items))
    }

    fn visit_map<A>(self, mut map: A) -> Result<Value, A::Error>
    where
        A: serde::de::MapAccess<'de>,
    {
        self.spend(1)?;
        // Keys by first-seen position, LAST value wins - the JS `JSON.parse` / `Map` rule, and the old
        // `serde_json::Value` path's. A plain `Vec` of duplicates + `get`-first would answer the FIRST value, a wrong
        // answer for `{"a":1,"a":2}`.
        let mut index: Vec<(u32, (String, Value))> = Vec::new();
        let mut rest: Vec<(String, Value)> = Vec::new();
        let mut seen: std::collections::HashMap<String, (bool, usize)> =
            std::collections::HashMap::new();
        while let Some((k, v)) = map.next_entry_seed(
            KeySeed,
            ValueSeed {
                nodes: self.nodes,
                limit: self.limit,
            },
        )? {
            // A key's bytes are part of the tree it becomes.
            self.spend(k.len())?;
            let is_index = dfo_core::value::index_key(&k);
            match seen.get(&k).copied() {
                // A repeat replaces the value in place, keeping the first-seen position.
                Some((in_index, at)) => {
                    if in_index {
                        index[at].1 .1 = v;
                    } else {
                        rest[at].1 = v;
                    }
                    continue;
                }
                None => {
                    let entry = (k.clone(), v);
                    match is_index {
                        Some(n) => {
                            seen.insert(k, (true, index.len()));
                            index.push((n, entry));
                        }
                        None => {
                            seen.insert(k, (false, rest.len()));
                            rest.push(entry);
                        }
                    }
                }
            }
        }
        index.sort_by_key(|(n, _)| *n);
        let mut entries: Vec<(String, Value)> = index.into_iter().map(|(_, e)| e).collect();
        entries.extend(rest);
        Ok(Value::Obj(entries))
    }
}

impl ValueSeed<'_> {
    /// Spend `cost` nodes, or answer the cap's error. The caller's `E` is `serde::de::Error` in every visitor method.
    fn spend<E>(&self, cost: usize) -> Result<(), E>
    where
        E: serde::de::Error,
    {
        let now = self.nodes.get() + cost;
        if now > self.limit {
            return Err(E::custom(format!(
                "this document has more than {} values (a runaway or crafted file)",
                self.limit
            )));
        }
        self.nodes.set(now);
        Ok(())
    }
}

/// A borrowing key seed: a map's key is read as a `String` (the bytes are charged by the map's `spend` after the fact,
/// so the seed itself needs no counter).
struct KeySeed;

impl<'de> serde::de::DeserializeSeed<'de> for KeySeed {
    type Value = String;

    fn deserialize<D>(self, deserializer: D) -> Result<String, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        struct KeyVisitor;
        impl serde::de::Visitor<'_> for KeyVisitor {
            type Value = String;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a string key")
            }
            fn visit_str<E: serde::de::Error>(self, s: &str) -> Result<String, E> {
                Ok(s.to_owned())
            }
        }
        deserializer.deserialize_str(KeyVisitor)
    }
}

/// Replace every unpaired surrogate `\uXXXX` escape with `\u{FFFD}`. A valid high/low pair stays as written, safe
/// escapes (`\\`, `\"`, ...) are copied verbatim, and anything else is left for `serde_json` to reject.
pub fn repair_lone_surrogates(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(backslash) = rest.find('\\') {
        out.push_str(&rest[..backslash]);
        rest = &rest[backslash..];
        let Some(unit) = escape_unit(rest) else {
            // Not a `\uXXXX` escape: copy the backslash (and its escaped char) and move on.
            let taken = rest.chars().take(2).map(char::len_utf8).sum();
            out.push_str(&rest[..taken]);
            rest = &rest[taken..];
            continue;
        };
        let width = 6; // `\uXXXX`
        if (0xD800..=0xDBFF).contains(&unit) && is_low_surrogate(&rest[width..]) {
            out.push_str(&rest[..width * 2]);
            rest = &rest[width * 2..];
        } else if (0xD800..=0xDFFF).contains(&unit) {
            out.push('\u{FFFD}');
            rest = &rest[width..];
        } else {
            out.push_str(&rest[..width]);
            rest = &rest[width..];
        }
    }
    out.push_str(rest);
    out
}

/// The code unit of a `\uXXXX` escape at the start of `s`, when the four digits are hex.
fn escape_unit(s: &str) -> Option<u32> {
    let body = s.strip_prefix("\\u")?;
    let digits = body.get(..4)?;
    if !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(digits, 16).ok()
}

fn is_low_surrogate(s: &str) -> bool {
    matches!(escape_unit(s), Some(unit) if (0xDC00..=0xDFFF).contains(&unit))
}

/// The node budget for one parsed document: serde_json already bounds nesting, and this bounds the total nodes the
/// [`Value`] tree may hold, so a 64 MiB array like `[0,0,0,...]` (millions of empty nodes, several GB once converted)
/// is an ordinary error, not an allocation abort. A real save or capture is a few hundred thousand nodes (well under
/// 1M); 8 million is far above anything the CLI reads and still bounded.
pub const MAX_JSON_NODES: usize = 8 * 1024 * 1024;

/// `JsonValue` to the core's [`Value`]; keys land in the order `Value::set` puts them (integer-like keys ascending, then
/// the rest in document order). Returns `Err` (never a panic) past the node budget, so a caller reports it as a read
/// error. [`parse_bytes`] does not use this: it enforces the budget while deserialising, before a `JsonValue` exists.
#[allow(dead_code)] // used by the saves test and `json_to_value_with_limit`'s sibling
pub fn json_to_value(v: &JsonValue) -> Result<Value, String> {
    convert(v, &mut 0, MAX_JSON_NODES)
}

/// [`json_to_value`] with an explicit node budget. Public only so a test can exercise the cap on a small document
/// (a real one past 8 million nodes would be an 8 MB fixture); a GUI has no reason to call it.
#[doc(hidden)]
#[allow(dead_code)] // used by the cap's test only
pub fn json_to_value_with_limit(v: &JsonValue, limit: usize) -> Result<Value, String> {
    convert(v, &mut 0, limit)
}

/// A node is one value; a string also costs its bytes (a tree of empty values and a tree of long strings are different
/// amounts of memory). Past `limit` it answers the read error [`parse_bytes`] reports.
fn convert(v: &JsonValue, nodes: &mut usize, limit: usize) -> Result<Value, String> {
    let mut spend = |cost: usize| -> Result<(), String> {
        let now = *nodes + cost;
        if now > limit {
            return Err(format!(
                "this document has more than {limit} values (a runaway or crafted file)"
            ));
        }
        *nodes = now;
        Ok(())
    };
    spend(1)?;
    Ok(match v {
        JsonValue::Null => Value::Null,
        JsonValue::Bool(b) => Value::Bool(*b),
        JsonValue::Number(n) => Value::Num(n.as_f64().unwrap_or(f64::NAN)),
        JsonValue::String(s) => {
            spend(s.len())?;
            Value::Str(s.clone())
        }
        JsonValue::Array(items) => Value::Arr(
            items
                .iter()
                .map(|i| convert(i, nodes, limit))
                .collect::<Result<_, _>>()?,
        ),
        JsonValue::Object(map) => {
            let mut index: Vec<(u32, (String, Value))> = Vec::new();
            let mut rest: Vec<(String, Value)> = Vec::new();
            for (k, v) in map {
                spawn_key_len(nodes, limit, k.len())?;
                let entry = (k.clone(), convert(v, nodes, limit)?);
                match dfo_core::value::index_key(k) {
                    Some(n) => index.push((n, entry)),
                    None => rest.push(entry),
                }
            }
            index.sort_by_key(|(n, _)| *n);
            let mut entries: Vec<(String, Value)> = index.into_iter().map(|(_, e)| e).collect();
            entries.extend(rest);
            Value::Obj(entries)
        }
    })
}

fn spawn_key_len(nodes: &mut usize, limit: usize, len: usize) -> Result<(), String> {
    *nodes += len;
    if *nodes > limit {
        return Err(format!(
            "this document has more than {limit} values (a runaway or crafted file)"
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    /// LOCAL INVARIANT (the audit's finding, not a JS number): `json_to_value` used to `Value::set` each key, which
    /// rescans the whole entry list, so 200,000 integer-like keys (`{"0":0,"1":0,...}`) stalled for minutes. The JS
    /// `JSON.parse` builds the object in one pass. 50,000 keys is cheap on every gate and far past a quadratic pass; the
    /// key order must still be the ascending index order `Object.keys` gives.
    #[test]
    fn many_integer_keys_convert_within_a_generous_time_limit() {
        let mut doc = String::from("{");
        for i in 0..50_000 {
            if i > 0 {
                doc.push(',');
            }
            doc.push_str(&format!("\"{i}\":0"));
        }
        doc.push('}');
        let started = Instant::now();
        let v = parse_bytes(doc.as_bytes()).expect("a 50,000-key object parses");
        let elapsed = started.elapsed();
        assert!(
            elapsed < Duration::from_secs(5),
            "50,000 integer keys took {elapsed:?}; the conversion must be linear, not quadratic"
        );
        assert_eq!(v.entries().len(), 50_000);
        assert_eq!(v.entries()[0].0, "0");
        assert_eq!(v.entries()[49_999].0, "49999");
        // A non-index key goes after the index keys, as `Value::set` places it.
        let mixed = parse_bytes(br#"{"b":1,"1":2,"a":3,"0":4}"#).unwrap();
        let keys: Vec<&str> = mixed.entries().iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(keys, ["0", "1", "b", "a"]);
    }

    /// LOCAL INVARIANT (a port guard; no JS equivalent): a document whose `Value` tree would hold more than
    /// [`MAX_JSON_NODES`] values is a read error, not a multi-gigabyte allocation. Enforced WHILE deserialising (a
    /// `Deserialize` visitor counts nodes and stops), so the full `serde_json::Value` tree is never built first. The test
    /// uses the explicit-limit entry on a small document (a real one past 8 million nodes is an 8 MB fixture).
    #[test]
    fn a_document_past_the_node_budget_is_a_read_error() {
        // The converter returns `Err`, not a panic: a node past the budget is an ordinary read failure.
        let doc: JsonValue = serde_json::from_str(r#"{"a":1,"b":[1,2,3]}"#).unwrap();
        let err = json_to_value_with_limit(&doc, 3)
            .expect_err("a document past the node budget is an error");
        assert!(err.contains("more than"), "{err}");
        assert_eq!(
            json_to_value_with_limit(&doc, 64)
                .expect("under the budget")
                .get("a"),
            &Value::Num(1.0)
        );
        let over = format!("\"{}\"", "a".repeat(MAX_JSON_NODES + 1));
        let err = parse_bytes(over.as_bytes()).expect_err("past the real cap is a read error");
        assert!(err.contains(&MAX_JSON_NODES.to_string()), "{err}");
        assert_eq!(
            parse_bytes(br#"{"a":1}"#).unwrap().get("a"),
            &Value::Num(1.0)
        );
        // The cap is enforced DURING deserialisation: a huge array of zeros is refused without building 8M Values.
        let huge = format!("[{}]", "0,".repeat(MAX_JSON_NODES + 1));
        let err = parse_bytes(huge.as_bytes()).expect_err("a huge array is refused while parsing");
        assert!(err.contains("more than"), "{err}");
    }

    /// JSON.parse keeps the LAST value of a duplicate key at the FIRST key's position (`Map` insertion order). The
    /// streaming visitor used to append every duplicate and `get` returned the FIRST, so `{"a":1,"a":2}` read 1 where
    /// the JS (and the old `serde_json::Value` path) reads 2. Both index and string keys must dedupe that way.
    #[test]
    fn a_duplicate_key_keeps_the_last_value_at_the_first_position() {
        // A string key.
        let v = parse_bytes(br#"{"a":1,"a":2}"#).unwrap();
        assert_eq!(v.entries().len(), 1, "one entry: {v:?}");
        assert_eq!(v.get("a"), &Value::Num(2.0), "the LAST value wins");
        // An integer-like key (the index-key path).
        let v = parse_bytes(br#"{"0":1,"0":2}"#).unwrap();
        assert_eq!(v.entries().len(), 1, "one entry: {v:?}");
        assert_eq!(v.get("0"), &Value::Num(2.0));
        // Mixed, with an interleaved repeat: position is first-seen, value is last-seen, and the index keys stay first.
        let v = parse_bytes(br#"{"b":1,"a":2,"b":3,"0":4,"a":5}"#).unwrap();
        let got: Vec<(&str, f64)> = v
            .entries()
            .iter()
            .map(|(k, val)| (k.as_str(), val.num_or(0.0)))
            .collect();
        assert_eq!(got, vec![("0", 4.0), ("b", 3.0), ("a", 5.0)]);
        // Nested duplicates dedupe in the inner object too.
        let v = parse_bytes(br#"{"o":{"x":1,"x":2}}"#).unwrap();
        assert_eq!(v.get("o").get("x"), &Value::Num(2.0));
        // The old `serde_json::Value` path agrees (it is the reference).
        let doc: JsonValue = serde_json::from_str(r#"{"b":1,"a":2,"b":3,"0":4,"a":5}"#).unwrap();
        let old = json_to_value(&doc).unwrap();
        assert_eq!(
            old,
            parse_bytes(br#"{"b":1,"a":2,"b":3,"0":4,"a":5}"#).unwrap()
        );
    }

    /// DIFFERENTIAL (local): every document the old `serde_json::Value` converter and the new streaming visitor both
    /// accept must answer the SAME [`Value`]. The old path is the reference: `serde_json::Value` already dedupes keys
    /// (last wins) and preserves `preserve_order`. The important shapes: large integers, `-0`, `1e400` (Infinity), a
    /// duplicate key, nesting at the parser limit, trailing garbage (both refuse), invalid UTF-8, and surrogate escapes.
    #[test]
    fn the_streaming_visitor_answers_what_the_old_converter_did() {
        let texts: [&str; 14] = [
            r#"{"a":1}"#,
            r#"[1,2,3]"#,
            r#"{"big":9007199254740993,"neg":-9007199254740993}"#,
            r#"{"u64max":18446744073709551615,"i64min":-9223372036854775808}"#,
            r#"[-0,0,1.5,-1.5,1e308,1e-308]"#,
            r#"{"inf":1e400}"#,
            r#"{"dup":1,"dup":2,"0":3,"0":4}"#,
            r#"{"b":2,"a":1,"0":9,"c":3}"#,
            r#""hello""#,
            "null",
            r#"{"name":"Bob\u00e9"}"#,
            r#"{"deep":[[[[[[[[[[1]]]]]]]]]]}"#,
            r#"{"esc":"a\nb\tc\"d\\e"}"#,
            r#"{"t":true,"f":false}"#,
        ];
        for text in texts {
            let doc: JsonValue = match serde_json::from_str(text) {
                Ok(d) => d,
                Err(_) => continue, // 1e400 is an error under serde_json::Value; skip to the invalid-UTF-8 case below
            };
            let old = json_to_value(&doc).expect("the old path under the budget");
            let new = parse_bytes(text.as_bytes()).expect("the new path parses");
            assert_eq!(old, new, "the two paths differ on {text}");
        }
        // Trailing garbage: both refuse (the old path via `serde_json`, the new via `de.end()`).
        assert!(serde_json::from_str::<JsonValue>("1 x").is_err());
        assert!(parse_bytes(b"1 x").is_err());
        // `1e400` overflows to Infinity under the JS `JSON.parse`, but `serde_json`'s number reader refuses an f64
        // overflow ("number out of range"), so the streaming visitor refuses the document. This is a KNOWN DIVERGENCE
        // from the JS, pinned here: the port fails closed on a number it cannot represent rather than inventing an
        // infinity, and the differential above skips the case (`serde_json::Value` refuses it too). A finite value
        // beside an overflow never reaches the visitor, because the document is refused whole.
        for text in [
            r#"{"inf":1e400}"#,
            r#"{"inf":-1e400}"#,
            r#"{"inf":1e999}"#,
            r#"{"a":1,"inf":1e400,"b":2}"#,
            r#"[2,-3e400]"#,
        ] {
            let err = parse_bytes(text.as_bytes()).expect_err("the overflow is refused");
            assert!(err.contains("number out of range"), "{text}: {err}");
        }
        // `9e307` is finite and parses, so the boundary is the f64 range, not the exponent's spelling.
        let v = parse_bytes(br#"{"inf":9e307}"#).expect("a finite number parses");
        assert!(v.get("inf").to_number().is_finite());
        // Invalid UTF-8: both decode lossily to U+FFFD.
        let mut bytes = br#"{"name":"Bob"#.to_vec();
        bytes.push(0xff);
        bytes.extend_from_slice(br#""}"#);
        let new = parse_bytes(&bytes).expect("lossy decode");
        assert_eq!(new.get("name"), &Value::Str("Bob\u{FFFD}".into()));
        // Nesting at the parser's own limit: both read it, and one past both refuse.
        let at = "[".repeat(126) + "1" + &"]".repeat(126);
        if let Ok(doc) = serde_json::from_str::<JsonValue>(&at) {
            assert_eq!(
                json_to_value(&doc).unwrap(),
                parse_bytes(at.as_bytes()).unwrap()
            );
        }
        let over = "[".repeat(200) + "1" + &"]".repeat(200);
        assert_eq!(
            serde_json::from_str::<JsonValue>(&over).is_err(),
            parse_bytes(over.as_bytes()).is_err(),
            "both refuse the recursion limit"
        );
        // A surrogate escape: `parse_bytes` repairs the lone unit to U+FFFD (the documented port difference); the old
        // bare `serde_json` path rejects it, which is why the repair exists.
        assert!(serde_json::from_str::<JsonValue>(r#""\ud800""#).is_err());
        assert_eq!(
            parse_bytes(br#""\ud800""#).unwrap(),
            Value::Str("\u{FFFD}".into())
        );
        // A VALID pair is one astral character on both paths.
        let old: JsonValue = serde_json::from_str(r#""\ud83d\ude00""#).unwrap();
        assert_eq!(
            json_to_value(&old).unwrap(),
            parse_bytes(br#""\ud83d\ude00""#).unwrap()
        );
    }

    /// JSON.parse keeps a lone surrogate unit, which a `String` cannot; both sides must still parse the document.
    #[test]
    fn an_unpaired_surrogate_escape_parses() {
        let v = parse_bytes(br#"{"name":"Bob\ud83d","n":1}"#).unwrap();
        assert_eq!(v.get("name"), &Value::Str("Bob\u{FFFD}".into()));
        assert_eq!(v.get("n"), &Value::Num(1.0));
    }

    /// A pair is one astral character on both sides, and `\\u` is literal text, not an escape.
    #[test]
    fn a_valid_pair_and_an_escaped_backslash_are_untouched() {
        assert_eq!(
            repair_lone_surrogates(r#""\ud83d\ude00""#),
            r#""\ud83d\ude00""#
        );
        assert_eq!(repair_lone_surrogates(r#""\\ud800""#), r#""\\ud800""#);
        assert_eq!(
            repair_lone_surrogates(r#""a\\\ud800b""#),
            "\"a\\\\\u{FFFD}b\""
        );
        let v = parse_bytes(br#"{"name":"\ud83d\ude00"}"#).unwrap();
        assert_eq!(v.get("name"), &Value::Str("\u{1f600}".into()));
        let v = parse_bytes(br#"{"name":"\\ud800"}"#).unwrap();
        assert_eq!(v.get("name"), &Value::Str("\\ud800".into()));
    }

    /// Node replaces an invalid UTF-8 byte with U+FFFD rather than refusing the file.
    #[test]
    fn an_invalid_utf8_byte_decodes_lossily() {
        let mut bytes = br#"{"name":"Bob"#.to_vec();
        bytes.push(0xff);
        bytes.extend_from_slice(br#"","n":2}"#);
        let v = parse_bytes(&bytes).unwrap();
        assert_eq!(v.get("name"), &Value::Str("Bob\u{FFFD}".into()));
        assert_eq!(v.get("n"), &Value::Num(2.0));
    }
}
