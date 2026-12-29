//! Verified Windows Java packages with reversible changes.
mod commands;
pub use commands::{Deployment, InstallPlan, PackageCommand, Selection, Target, run};
pub use commands::{ExternalJava, ExternalStatus, ManagedJava, UpdatePlan, managed_java};
pub use commands::{InstallProgress, InstallStage};
pub use commands::{
    ManagerRelease, ManagerUpdate, apply_manager_update, manager_started, manager_update,
};
pub use commands::{StorageAction, StoragePlan, is_managed_home, removed_java};
