use java_manager_core::{
    Installation,
    defaults::{self, Plan},
};
use std::io;

pub(super) fn change(item: Option<&Installation>, commit: bool) -> io::Result<Plan> {
    let preview = defaults::preview(item.map(|i| i.home.as_path()), defaults::Options::default())?;
    if commit {
        preview.commit()
    } else {
        Ok(preview.into_plan())
    }
}
