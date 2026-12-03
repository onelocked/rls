#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ColumnKey {
    Permissions,
    Size,
    Modified,
    User,
    Group,
    Name,
}

impl ColumnKey {
    pub fn from_config(raw: &str) -> Self {
        match raw.trim().to_lowercase().as_str() {
            "permissions" | "perms" => ColumnKey::Permissions,
            "size" => ColumnKey::Size,
            "modified" | "modified_at" | "date" => ColumnKey::Modified,
            "user" | "owner" => ColumnKey::User,
            "group" => ColumnKey::Group,
            _ => ColumnKey::Name,
        }
    }

    pub fn align_right(&self) -> bool {
        matches!(self, ColumnKey::Size)
    }

    pub fn header_label(&self) -> String {
        match self {
            ColumnKey::Permissions => "Mode".to_string(),
            ColumnKey::Size => "Size".to_string(),
            ColumnKey::Modified => "Modified".to_string(),
            ColumnKey::User => "User".to_string(),
            ColumnKey::Group => "Group".to_string(),
            ColumnKey::Name => "Name".to_string(),
        }
    }
}

pub fn parse_columns(values: &[String]) -> Vec<ColumnKey> {
    let mut columns: Vec<ColumnKey> = values
        .iter()
        .map(|value| ColumnKey::from_config(value))
        .collect();
    if !columns
        .iter()
        .any(|column| matches!(column, ColumnKey::Name))
    {
        columns.push(ColumnKey::Name);
    }
    columns
}
