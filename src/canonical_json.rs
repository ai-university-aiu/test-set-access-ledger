// Import the JSON value - Purpose: The canonical form is written from plain data
use serde_json::Value;

// Define a function called canonical_json_write with a value - Purpose: Sorted keys and no extra spaces, so equal content gives equal bytes
pub fn canonical_json_write(value: &Value) -> String {
    // Create the output text - Purpose: Pieces are appended to it
    let mut output = String::new();
    // Write the value - Purpose: Walk the whole tree
    canonical_json_write_into(value, &mut output);
    // Return the text - Purpose: One line
    output
}

// Define a function called canonical_json_write_into with a value and the output - Purpose: Write one item and everything inside it
fn canonical_json_write_into(value: &Value, output: &mut String) {
    // Conditional block: choose by kind of item - Purpose: Only objects and lists need work of our own
    match value {
        // Arm for an object - Purpose: Sort the keys explicitly, whatever the map type keeps
        Value::Object(map) => {
            // Collect the keys - Purpose: One fixed order is needed
            let mut keys: Vec<&String> = map.keys().collect();
            // Sort them - Purpose: Byte order of the text
            keys.sort();
            // Open the object - Purpose: JSON syntax
            output.push('{');
            // Loop block: for each key, write the pair - Purpose: Commas go between pairs
            for (index, key) in keys.iter().enumerate() {
                // Conditional block: separate from the pair before - Purpose: JSON syntax
                if index > 0 { output.push(','); }
                // Write the key - Purpose: Escaped as JSON text
                output.push_str(&Value::String((*key).clone()).to_string());
                // Write the separator - Purpose: JSON syntax
                output.push(':');
                // Write the item - Purpose: Nested items follow the same rules
                canonical_json_write_into(&map[*key], output);
            }
            // Close the object - Purpose: JSON syntax
            output.push('}');
        }
        // Arm for a list - Purpose: Order is kept
        Value::Array(items) => {
            // Open the list - Purpose: JSON syntax
            output.push('[');
            // Loop block: for each item, write it - Purpose: Commas go between items
            for (index, item) in items.iter().enumerate() {
                // Conditional block: separate from the item before - Purpose: JSON syntax
                if index > 0 { output.push(','); }
                // Write the item - Purpose: Nested items follow the same rules
                canonical_json_write_into(item, output);
            }
            // Close the list - Purpose: JSON syntax
            output.push(']');
        }
        // Arm for every scalar - Purpose: The library writes them in one way
        other => output.push_str(&other.to_string()),
    }
}

// Define a function called canonical_json_read_object with bytes - Purpose: Read a JSON object into a record, refusing repeated keys, unknown keys and lists in disguise
pub fn canonical_json_read_object<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> Result<T, String> {
    // Conditional block: the document must be an object - Purpose: The record reader would otherwise accept a list
    if bytes.iter().find(|byte| !byte.is_ascii_whitespace()) != Some(&b'{') { return Err("the document is not a JSON object".to_string()); }
    // Read the record - Purpose: The derived reader refuses a repeated or unknown key and names the line and column
    serde_json::from_slice(bytes).map_err(|error| error.to_string())
}
