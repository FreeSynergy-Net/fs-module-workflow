//! The kind sheet declares every field the codec writes into the shipped layer, read only: the host must know them.

const SHEET: &str = include_str!("../../../commands.toml");

fn field_line(name: &str) -> &'static str {
    SHEET
        .lines()
        .find(|line| line.contains(&format!("{{ name = \"{name}\"")))
        .unwrap_or_else(|| panic!("the kind sheet does not declare the field `{name}`"))
}

#[test]
fn the_shipped_layer_fields_are_declared_and_read_only() {
    for name in ["foreign", "shippedVersion", "metadata"] {
        assert!(
            field_line(name).contains("read_only = true"),
            "`{name}` must be read only: it is written by the importer, never by a person"
        );
    }
}
