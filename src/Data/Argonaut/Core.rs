use std::rc::Rc;

// Json values are the boxed runtime representation: scalars use the native
// Value variants, arrays the runtime array storage and objects the native
// Foreign.Object carrier, exactly like the JavaScript driver's values.
pub fn purust_json_quote(value: &str) -> String {
    let units = purust_core::purust_string_to_utf16(value);
    let mut output = String::from("\"");
    let mut i = 0;
    while i < units.len() {
        let unit = units[i];
        match unit {
            0x22 => output.push_str("\\\""),
            0x5c => output.push_str("\\\\"),
            8 => output.push_str("\\b"),
            9 => output.push_str("\\t"),
            10 => output.push_str("\\n"),
            12 => output.push_str("\\f"),
            13 => output.push_str("\\r"),
            0..=0x1f => output.push_str(&format!("\\u{:04x}", unit)),
            0xd800..=0xdbff
                if units
                    .get(i + 1)
                    .is_some_and(|v| (0xdc00..=0xdfff).contains(v)) =>
            {
                output.push(purust_core::purust_char_from_code_unit(unit));
                i += 1;
                output.push(purust_core::purust_char_from_code_unit(units[i]));
            }
            0xd800..=0xdfff => output.push_str(&format!("\\u{:04x}", unit)),
            _ => output.push(purust_core::purust_char_from_code_unit(unit)),
        }
        i += 1;
    }
    output.push('"');
    output
}

fn purust_json_number(value: f64) -> String {
    if !value.is_finite() {
        "null".into()
    } else {
        ryu_js::Buffer::new().format_finite(value).to_owned()
    }
}

fn purust_json_object_value(value: &crate::UnknownType) -> Option<Rc<Purs_Foreign_Object::Object>> {
    match value.resolve() {
        crate::Value::Class(native) => native.downcast_ref::<Rc<Purs_Foreign_Object::Object>>().cloned(),
        _ => None,
    }
}

// Driver-facing accessors: the benchmark harness reads the corpus through the
// same boxed representation the parser produces.
pub fn purust_json_object_get(value: &crate::UnknownType, key: &str) -> Option<crate::UnknownType> {
    purust_json_object_value(value).and_then(|object| object.get(key))
}

pub fn purust_json_array_items(value: &crate::UnknownType) -> Option<Vec<crate::UnknownType>> {
    value.is_array().then(|| value.array_iter().collect())
}

fn purust_json_fields(object: &Purs_Foreign_Object::Object) -> String {
    let parts: Vec<_> = object
        .entries()
        .into_iter()
        .map(|(key, value)| format!("{}:{}", purust_json_quote(&key), purust_json_value(&value)))
        .collect();
    format!("{{{}}}", parts.join(","))
}

fn purust_json_value(value: &crate::UnknownType) -> String {
    match value.resolve() {
        crate::Value::Null => "null".into(),
        crate::Value::Int(n) => n.to_string(),
        crate::Value::Number(n) => purust_json_number(*n),
        crate::Value::Bool(b) => b.to_string(),
        crate::Value::String(s) => purust_json_quote(s),
        crate::Value::SharedString(s) => purust_json_quote(s.as_str()),
        crate::Value::Char(c) => purust_json_quote(&c.to_string()),
        crate::Value::Int32Array(values) => format!(
            "[{}]",
            values.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(",")
        ),
        crate::Value::IntArray(values) => format!(
            "[{}]",
            values.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(",")
        ),
        crate::Value::NumberArray(values) => format!(
            "[{}]",
            values.iter().map(|n| purust_json_number(*n)).collect::<Vec<_>>().join(",")
        ),
        crate::Value::NativeArray(_) => format!("[{}]", value.array_iter()
            .map(|item| purust_json_value(&item)).collect::<Vec<_>>().join(",")),
        crate::Value::EmptyArray => "[]".into(),
        crate::Value::Array(values) => format!(
            "[{}]",
            values.iter().map(purust_json_value).collect::<Vec<_>>().join(",")
        ),
        crate::Value::Class(native) => match native.downcast_ref::<Rc<Purs_Foreign_Object::Object>>() {
            Some(object) => purust_json_fields(object),
            None => panic!("Data.Argonaut.Core: unsupported opaque Json value"),
        },
        _ => panic!("Data.Argonaut.Core: value has no JSON representation"),
    }
}

pub fn Data_Argonaut_Core_fromBoolean(value: bool) -> crate::UnknownType {
    crate::Value::Bool(value)
}

pub fn Data_Argonaut_Core_fromNumber(value: f64) -> crate::UnknownType {
    crate::Value::Number(value)
}

pub fn Data_Argonaut_Core_fromString(value: String) -> crate::UnknownType {
    crate::Value::String(value)
}

pub fn Data_Argonaut_Core_fromArray(value: crate::UnknownType) -> crate::UnknownType {
    match value.resolve() {
        crate::Value::EmptyArray | crate::Value::Array(_) | crate::Value::Int32Array(_) | crate::Value::IntArray(_) | crate::Value::NumberArray(_) | crate::Value::NativeArray(_) => value.clone(),
        _ => panic!("Data.Argonaut.Core: fromArray expects an array"),
    }
}

pub fn Data_Argonaut_Core_fromObject(value: Rc<Purs_Foreign_Object::Object>) -> crate::UnknownType {
    crate::Value::Class(Rc::new(value))
}

pub fn Data_Argonaut_Core_jsonNull() -> crate::UnknownType {
    crate::Value::Null
}

pub fn Data_Argonaut_Core_stringify(value: crate::UnknownType) -> String {
    purust_json_value(&value)
}

pub fn Data_Argonaut_Core_stringifyWithIndent(spaces: i64, value: crate::UnknownType) -> String {
    let compact = purust_json_value(&value);
    let gap = " ".repeat(spaces.clamp(0, 10) as usize);
    if gap.is_empty() {
        return compact;
    }
    let mut result = String::new();
    let mut depth = 0;
    let mut quoted = false;
    let mut escaped = false;
    let chars: Vec<_> = compact.chars().collect();
    for (index, &ch) in chars.iter().enumerate() {
        if quoted {
            result.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                quoted = false;
            }
            continue;
        }
        match ch {
            '"' => {
                quoted = true;
                result.push(ch);
            }
            '[' | '{' => {
                result.push(ch);
                depth += 1;
                if chars.get(index + 1) != Some(&if ch == '[' { ']' } else { '}' }) {
                    result.push('\n');
                    result.push_str(&gap.repeat(depth));
                }
            }
            ']' | '}' => {
                depth -= 1;
                if index > 0 && chars[index - 1] != if ch == ']' { '[' } else { '{' } {
                    result.push('\n');
                    result.push_str(&gap.repeat(depth));
                }
                result.push(ch);
            }
            ',' => {
                result.push_str(",\n");
                result.push_str(&gap.repeat(depth));
            }
            ':' => result.push_str(": "),
            _ => result.push(ch),
        }
    }
    result
}

fn purust_json_object(value: &crate::UnknownType) -> Rc<Purs_Foreign_Object::Object> {
    purust_json_object_value(value).unwrap_or_else(|| {
        panic!("Data.Argonaut.Core: expected a Json object")
    })
}

pub fn Data_Argonaut_Core__caseJsonNull(
    default: crate::UnknownType,
    on_null: purust_core::Func1<(), crate::UnknownType>,
    value: crate::UnknownType,
) -> crate::UnknownType {
    match value.resolve() {
        crate::Value::Null => on_null(()),
        _ => default,
    }
}

pub fn Data_Argonaut_Core__caseJsonBoolean(
    default: crate::UnknownType,
    on_boolean: purust_core::Func1<bool, crate::UnknownType>,
    value: crate::UnknownType,
) -> crate::UnknownType {
    match value.resolve() {
        crate::Value::Bool(flag) => on_boolean(*flag),
        _ => default,
    }
}

pub fn Data_Argonaut_Core__caseJsonNumber(
    default: crate::UnknownType,
    on_number: purust_core::Func1<f64, crate::UnknownType>,
    value: crate::UnknownType,
) -> crate::UnknownType {
    match value.resolve() {
        crate::Value::Int(number) => on_number(*number as f64),
        crate::Value::Number(number) => on_number(*number),
        _ => default,
    }
}

pub fn Data_Argonaut_Core__caseJsonString(
    default: crate::UnknownType,
    on_string: purust_core::Func1<String, crate::UnknownType>,
    value: crate::UnknownType,
) -> crate::UnknownType {
    match value.resolve() {
        crate::Value::String(text) => on_string(text.clone()),
        crate::Value::SharedString(text) => on_string(text.as_str().to_owned()),
        crate::Value::Char(character) => on_string(character.to_string()),
        _ => default,
    }
}

pub fn Data_Argonaut_Core__caseJsonArray(
    default: crate::UnknownType,
    on_array: purust_core::Func1<crate::UnknownType, crate::UnknownType>,
    value: crate::UnknownType,
) -> crate::UnknownType {
    match value.resolve() {
        crate::Value::EmptyArray | crate::Value::Array(_) | crate::Value::Int32Array(_) | crate::Value::IntArray(_) | crate::Value::NumberArray(_) | crate::Value::NativeArray(_) => on_array(value.clone()),
        _ => default,
    }
}

pub fn Data_Argonaut_Core__caseJsonObject(
    default: crate::UnknownType,
    on_object: purust_core::Func1<Rc<Purs_Foreign_Object::Object>, crate::UnknownType>,
    value: crate::UnknownType,
) -> crate::UnknownType {
    match purust_json_object_value(&value) {
        Some(object) => on_object(object),
        None => default,
    }
}

pub fn Data_Argonaut_Core_caseJsonImpl(
    on_null: purust_core::Func1<(), crate::UnknownType>,
    on_boolean: purust_core::Func1<bool, crate::UnknownType>,
    on_number: purust_core::Func1<f64, crate::UnknownType>,
    on_string: purust_core::Func1<String, crate::UnknownType>,
    on_array: purust_core::Func1<crate::UnknownType, crate::UnknownType>,
    on_object: purust_core::Func1<Rc<Purs_Foreign_Object::Object>, crate::UnknownType>,
    value: crate::UnknownType,
) -> crate::UnknownType {
    match value.resolve() {
        crate::Value::Null => on_null(()),
        crate::Value::Bool(flag) => on_boolean(*flag),
        crate::Value::Int(number) => on_number(*number as f64),
        crate::Value::Number(number) => on_number(*number),
        crate::Value::String(text) => on_string(text.clone()),
        crate::Value::SharedString(text) => on_string(text.as_str().to_owned()),
        crate::Value::Char(character) => on_string(character.to_string()),
        crate::Value::EmptyArray | crate::Value::Array(_) | crate::Value::Int32Array(_) | crate::Value::IntArray(_) | crate::Value::NumberArray(_) | crate::Value::NativeArray(_) => on_array(value.clone()),
        crate::Value::Class(_) => on_object(purust_json_object(&value)),
        _ => panic!("Data.Argonaut.Core: caseJson on a non-Json value"),
    }
}

enum JsonRank {
    Null,
    Boolean,
    Number,
    String,
    Array,
    Object,
}

fn purust_json_rank(value: &crate::UnknownType) -> JsonRank {
    match value.resolve() {
        crate::Value::Null => JsonRank::Null,
        crate::Value::Bool(_) => JsonRank::Boolean,
        crate::Value::Int(_) | crate::Value::Number(_) => JsonRank::Number,
        crate::Value::String(_) | crate::Value::SharedString(_) | crate::Value::Char(_) => JsonRank::String,
        crate::Value::EmptyArray | crate::Value::Array(_) | crate::Value::Int32Array(_) | crate::Value::IntArray(_) | crate::Value::NumberArray(_) | crate::Value::NativeArray(_) => JsonRank::Array,
        crate::Value::Class(_) => JsonRank::Object,
        _ => panic!("Data.Argonaut.Core: compare on a non-Json value"),
    }
}

fn rank_order(rank: &JsonRank) -> u8 {
    match rank {
        JsonRank::Null => 0,
        JsonRank::Boolean => 1,
        JsonRank::Number => 2,
        JsonRank::String => 3,
        JsonRank::Array => 4,
        JsonRank::Object => 5,
    }
}

fn purust_json_string_units(value: &crate::UnknownType) -> Vec<u16> {
    match value.resolve() {
        crate::Value::String(text) => purust_core::purust_string_to_utf16(text),
        crate::Value::SharedString(text) => purust_core::purust_string_to_utf16(text.as_str()),
        crate::Value::Char(character) => character.to_string().encode_utf16().collect(),
        _ => unreachable!(),
    }
}

fn purust_json_array_values(value: &crate::UnknownType) -> Vec<crate::UnknownType> {
    match value.resolve() {
        crate::Value::NativeArray(_) => value.array_iter().collect(),
        crate::Value::EmptyArray => Vec::new(),
        crate::Value::Array(values) => values.iter().cloned().collect(),
        crate::Value::Int32Array(values) => values
            .iter()
            .map(|n| crate::Value::Number(*n as f64))
            .collect(),
        crate::Value::IntArray(values) => values
            .iter()
            .map(|n| crate::Value::Number(*n as f64))
            .collect(),
        crate::Value::NumberArray(values) => values
            .iter()
            .map(|n| crate::Value::Number(*n))
            .collect(),
        _ => unreachable!(),
    }
}

enum PurustJsonOrdering {
    Less,
    Equal,
    Greater,
}

fn purust_json_compare_values(
    left: &crate::UnknownType,
    right: &crate::UnknownType,
) -> PurustJsonOrdering {
    let left_rank = rank_order(&purust_json_rank(left));
    let right_rank = rank_order(&purust_json_rank(right));
    if left_rank != right_rank {
        return if left_rank < right_rank {
            PurustJsonOrdering::Less
        } else {
            PurustJsonOrdering::Greater
        };
    }
    match left.resolve() {
        crate::Value::Null => PurustJsonOrdering::Equal,
        crate::Value::Bool(left_flag) => match right.resolve() {
            crate::Value::Bool(right_flag) if left_flag == right_flag => PurustJsonOrdering::Equal,
            _ if !*left_flag => PurustJsonOrdering::Less,
            _ => PurustJsonOrdering::Greater,
        },
        crate::Value::Int(left_number) => {
            let left_number = *left_number as f64;
            let right_number = match right.resolve() {
                crate::Value::Int(n) => *n as f64,
                crate::Value::Number(n) => *n,
                _ => unreachable!(),
            };
            if left_number == right_number {
                PurustJsonOrdering::Equal
            } else if left_number < right_number {
                PurustJsonOrdering::Less
            } else {
                PurustJsonOrdering::Greater
            }
        }
        crate::Value::Number(left_number) => {
            let left_number = *left_number;
            let right_number = match right.resolve() {
                crate::Value::Int(n) => *n as f64,
                crate::Value::Number(n) => *n,
                _ => unreachable!(),
            };
            if left_number == right_number {
                PurustJsonOrdering::Equal
            } else if left_number < right_number {
                PurustJsonOrdering::Less
            } else {
                PurustJsonOrdering::Greater
            }
        }
        crate::Value::String(_) | crate::Value::SharedString(_) | crate::Value::Char(_) => {
            let left_units = purust_json_string_units(left);
            let right_units = purust_json_string_units(right);
            if left_units == right_units {
                PurustJsonOrdering::Equal
            } else if left_units < right_units {
                PurustJsonOrdering::Less
            } else {
                PurustJsonOrdering::Greater
            }
        }
        crate::Value::EmptyArray | crate::Value::Array(_) | crate::Value::Int32Array(_) | crate::Value::IntArray(_) | crate::Value::NumberArray(_) | crate::Value::NativeArray(_) => {
            let left_values = purust_json_array_values(left);
            let right_values = purust_json_array_values(right);
            for (left_value, right_value) in left_values.iter().zip(right_values.iter()) {
                match purust_json_compare_values(left_value, right_value) {
                    PurustJsonOrdering::Equal => {}
                    other => return other,
                }
            }
            if left_values.len() == right_values.len() {
                PurustJsonOrdering::Equal
            } else if left_values.len() < right_values.len() {
                PurustJsonOrdering::Less
            } else {
                PurustJsonOrdering::Greater
            }
        }
        crate::Value::Class(_) => {
            let left_object = purust_json_object(left);
            let right_object = purust_json_object(right);
            let mut left_entries = left_object.entries();
            let mut right_entries = right_object.entries();
            if left_entries.len() != right_entries.len() {
                return if left_entries.len() < right_entries.len() {
                    PurustJsonOrdering::Less
                } else {
                    PurustJsonOrdering::Greater
                };
            }
            left_entries.sort_by(|(left_key, _), (right_key, _)| left_key.cmp(right_key));
            right_entries.sort_by(|(left_key, _), (right_key, _)| left_key.cmp(right_key));
            for ((left_key, left_value), (right_key, right_value)) in
                left_entries.iter().zip(right_entries.iter())
            {
                if left_key != right_key {
                    return if left_key < right_key {
                        PurustJsonOrdering::Less
                    } else {
                        PurustJsonOrdering::Greater
                    };
                }
                match purust_json_compare_values(left_value, right_value) {
                    PurustJsonOrdering::Equal => {}
                    other => return other,
                }
            }
            PurustJsonOrdering::Equal
        }
        _ => unreachable!(),
    }
}

pub fn Data_Argonaut_Core__compare() -> crate::UnknownType {
    crate::Value::Func5(purust_core::Func5::Static(|eq, gt, lt, left, right| {
        match purust_json_compare_values(&left, &right) {
            PurustJsonOrdering::Less => lt,
            PurustJsonOrdering::Equal => eq,
            PurustJsonOrdering::Greater => gt,
        }
    }))
}

// ---------------------------------------------------------------------------
// JSON text parsing (V8-compatible messages) and canonical fingerprints used
// by the benchmark driver.

struct PurustJsonParser<'a> {
    text: &'a str,
    bytes: &'a [u8],
    index: usize,
}

enum PurustJsonFrame {
    Array(Vec<crate::UnknownType>),
    Object(purust_core::RecordFields, std::rc::Rc<str>),
}

impl<'a> PurustJsonParser<'a> {
    fn fail(&self, reason: &str) -> String {
        // Positions count UTF-16 code units, like the V8 messages. The
        // encoded representation maps one unit to one char, so the prefix
        // length is the position.
        format!(
            "{} in JSON at position {}",
            reason,
            self.text[..self.index].chars().count()
        )
    }

    #[inline(always)]
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.index).copied()
    }

    #[inline(always)]
    fn whitespace(&mut self) {
        if let Some(&b) = self.bytes.get(self.index) {
            if b > b' ' {
                return;
            }
        }
        while let Some(&b) = self.bytes.get(self.index) {
            if !matches!(b, 9 | 10 | 13 | 32) {
                break;
            }
            self.index += 1;
        }
    }

    #[inline(always)]
    fn take(&mut self, byte: u8) -> bool {
        if self.bytes.get(self.index) == Some(&byte) {
            self.index += 1;
            true
        } else {
            false
        }
    }

    fn string(&mut self) -> Result<String, String> {
        if !self.take(b'"') {
            return Err(self.fail("Expected double-quoted property name"));
        }
        // Fast path for the common case: scan the encoded bytes up to the
        // closing quote and copy the range in one go. Escapes, control
        // characters and the unterminated case fall back to the escaping
        // loop.
        let start = self.index;
        let end = purust_json_plain_end(self.bytes, start);
        if self.bytes.get(end) == Some(&b'"') {
            let value = self.text[start..end].to_owned();
            self.index = end + 1;
            return Ok(value);
        }
        self.index = start;
        self.string_escaped()
    }

    // Object keys are stored as shared strings: build the Rc from the byte
    // range directly instead of allocating a String first.
    fn string_key(&mut self) -> Result<std::rc::Rc<str>, String> {
        if !self.take(b'"') {
            return Err(self.fail("Expected double-quoted property name"));
        }
        let start = self.index;
        let end = purust_json_plain_end(self.bytes, start);
        if self.bytes.get(end) == Some(&b'"') {
            let key: std::rc::Rc<str> = std::rc::Rc::from(&self.text[start..end]);
            self.index = end + 1;
            return Ok(key);
        }
        self.index = start;
        Ok(std::rc::Rc::from(self.string_escaped()?))
    }

    fn string_escaped(&mut self) -> Result<String, String> {
        self.string_escaped_into(String::new())
    }

    fn string_escaped_into(&mut self, mut result: String) -> Result<String, String> {
        loop {
            let Some(byte) = self.peek() else {
                return Err(self.fail("Unterminated string"));
            };
            match byte {
                b'"' => {
                    self.index += 1;
                    return Ok(result);
                }
                0..=0x1f => return Err(self.fail("Bad control character in string literal")),
                b'\\' => {
                    self.index += 1;
                    let Some(escape) = self.peek() else {
                        return Err(self.fail("Unterminated string"));
                    };
                    self.index += 1;
                    match escape {
                        b'"' | b'/' | b'\\' => result.push(escape as char),
                        b'b' => result.push('\u{8}'),
                        b'f' => result.push('\u{c}'),
                        b'n' => result.push('\n'),
                        b'r' => result.push('\r'),
                        b't' => result.push('\t'),
                        b'u' => {
                            let mut code: u16 = 0;
                            for _ in 0..4 {
                                let digit = match self.peek() {
                                    Some(c @ b'0'..=b'9') => c - b'0',
                                    Some(c @ b'A'..=b'F') => c - b'A' + 10,
                                    Some(c @ b'a'..=b'f') => c - b'a' + 10,
                                    _ => return Err(self.fail("Bad Unicode escape")),
                                };
                                self.index += 1;
                                code = code * 16 + digit as u16;
                            }
                            // Never normalize a pair or replace a lone
                            // surrogate: store the unit as-is.
                            result.push(purust_core::purust_char_from_code_unit(code));
                        }
                        _ => return Err(self.fail("Bad escaped character")),
                    }
                }
                _ => {
                    // The delimiter/control bytes are ASCII, hence these
                    // offsets remain UTF-8 boundaries in the encoded UTF-16
                    // string. Copy a whole plain run without normalizing it.
                    let end = purust_json_plain_end(self.bytes, self.index);
                    result.push_str(&self.text[self.index..end]);
                    self.index = end;
                }
            }
        }
    }

    fn number_spelling(&mut self) -> Result<&str, String> {
        let start = self.index;
        self.take(b'-');
        if !self.take(b'0') {
            if !matches!(self.peek(), Some(b'1'..=b'9')) {
                return Err(self.fail("Invalid number"));
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.index += 1;
            }
        }
        if self.take(b'.') {
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(self.fail("Unterminated fractional number"));
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.index += 1;
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.index += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.index += 1;
            }
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(self.fail("Exponent part is missing a number"));
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.index += 1;
            }
        }
        Ok(&self.text[start..self.index])
    }

    #[inline(always)]
    fn skip_number(&mut self) -> bool {
        let bytes = self.bytes;
        let len = bytes.len();
        let mut i = self.index;
        if i < len && bytes[i] == b'-' {
            i += 1;
        }
        if i >= len {
            return false;
        }
        if bytes[i] == b'0' {
            i += 1;
        } else if bytes[i].is_ascii_digit() {
            i += 1;
            while i < len && bytes[i].is_ascii_digit() {
                i += 1;
            }
        } else {
            return false;
        }
        if i < len && bytes[i] == b'.' {
            i += 1;
            if i >= len || !bytes[i].is_ascii_digit() {
                return false;
            }
            i += 1;
            while i < len && bytes[i].is_ascii_digit() {
                i += 1;
            }
        }
        if i < len && (bytes[i] == b'e' || bytes[i] == b'E') {
            i += 1;
            if i < len && (bytes[i] == b'+' || bytes[i] == b'-') {
                i += 1;
            }
            if i >= len || !bytes[i].is_ascii_digit() {
                return false;
            }
            i += 1;
            while i < len && bytes[i].is_ascii_digit() {
                i += 1;
            }
        }
        self.index = i;
        true
    }

    fn number(&mut self) -> Result<crate::UnknownType, String> {
        let spelling = self.number_spelling()?;
        if let Some(number) = purust_json_fast_f64(spelling) {
            return Ok(crate::Value::Number(number));
        }
        let parsed = spelling.parse::<f64>().ok();
        // JSON.parse uses IEEE-754 even for integers, including overflow and -0.
        match parsed {
            Some(number) => Ok(crate::Value::Number(number)),
            None => Err(self.fail("Invalid number")),
        }
    }

    fn property(&mut self) -> Result<std::rc::Rc<str>, String> {
        self.whitespace();
        let key = self.string_key()?;
        self.whitespace();
        if !self.take(b':') {
            return Err(self.fail("Expected ':' after property name"));
        }
        Ok(key)
    }

    fn parse(mut self) -> Result<crate::UnknownType, String> {
        // An explicit stack avoids aborting the process on deeply nested input.
        let mut stack = Vec::new();
        loop {
            self.whitespace();
            let mut value = match self.peek() {
                Some(b'"') => crate::Value::String(self.string()?),
                Some(b'-' | b'0'..=b'9') => self.number()?,
                Some(b'n' | b't' | b'f') => {
                    let (literal, value): (&[u8], crate::UnknownType) = match self.peek() {
                        Some(b'n') => (b"null", crate::Value::Null),
                        Some(b't') => (b"true", crate::Value::Bool(true)),
                        _ => (b"false", crate::Value::Bool(false)),
                    };
                    if self.bytes[self.index..].starts_with(literal) {
                        self.index += literal.len();
                    } else {
                        for &expected in literal {
                            if !self.take(expected) {
                                return Err(self.fail("Unexpected token"));
                            }
                        }
                    }
                    value
                }
                Some(b'[') => {
                    self.index += 1;
                    self.whitespace();
                    if !self.take(b']') {
                        stack.push(PurustJsonFrame::Array(Vec::new()));
                        continue;
                    }
                    crate::Value::EmptyArray
                }
                Some(b'{') => {
                    self.index += 1;
                    self.whitespace();
                    if !self.take(b'}') {
                        let key = self.property()?;
                        stack.push(PurustJsonFrame::Object(
                            purust_core::RecordFields::new(),
                            key,
                        ));
                        continue;
                    }
                    crate::Value::Class(Rc::new(Rc::new(Purs_Foreign_Object::Object::empty())))
                }
                None => return Err(self.fail("Unexpected end of JSON input")),
                _ => return Err(self.fail("Unexpected token")),
            };
            loop {
                self.whitespace();
                value = match stack.last_mut() {
                    None => {
                        if self.peek().is_some() {
                            return Err(self.fail("Unexpected non-whitespace character after JSON"));
                        }
                        return Ok(value);
                    }
                    Some(PurustJsonFrame::Array(values)) => {
                        values.push(value);
                        if self.take(b',') {
                            break;
                        }
                        if !self.take(b']') {
                            return Err(self.fail("Expected ',' or ']' after array element"));
                        }
                        let Some(PurustJsonFrame::Array(values)) = stack.pop() else {
                            unreachable!()
                        };
                        crate::mk_array(values)
                    }
                    Some(PurustJsonFrame::Object(fields, key)) => {
                        fields.insert_shared(std::mem::take(key), value);
                        if self.take(b',') {
                            *key = self.property()?;
                            break;
                        }
                        if !self.take(b'}') {
                            return Err(self.fail("Expected ',' or '}' after property value"));
                        }
                        let Some(PurustJsonFrame::Object(fields, _)) = stack.pop() else {
                            unreachable!()
                        };
                        crate::Value::Class(Rc::new(Rc::new(
                            Purs_Foreign_Object::Object::from_entries_shared(fields.into_entries_shared()),
                        )))
                    }
                };
            }
        }
    }
}

pub fn purust_json_parse_text(text: &str) -> Result<crate::UnknownType, String> {
    PurustJsonParser {
        bytes: text.as_bytes(),
        text,
        index: 0,
    }
    .parse()
}

// Eight independent byte lanes: only quote, backslash and controls terminate
// a plain run. High UTF-8 bytes of the internal UTF-16 encoding are copied as
// opaque bytes. Safe slice loads never read past the input, including tails.
#[inline(always)]
fn purust_json_plain_end(bytes: &[u8], mut index: usize) -> usize {
    const ONES: u64 = 0x0101010101010101;
    const HIGH: u64 = 0x8080808080808080;
    while index + 8 <= bytes.len() {
        let word = u64::from_ne_bytes(bytes[index..index + 8].try_into().unwrap());
        let quote = word ^ (ONES * b'"' as u64);
        let slash = word ^ (ONES * b'\\' as u64);
        let special = (quote.wrapping_sub(ONES) & !quote)
            | (slash.wrapping_sub(ONES) & !slash)
            | (word.wrapping_sub(ONES * 0x20) & !word);
        let hit = special & HIGH;
        if hit != 0 {
            #[cfg(target_endian = "little")]
            {
                return index + (hit.trailing_zeros() as usize >> 3);
            }
            #[cfg(not(target_endian = "little"))]
            {
                break;
            }
        }
        index += 8;
    }
    while let Some(&byte) = bytes.get(index) {
        if byte < 0x20 || byte == b'"' || byte == b'\\' { break; }
        index += 1;
    }
    index
}

#[cfg(test)]
mod purust_json_scan_tests {
    #[test]
    fn every_byte_at_every_lane_and_tail_matches_scalar_scanning() {
        for start in 0..16 {
            for length in 0..40 {
                for lane in 0..length {
                    for byte in 0..=255u8 {
                        let mut input = vec![0xaa; start + length];
                        input[start + lane] = byte;
                        let expected = (start..input.len()).find(|&index| {
                            let b = input[index]; b < 0x20 || b == b'"' || b == b'\\'
                        }).unwrap_or(input.len());
                        assert_eq!(super::purust_json_plain_end(&input, start), expected);
                    }
                }
            }
        }
        // Multiple specials and near-matches exercise cross-lane borrow,
        // including chunk boundaries and high bytes in UTF-16 storage.
        let alphabet = [0, 1, 0x1f, 0x20, 0x21, b'"', b'#', b'\\', b']', 0x7f, 0x80, 0xff];
        let mut seed = 0x51ca77e5u32;
        for length in 0..128 {
            for _ in 0..128 {
                let input: Vec<_> = (0..length).map(|_| {
                    seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    alphabet[seed as usize % alphabet.len()]
                }).collect();
                for start in 0..=input.len() {
                    let expected = (start..input.len()).find(|&index| {
                        let b = input[index]; b < 0x20 || b == b'"' || b == b'\\'
                    }).unwrap_or(input.len());
                    assert_eq!(super::purust_json_plain_end(&input, start), expected);
                }
            }
        }
        for sample in [
            "0", "-0", "0.0", "-0.0", "-0.000", "1", "-1", "42", "19.99", "0.1", "0.2", "0.3",
            "123456789012345", "-123456789012345", "123456789012.345", "0.00000000000001",
            "999999999999999", "0.12345678901234", "-0.000125", "1000.000000",
        ] {
            let fast = super::purust_json_fast_f64(sample).expect(sample);
            let std_val: f64 = sample.parse().unwrap();
            assert_eq!(fast.to_bits(), std_val.to_bits(), "fast_f64 mismatch on {}", sample);
        }
        for fallback in ["1234567890123456", "1e10", "1.5E-3", "0.0000000000000001"] {
            assert!(super::purust_json_fast_f64(fallback).is_none(), "expected fallback on {}", fallback);
        }
    }
}

// Validated, call-local offset tape for compiler-generated decoders. It never
// escapes as Json. Final strings own their storage, and failures use the
// ordinary parser/decoder to preserve its exact diagnostics. The bounded
// recursive scanner declines deep input; the ordinary parser is iterative.
const PURUST_JSON_ESCAPED: u32 = 1 << 31;

#[derive(Clone, Copy, Default)]
struct PurustJsonToken { start: u32, end: u32, next: u32 }

pub struct PurustJsonDocument<'a> {
    text: &'a str,
    tokens: Vec<PurustJsonToken>,
}

#[derive(Clone, Copy)]
pub struct PurustJsonCursor<'a> {
    document: &'a PurustJsonDocument<'a>,
    index: usize,
}

#[derive(Clone, Copy, Default)]
struct PurustJsonFrameIdx {
    parent_idx: u32,
    aux: u32,
    is_object: bool,
}

#[inline(always)]
fn purust_json_skip_ws(bytes: &[u8], mut pos: usize) -> usize {
    let len = bytes.len();
    if pos < len && bytes[pos] > b' ' {
        return pos;
    }
    while pos < len {
        let b = bytes[pos];
        if b > b' ' || !matches!(b, b' ' | b'\n' | b'\r' | b'\t') {
            break;
        }
        pos += 1;
    }
    pos
}

#[cold]
#[inline(never)]
fn purust_json_scan_string_slow(
    bytes: &[u8],
    start: usize,
    mut pos: usize,
    tokens: &mut Vec<PurustJsonToken>,
) -> Option<usize> {
    let mut escaped = false;
    loop {
        let &byte = bytes.get(pos)?;
        pos += 1;
        match byte {
            b'"' => {
                let index = tokens.len();
                tokens.push(PurustJsonToken {
                    start: start as u32,
                    end: pos as u32 | if escaped { PURUST_JSON_ESCAPED } else { 0 },
                    next: (index + 1) as u32,
                });
                return Some(pos);
            }
            0..=0x1f => return None,
            b'\\' => {
                escaped = true;
                let &escape = bytes.get(pos)?;
                pos += 1;
                match escape {
                    b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't' => {}
                    b'u' => {
                        let hex = bytes.get(pos..pos + 4)?;
                        if !hex.iter().all(|b| b.is_ascii_hexdigit()) {
                            return None;
                        }
                        pos += 4;
                    }
                    _ => return None,
                }
            }
            _ => {}
        }
        pos = purust_json_plain_end(bytes, pos);
    }
}

#[cold]
#[inline(never)]
fn purust_json_skip_number_slow(bytes: &[u8], mut i: usize) -> Option<usize> {
    let len = bytes.len();
    if i < len && bytes[i] == b'.' {
        i += 1;
        if i >= len || bytes[i].wrapping_sub(b'0') >= 10 {
            return None;
        }
        i += 1;
        while i < len && bytes[i].wrapping_sub(b'0') < 10 {
            i += 1;
        }
    }
    if i < len && (bytes[i] == b'e' || bytes[i] == b'E') {
        i += 1;
        if i < len && (bytes[i] == b'+' || bytes[i] == b'-') {
            i += 1;
        }
        if i >= len || bytes[i].wrapping_sub(b'0') >= 10 {
            return None;
        }
        i += 1;
        while i < len && bytes[i].wrapping_sub(b'0') < 10 {
            i += 1;
        }
    }
    Some(i)
}

#[inline(always)]
fn purust_json_skip_number_fast(bytes: &[u8], mut i: usize) -> Option<usize> {
    let len = bytes.len();
    if i < len && bytes[i] == b'-' {
        i += 1;
    }
    if i >= len {
        return None;
    }
    let b = bytes[i];
    if b == b'0' {
        i += 1;
    } else if b.wrapping_sub(b'1') < 9 {
        i += 1;
        while i < len && bytes[i].wrapping_sub(b'0') < 10 {
            i += 1;
        }
    } else {
        return None;
    }
    if i < len {
        let nb = bytes[i];
        if nb == b'.' || (nb | 0x20) == b'e' {
            return purust_json_skip_number_slow(bytes, i);
        }
    }
    Some(i)
}

impl<'a> PurustJsonDocument<'a> {
    pub fn parse(text: &'a str) -> Option<Self> {
        let bytes = text.as_bytes();
        let len = bytes.len();
        if len >= PURUST_JSON_ESCAPED as usize {
            return None;
        }
        let mut tokens: Vec<PurustJsonToken> = Vec::with_capacity(len / 5 + 16);
        let mut frames = [PurustJsonFrameIdx::default(); 128];
        let mut depth: usize = 0;
        let mut pos: usize = 0;

        'value: loop {
            pos = purust_json_skip_ws(bytes, pos);
            if pos >= len {
                return None;
            }
            let first = bytes[pos];
            match first {
                b'"' => {
                    let start = pos;
                    let end = purust_json_plain_end(bytes, start + 1);
                    if end < len && bytes[end] == b'"' {
                        pos = end + 1;
                        let index = tokens.len() as u32;
                        tokens.push(PurustJsonToken {
                            start: start as u32,
                            end: pos as u32,
                            next: index + 1,
                        });
                    } else {
                        pos = purust_json_scan_string_slow(bytes, start, end, &mut tokens)?;
                    }
                }
                b'{' => {
                    if depth >= 128 {
                        return None;
                    }
                    let parent_idx = tokens.len() as u32;
                    tokens.push(PurustJsonToken { start: pos as u32, end: 0, next: 0 });
                    pos = purust_json_skip_ws(bytes, pos + 1);
                    if pos < len && bytes[pos] == b'}' {
                        pos += 1;
                        let next_idx = tokens.len() as u32;
                        tokens[parent_idx as usize].next = next_idx;
                    } else {
                        if pos >= len || bytes[pos] != b'"' {
                            return None;
                        }
                        let key_idx = tokens.len() as u32;
                        let kstart = pos;
                        let kend = purust_json_plain_end(bytes, kstart + 1);
                        if kend < len && bytes[kend] == b'"' {
                            pos = kend + 1;
                            tokens.push(PurustJsonToken {
                                start: kstart as u32,
                                end: pos as u32,
                                next: 0,
                            });
                        } else {
                            pos = purust_json_scan_string_slow(bytes, kstart, kend, &mut tokens)?;
                            tokens[key_idx as usize].next = 0;
                        }
                        pos = purust_json_skip_ws(bytes, pos);
                        if pos >= len || bytes[pos] != b':' {
                            return None;
                        }
                        pos += 1;
                        frames[depth] = PurustJsonFrameIdx {
                            parent_idx,
                            aux: key_idx,
                            is_object: true,
                        };
                        depth += 1;
                        continue 'value;
                    }
                }
                b'[' => {
                    if depth >= 128 {
                        return None;
                    }
                    let parent_idx = tokens.len() as u32;
                    tokens.push(PurustJsonToken { start: pos as u32, end: 0, next: 0 });
                    pos = purust_json_skip_ws(bytes, pos + 1);
                    if pos < len && bytes[pos] == b']' {
                        pos += 1;
                        let next_idx = tokens.len() as u32;
                        tokens[parent_idx as usize].next = next_idx;
                    } else {
                        frames[depth] = PurustJsonFrameIdx {
                            parent_idx,
                            aux: 0,
                            is_object: false,
                        };
                        depth += 1;
                        continue 'value;
                    }
                }
                b'-' | b'0'..=b'9' => {
                    let start = pos;
                    pos = purust_json_skip_number_fast(bytes, start)?;
                    let index = tokens.len() as u32;
                    tokens.push(PurustJsonToken {
                        start: start as u32,
                        end: pos as u32,
                        next: index + 1,
                    });
                }
                b't' => {
                    if pos + 4 > len || &bytes[pos..pos + 4] != b"true" {
                        return None;
                    }
                    let start = pos;
                    pos += 4;
                    let index = tokens.len() as u32;
                    tokens.push(PurustJsonToken {
                        start: start as u32,
                        end: pos as u32,
                        next: index + 1,
                    });
                }
                b'f' => {
                    if pos + 5 > len || &bytes[pos..pos + 5] != b"false" {
                        return None;
                    }
                    let start = pos;
                    pos += 5;
                    let index = tokens.len() as u32;
                    tokens.push(PurustJsonToken {
                        start: start as u32,
                        end: pos as u32,
                        next: index + 1,
                    });
                }
                b'n' => {
                    if pos + 4 > len || &bytes[pos..pos + 4] != b"null" {
                        return None;
                    }
                    let start = pos;
                    pos += 4;
                    let index = tokens.len() as u32;
                    tokens.push(PurustJsonToken {
                        start: start as u32,
                        end: pos as u32,
                        next: index + 1,
                    });
                }
                _ => return None,
            }

            loop {
                if depth == 0 {
                    pos = purust_json_skip_ws(bytes, pos);
                    if pos != len {
                        return None;
                    }
                    return Some(Self { text, tokens });
                }
                pos = purust_json_skip_ws(bytes, pos);
                if pos >= len {
                    return None;
                }
                let f = &mut frames[depth - 1];
                let b = bytes[pos];
                if f.is_object {
                    if b == b',' {
                        pos = purust_json_skip_ws(bytes, pos + 1);
                        if pos >= len || bytes[pos] != b'"' {
                            return None;
                        }
                        let key_idx = tokens.len() as u32;
                        let kstart = pos;
                        let kend = purust_json_plain_end(bytes, kstart + 1);
                        if kend < len && bytes[kend] == b'"' {
                            pos = kend + 1;
                            tokens.push(PurustJsonToken {
                                start: kstart as u32,
                                end: pos as u32,
                                next: f.aux,
                            });
                        } else {
                            pos = purust_json_scan_string_slow(bytes, kstart, kend, &mut tokens)?;
                            tokens[key_idx as usize].next = f.aux;
                        }
                        f.aux = key_idx;
                        pos = purust_json_skip_ws(bytes, pos);
                        if pos >= len || bytes[pos] != b':' {
                            return None;
                        }
                        pos += 1;
                        continue 'value;
                    } else if b == b'}' {
                        pos += 1;
                        let parent = f.parent_idx as usize;
                        let last_key = f.aux;
                        let next_idx = tokens.len() as u32;
                        let t = &mut tokens[parent];
                        t.end = last_key;
                        t.next = next_idx;
                        depth -= 1;
                    } else {
                        return None;
                    }
                } else {
                    f.aux += 1;
                    if b == b',' {
                        pos += 1;
                        continue 'value;
                    } else if b == b']' {
                        pos += 1;
                        let parent = f.parent_idx as usize;
                        let count = f.aux;
                        let next_idx = tokens.len() as u32;
                        let t = &mut tokens[parent];
                        t.end = count;
                        t.next = next_idx;
                        depth -= 1;
                    } else {
                        return None;
                    }
                }
            }
        }
    }
    pub fn root(&self) -> PurustJsonCursor<'_> { PurustJsonCursor { document: self, index: 0 } }
}

impl<'a> PurustJsonCursor<'a> {
    #[inline(always)]
    pub fn kind(self) -> u8 { self.document.text.as_bytes()[self.document.tokens[self.index].start as usize] }
    #[inline(always)]
    fn string(self) -> Option<std::borrow::Cow<'a, str>> {
        if self.kind() != b'"' { return None; }
        let token = self.document.tokens[self.index];
        if token.end & PURUST_JSON_ESCAPED == 0 {
            return Some(std::borrow::Cow::Borrowed(&self.document.text[token.start as usize + 1..token.end as usize - 1]));
        }
        self.string_escaped(token)
    }
    #[cold]
    fn string_escaped(self, token: PurustJsonToken) -> Option<std::borrow::Cow<'a, str>> {
        let mut parser = PurustJsonParser { text: self.document.text, bytes: self.document.text.as_bytes(), index: token.start as usize + 1 };
        // Every escape expands to at most its encoded spelling's byte length.
        // The validated tape supplies the bound without another string scan.
        let capacity = (token.end & !PURUST_JSON_ESCAPED) as usize - parser.index - 1;
        Some(std::borrow::Cow::Owned(parser.string_escaped_into(String::with_capacity(capacity)).ok()?))
    }
    #[inline(always)]
    pub fn as_string(self) -> Option<String> {
        let token = self.document.tokens[self.index];
        if self.document.text.as_bytes()[token.start as usize] != b'"' { return None; }
        if token.end & PURUST_JSON_ESCAPED == 0 {
            return Some(self.document.text[token.start as usize + 1..token.end as usize - 1].to_owned());
        }
        Some(self.string_escaped(token)?.into_owned())
    }
    #[inline(always)]
    pub fn as_bool(self) -> Option<bool> {
        match self.kind() {
            b't' => Some(true),
            b'f' => Some(false),
            _ => None,
        }
    }
    #[inline(always)]
    pub fn as_f64(self) -> Option<f64> {
        let token = self.document.tokens[self.index];
        let bytes = self.document.text.as_bytes();
        if !matches!(bytes[token.start as usize], b'-' | b'0'..=b'9') { return None; }
        let slice = &bytes[token.start as usize..token.end as usize];
        if let Some(number) = purust_json_fast_f64_bytes(slice) { return Some(number); }
        self.document.text[token.start as usize..token.end as usize].parse::<f64>().ok()
    }
    #[inline(always)]
    pub fn scalar(self, kind: &str) -> Option<crate::UnknownType> {
        match kind {
            "String" => Some(crate::Value::String(self.as_string()?)),
            "Boolean" => Some(crate::Value::Bool(self.as_bool()?)),
            "Number" => Some(crate::Value::Number(self.as_f64()?)),
            "Int" => Some(crate::Value::Int(self.as_i64()?)),
            // Escaping Json subtrees keep ordinary materialization and aliases.
            _ => None,
        }
    }
    #[inline(always)]
    pub fn as_str_cow(self) -> Option<std::borrow::Cow<'a, str>> {
        self.string()
    }
    #[inline(always)]
    pub fn as_i64(self) -> Option<i64> {
        let token = self.document.tokens[self.index];
        let bytes = self.document.text.as_bytes();
        if !matches!(bytes[token.start as usize], b'-' | b'0'..=b'9') { return None; }
        let slice = &bytes[token.start as usize..token.end as usize];
        if let Some(integer) = purust_json_small_int_bytes(slice) { return Some(integer); }
        let number = self.document.text[token.start as usize..token.end as usize].parse::<f64>().ok()?;
        if number.is_finite() && number.fract() == 0.0 && (-2147483648.0..=2147483647.0).contains(&number) {
            Some(number as i64)
        } else { None }
    }
    #[inline(always)]
    pub fn for_each_field<F>(self, mut f: F) -> Option<()>
    where
        F: FnMut(&str, PurustJsonCursor<'a>),
    {
        if self.kind() != b'{' { return None; }
        let tokens = &self.document.tokens;
        let text = self.document.text;
        let mut at = tokens[self.index].end as usize;
        while at != 0 {
            let tok = tokens[at];
            let val = Self { document: self.document, index: at + 1 };
            if tok.end & PURUST_JSON_ESCAPED == 0 {
                let key = &text[tok.start as usize + 1..tok.end as usize - 1];
                f(key, val);
            } else {
                let key = Self { document: self.document, index: at }.string()?;
                f(key.as_ref(), val);
            }
            at = tok.next as usize;
        }
        Some(())
    }
    #[inline(always)]
    pub fn for_each_field_bytes<F>(self, mut f: F) -> Option<()>
    where
        F: FnMut(&[u8], PurustJsonCursor<'a>),
    {
        if self.kind() != b'{' { return None; }
        let tokens = &self.document.tokens;
        let bytes = self.document.text.as_bytes();
        let mut at = tokens[self.index].end as usize;
        while at != 0 {
            let tok = tokens[at];
            let val = Self { document: self.document, index: at + 1 };
            if tok.end & PURUST_JSON_ESCAPED == 0 {
                let key = &bytes[tok.start as usize + 1..tok.end as usize - 1];
                f(key, val);
            } else {
                let key = Self { document: self.document, index: at }.string()?;
                f(key.as_bytes(), val);
            }
            at = tok.next as usize;
        }
        Some(())
    }
    #[inline(always)]
    pub fn raw_flat_array_bytes(self) -> Option<&'a [u8]> {
        let tok = self.document.tokens[self.index];
        let bytes = self.document.text.as_bytes();
        if bytes[tok.start as usize] != b'[' { return None; }
        let end_idx = tok.next as usize;
        if end_idx <= self.index + 1 { return None; }
        let last_end = (self.document.tokens[end_idx - 1].end & !PURUST_JSON_ESCAPED) as usize;
        if last_end <= tok.start as usize || last_end > bytes.len() { return None; }
        Some(&bytes[tok.start as usize..last_end])
    }
    #[inline(always)]
    pub fn string_eq(&self, value: &str) -> Option<bool> {
        let token = self.document.tokens[self.index];
        let bytes = self.document.text.as_bytes();
        if bytes[token.start as usize] != b'"' { return None; }
        if token.end & PURUST_JSON_ESCAPED == 0 {
            return Some(&bytes[token.start as usize + 1..token.end as usize - 1] == value.as_bytes());
        }
        Some(self.string_escaped(token)?.as_ref() == value)
    }
    #[inline]
    pub fn fields<const N: usize>(self, keys: [&str; N]) -> Option<[Option<Self>; N]> {
        if self.kind() != b'{' { return None; }
        let mut fields = [None; N];
        let mut remaining = N;
        let tokens = &self.document.tokens;
        let bytes = self.document.text.as_bytes();
        let mut at = tokens[self.index].end as usize;
        while at != 0 && remaining != 0 {
            let tok = tokens[at];
            if tok.end & PURUST_JSON_ESCAPED == 0 {
                let key = &bytes[tok.start as usize + 1..tok.end as usize - 1];
                for slot in 0..N {
                    if fields[slot].is_none() && keys[slot].as_bytes() == key {
                        fields[slot] = Some(Self { document: self.document, index: at + 1 });
                        remaining -= 1;
                        break;
                    }
                }
            } else {
                let key = Self { document: self.document, index: at }.string()?;
                let key_ref = key.as_ref();
                for slot in 0..N {
                    if fields[slot].is_none() && keys[slot] == key_ref {
                        // Reverse traversal gives the last normalized spelling of a key.
                        fields[slot] = Some(Self { document: self.document, index: at + 1 });
                        remaining -= 1;
                        break;
                    }
                }
            }
            at = tok.next as usize;
        }
        Some(fields)
    }
    #[inline(always)]
    pub fn array(self) -> Option<PurustJsonCursorItems<'a>> {
        if self.kind() != b'[' { return None; }
        Some(PurustJsonCursorItems { cursor: Self { index: self.index + 1, ..self }, remaining: self.document.tokens[self.index].end as usize })
    }
    /// Materialize a validated subtree into the ordinary boxed JSON
    /// representation. Compiler FFI uses this for cold fields that keep their
    /// generated decoders; the result is built exactly like
    /// `purust_json_parse_text` builds it: object entries in document order
    /// through `from_entries_shared` (duplicates keep the last value), numbers
    /// as `Value::Number`, strings in the encoded UTF-16 domain, arrays as
    /// shared vectors.
    pub fn materialize(self) -> Option<crate::UnknownType> {
        match self.kind() {
            b'"' => Some(crate::Value::String(self.string()?.into_owned())),
            b'{' => {
                let mut entries: Vec<(std::rc::Rc<str>, crate::UnknownType)> = Vec::new();
                // Key.next walks the object backwards from its last key.
                let mut at = self.document.tokens[self.index].end as usize;
                while at != 0 {
                    let key = Self { document: self.document, index: at }.string()?;
                    let value = Self { document: self.document, index: at + 1 }.materialize()?;
                    entries.push((std::rc::Rc::from(key.as_ref()), value));
                    at = self.document.tokens[at].next as usize;
                }
                entries.reverse();
                Some(crate::Value::Class(std::rc::Rc::new(std::rc::Rc::new(
                    Purs_Foreign_Object::Object::from_entries_shared(entries),
                ))))
            }
            b'[' => {
                let items = self.array()?;
                let mut values = Vec::with_capacity(items.len());
                for item in items { values.push(item.materialize()?); }
                Some(crate::mk_array(values))
            }
            b't' => Some(crate::Value::Bool(true)),
            b'f' => Some(crate::Value::Bool(false)),
            b'n' => Some(crate::Value::Null),
            _ => Some(self.scalar("Number")?),
        }
    }
}

pub struct PurustJsonCursorItems<'a> { cursor: PurustJsonCursor<'a>, remaining: usize }
impl<'a> std::iter::Iterator for PurustJsonCursorItems<'a> {
    type Item = PurustJsonCursor<'a>;
    #[inline(always)]
    fn next(&mut self) -> Option<Self::Item> {
        if self.remaining == 0 { return None; }
        let cursor = self.cursor;
        self.cursor.index = cursor.document.tokens[cursor.index].next as usize;
        self.remaining -= 1;
        Some(cursor)
    }
    #[inline(always)]
    fn size_hint(&self) -> (usize, Option<usize>) { (self.remaining, Some(self.remaining)) }
}
impl std::iter::ExactSizeIterator for PurustJsonCursorItems<'_> {}

// Exact IEEE-754 fast path for validated plain decimal spellings with <= 15
// total digits and no exponent: both mantissa (< 10^15 < 2^53) and 10^frac
// (frac <= 15 <= 22) are exact in f64, so one IEEE-754 division produces the
// exact correctly-rounded result (including -0.0).
#[inline(always)]
fn purust_json_fast_f64(spelling: &str) -> Option<f64> {
    purust_json_fast_f64_bytes(spelling.as_bytes())
}

#[inline(always)]
fn purust_json_fast_f64_bytes(bytes: &[u8]) -> Option<f64> {
    const POW10: [f64; 16] = [
        1e0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7,
        1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15,
    ];
    let mut i = 0;
    let negative = if bytes.first() == Some(&b'-') { i = 1; true } else { false };
    let mut mant: u64 = 0;
    let mut digits: usize = 0;
    let mut frac: usize = 0;
    let mut seen_dot = false;
    while i < bytes.len() {
        let b = bytes[i];
        if b.wrapping_sub(b'0') < 10 {
            digits += 1;
            if digits > 15 { return None; }
            mant = mant * 10 + (b - b'0') as u64;
            if seen_dot { frac += 1; }
        } else if b == b'.' && !seen_dot {
            seen_dot = true;
        } else {
            return None;
        }
        i += 1;
    }
    if digits == 0 { return None; }
    let val = if frac == 0 { mant as f64 } else { (mant as f64) / POW10[frac] };
    Some(if negative { -val } else { val })
}

// Only already-validated, plain decimal Int spellings take this path. Decimal
// points, exponents and all other cases retain the ordinary IEEE-754 conversion
// and range check (including values which round to an integral Number).
#[inline(always)]
fn purust_json_small_int(spelling: &str) -> Option<i64> {
    purust_json_small_int_bytes(spelling.as_bytes())
}

#[inline(always)]
fn purust_json_small_int_bytes(bytes: &[u8]) -> Option<i64> {
    let negative = bytes.first() == Some(&b'-');
    let digits = if negative { &bytes[1..] } else { bytes };
    if digits.is_empty() || digits.len() > 10 { return None; }
    let mut magnitude: i64 = 0;
    for &byte in digits {
        let d = byte.wrapping_sub(b'0');
        if d >= 10 { return None; }
        magnitude = magnitude * 10 + d as i64;
    }
    let value = if negative { -magnitude } else { magnitude };
    (-2147483648..=2147483647).contains(&value).then_some(value)
}

// ---------------------------------------------------------------------------
// Canonical JSON and SHA-256 for the benchmark oracle. The canonical form
// matches Go's `json.Marshal` and the JavaScript driver: sorted keys and the
// HTML/line-separator escapes.

fn purust_canonical_string(value: &str) -> String {
    purust_json_quote(value)
        .replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('&', "\\u0026")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029")
}

fn purust_canonical_value(value: &crate::UnknownType) -> String {
    match value.resolve() {
        crate::Value::Null => "null".into(),
        crate::Value::Int(n) => n.to_string(),
        crate::Value::Number(n) => purust_json_number(*n),
        crate::Value::Bool(b) => b.to_string(),
        crate::Value::String(s) => purust_canonical_string(s),
        crate::Value::SharedString(s) => purust_canonical_string(s.as_str()),
        crate::Value::Char(c) => purust_canonical_string(&c.to_string()),
        crate::Value::Int32Array(values) => format!(
            "[{}]",
            values.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(",")
        ),
        crate::Value::IntArray(values) => format!(
            "[{}]",
            values.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(",")
        ),
        crate::Value::NumberArray(values) => format!(
            "[{}]",
            values.iter().map(|n| purust_json_number(*n)).collect::<Vec<_>>().join(",")
        ),
        crate::Value::NativeArray(_) => format!("[{}]", value.array_iter()
            .map(|item| purust_canonical_value(&item)).collect::<Vec<_>>().join(",")),
        crate::Value::EmptyArray => "[]".into(),
        crate::Value::Array(values) => format!(
            "[{}]",
            values
                .iter()
                .map(purust_canonical_value)
                .collect::<Vec<_>>()
                .join(",")
        ),
        crate::Value::Class(native) => match native.downcast_ref::<Rc<Purs_Foreign_Object::Object>>() {
            Some(object) => {
                let mut entries = object.entries();
                entries.sort_by(|(left, _), (right, _)| left.cmp(right));
                let parts: Vec<_> = entries
                    .into_iter()
                    .map(|(key, value)| {
                        format!("{}:{}", purust_canonical_string(&key), purust_canonical_value(&value))
                    })
                    .collect();
                format!("{{{}}}", parts.join(","))
            }
            None => panic!("Data.Argonaut.Core: canonical form of an unsupported value"),
        },
        _ => panic!("Data.Argonaut.Core: canonical form of a non-JSON value"),
    }
}

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

fn purust_sha256_hex(input: &[u8]) -> String {
    let mut state: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut message = input.to_vec();
    let bit_length = (input.len() as u64) * 8;
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&bit_length.to_be_bytes());
    for chunk in message.chunks(64) {
        let mut schedule = [0u32; 64];
        for (index, word) in chunk.chunks(4).enumerate() {
            schedule[index] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for index in 16..64 {
            let s0 = schedule[index - 15].rotate_right(7)
                ^ schedule[index - 15].rotate_right(18)
                ^ (schedule[index - 15] >> 3);
            let s1 = schedule[index - 2].rotate_right(17)
                ^ schedule[index - 2].rotate_right(19)
                ^ (schedule[index - 2] >> 10);
            schedule[index] = schedule[index - 16]
                .wrapping_add(s0)
                .wrapping_add(schedule[index - 7])
                .wrapping_add(s1);
        }
        let mut working = state;
        for index in 0..64 {
            let s1 = working[4].rotate_right(6) ^ working[4].rotate_right(11) ^ working[4].rotate_right(25);
            let choice = (working[4] & working[5]) ^ (!working[4] & working[6]);
            let temp1 = working[7]
                .wrapping_add(s1)
                .wrapping_add(choice)
                .wrapping_add(SHA256_K[index])
                .wrapping_add(schedule[index]);
            let s0 = working[0].rotate_right(2) ^ working[0].rotate_right(13) ^ working[0].rotate_right(22);
            let majority = (working[0] & working[1]) ^ (working[0] & working[2]) ^ (working[1] & working[2]);
            let temp2 = s0.wrapping_add(majority);
            working[7] = working[6];
            working[6] = working[5];
            working[5] = working[4];
            working[4] = working[3].wrapping_add(temp1);
            working[3] = working[2];
            working[2] = working[1];
            working[1] = working[0];
            working[0] = temp1.wrapping_add(temp2);
        }
        for index in 0..8 {
            state[index] = state[index].wrapping_add(working[index]);
        }
    }
    state.iter().map(|word| format!("{:08x}", word)).collect()
}

pub fn purust_canonical_hash(text: &str) -> String {
    match purust_json_parse_text(text) {
        Ok(value) => {
            // The canonical text lives in the runtime's encoded string domain;
            // hash the ordinary UTF-8 bytes the other drivers hash.
            let bytes = purust_core::purust_string_to_utf8_lossy(&purust_canonical_value(&value));
            purust_sha256_hex(bytes.as_bytes())
        }
        Err(error) => panic!("Data.Argonaut.Core: canonical hash input is not JSON: {}", error),
    }
}
