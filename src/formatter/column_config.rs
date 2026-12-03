#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

    pub fn header_label(&self) -> &'static str {
        match self {
            ColumnKey::Permissions => "Mode",
            ColumnKey::Size => "Size",
            ColumnKey::Modified => "Modified",
            ColumnKey::User => "User",
            ColumnKey::Group => "Group",
            ColumnKey::Name => "Name",
        }
    }
}
