//! Settings › Sync's own pages and the local folder list, stubbed inert.
#![allow(dead_code)]

use gpui::AnyElement;

pub struct Local {
    pub rows: std::collections::HashMap<String, String>,
    pub add: AnyElement,
    pub drives: std::collections::HashMap<String, String>,
    pub under: std::collections::HashMap<String, AnyElement>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sub {
    SignIns,
    Devices,
    Space,
    Export,
    Conflicts,
    Encryption,
}

impl Sub {
    pub fn title(self) -> &'static str {
        match self {
            Sub::SignIns => crate::settings::tr("登录方式", "Ways to sign in"),
            Sub::Devices => crate::settings::tr("登录的设备", "Where you’re signed in"),
            Sub::Space => crate::settings::tr("云端空间", "Cloud storage"),
            Sub::Export => crate::settings::tr("导出数据", "Export your data"),
            Sub::Conflicts => crate::settings::tr("待确认的改动", "Edits to review"),
            Sub::Encryption => crate::settings::tr("端到端加密", "End-to-end encryption"),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct View {
    pub sub: Option<Sub>,
    pub elsewhere: bool,
    pub deleted: bool,
}
