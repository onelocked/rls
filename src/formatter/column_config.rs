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
