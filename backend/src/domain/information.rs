use serde::{Deserialize, Serialize};

#[derive(Serialize)]
pub struct InformationFolder {
    pub id: i64,
    pub parent_id: Option<i64>,
    pub name: String,
}

#[derive(Serialize)]
pub struct InformationEntry {
    pub id: i64,
    pub folder_id: i64,
    pub title: String,
}

#[derive(Serialize)]
pub struct InformationLibrary {
    pub folders: Vec<InformationFolder>,
    pub entries: Vec<InformationEntry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewInformationFolder {
    pub name: String,
    pub parent_id: Option<i64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RenameInformationFolder {
    pub name: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InformationEntryInput {
    pub folder_id: i64,
    pub title: String,
    pub value: String,
}

#[derive(Serialize)]
pub struct InformationValue {
    pub value: String,
}
