//! Status module — operator-facing `/pumpkinplus status` diagnostics.
//!
//! Reports the plugin version, the supported Pumpkin API version, the configuration
//! load outcome, and the per-module health (enabled, disabled, or unavailable) in
//! one place. This is read-only: configuration reload is a separate concern that
//! depends on safe teardown.
//!
//! ## Commands
//!
//! | Command | Permission | Description |
//! |---------|------------|-------------|
//! | `/pumpkinplus status` | `pumpkinplus:command.status` (op) | Show plugin and module health |
//!
//! ## Permissions
//!
//! | Node | Default | Description |
//! |------|---------|-------------|
//! | `pumpkinplus:command.status` | op | View the plugin status report |

use crate::config::ConfigManager;
use crate::modules::module::{MechanicsConfig, Module};
use pumpkin_plugin_api::Server;
use pumpkin_plugin_api::command::{
    Command, CommandError, CommandNode, CommandSender, ConsumedArgs,
};
use pumpkin_plugin_api::commands::CommandHandler;
use pumpkin_plugin_api::permission::{Permission, PermissionDefault, PermissionLevel};
use pumpkin_plugin_api::text::TextComponent;
use std::fmt::Write as _;

/// Permission node required to view the status report. Operator-only.
pub(crate) const PERM_STATUS: &str = concat!(env!("CARGO_PKG_NAME"), ":command.status");

/// The supported Pumpkin plugin-API version, matching `Cargo.toml`.
const API_VERSION: &str = "0.3.0";

/// How usable a module is, independent of whether it is enabled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Availability {
    /// Fully implemented.
    Ready,
    /// Partially implemented; some behavior is missing.
    Partial,
    /// Placeholder with no active behavior (a stub).
    Stub,
}

impl Availability {
    /// The label shown in the report.
    fn label(self) -> &'static str {
        match self {
            Self::Ready => "ready",
            Self::Partial => "partial",
            Self::Stub => "stub",
        }
    }
}

/// One module's status row.
pub(crate) struct ModuleStatus {
    /// The module's display name.
    pub name: &'static str,
    /// Whether the module is enabled in the loaded config.
    pub enabled: bool,
    /// How usable the module is.
    pub availability: Availability,
}

impl ModuleStatus {
    /// The single-line status word: enabled, disabled, or the availability note.
    fn summary(&self) -> String {
        if self.enabled {
            format!("enabled ({})", self.availability.label())
        } else {
            format!("disabled ({})", self.availability.label())
        }
    }
}

/// Collects the live status of every module.
///
/// The enabled flags are read from the loaded config so the report reflects what is
/// actually active. Availability is a static property of each module's
/// implementation. Keeping the rows here means a new module is added once.
#[must_use]
pub(crate) fn module_statuses() -> Vec<ModuleStatus> {
    let enabled = |pick: fn(&MechanicsConfig) -> bool| ConfigManager::is_enabled(pick);
    vec![
        ModuleStatus {
            name: "Griefing",
            enabled: enabled(|m| m.griefing.enabled),
            availability: Availability::Ready,
        },
        ModuleStatus {
            name: "Silence",
            enabled: enabled(|m| m.silence.enabled),
            availability: Availability::Ready,
        },
        ModuleStatus {
            name: "SpawnEgg",
            enabled: enabled(|m| m.spawn_egg.enabled),
            availability: Availability::Stub,
        },
        ModuleStatus {
            name: "Tameable",
            enabled: enabled(|m| m.tameable.enabled),
            availability: Availability::Partial,
        },
        ModuleStatus {
            name: "Anvil",
            enabled: enabled(|m| m.anvil.enabled),
            availability: Availability::Stub,
        },
        ModuleStatus {
            name: "Condense",
            enabled: enabled(|m| m.condense.enabled),
            availability: Availability::Ready,
        },
        ModuleStatus {
            name: "Enderchest",
            enabled: enabled(|m| m.enderchest.enabled),
            availability: Availability::Ready,
        },
        ModuleStatus {
            name: "Head",
            enabled: enabled(|m| m.head.enabled),
            availability: Availability::Stub,
        },
        ModuleStatus {
            name: "Locator",
            enabled: enabled(|m| m.locator.enabled),
            availability: Availability::Stub,
        },
        ModuleStatus {
            name: "Nickname",
            enabled: enabled(|m| m.nickname.enabled),
            availability: Availability::Ready,
        },
        ModuleStatus {
            name: "Messages",
            enabled: enabled(|m| m.messages.enabled),
            availability: Availability::Ready,
        },
        ModuleStatus {
            name: "Xp",
            enabled: enabled(|m| m.xp.enabled),
            availability: Availability::Ready,
        },
        ModuleStatus {
            name: "Tablist",
            enabled: enabled(|m| m.tablist.enabled),
            availability: Availability::Ready,
        },
        ModuleStatus {
            name: "Openable",
            enabled: enabled(|m| m.openable.enabled),
            availability: Availability::Ready,
        },
    ]
}

/// Builds the full status report as plain text lines.
#[must_use]
pub(crate) fn build_report() -> String {
    let mut out = format!(
        "PumpkinPlus v{} (Pumpkin API {})\nConfig: {}\nModules:",
        env!("CARGO_PKG_VERSION"),
        API_VERSION,
        ConfigManager::diagnostic()
    );
    for status in module_statuses() {
        let _ = write!(out, "\n  {}: {}", status.name, status.summary());
    }
    out
}

/// Provides the `/pumpkinplus status` command.
#[derive(Default)]
pub(crate) struct Status;

impl Module for Status {
    fn enabled(&self) -> bool {
        true
    }

    fn cmds(&self) -> Vec<Command> {
        vec![
            Command::new(
                &["pumpkinplus".to_string()],
                "PumpkinPlus plugin diagnostics",
            )
            .then(CommandNode::literal("status").execute(StatusExecutor)),
        ]
    }

    fn perms(&self) -> Vec<Permission> {
        vec![Permission {
            node: PERM_STATUS.to_string(),
            description: "Allows viewing the /pumpkinplus status report.".to_string(),
            default: PermissionDefault::Op(PermissionLevel::Three),
            children: Vec::new(),
        }]
    }
}

/// Command executor for `/pumpkinplus status`.
struct StatusExecutor;

impl CommandHandler for StatusExecutor {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        _args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        if !sender.has_permission(PERM_STATUS.to_string()).await {
            return Err(CommandError::PermissionDenied);
        }

        sender.send_message(TextComponent::text(&build_report()));
        Ok(1)
    }
}

#[cfg(test)]
mod tests {
    use super::{Availability, ModuleStatus, module_statuses};

    #[test]
    fn every_known_module_is_listed() {
        let names: Vec<&str> = module_statuses().iter().map(|s| s.name).collect();
        for expected in [
            "Griefing",
            "Silence",
            "SpawnEgg",
            "Tameable",
            "Anvil",
            "Condense",
            "Enderchest",
            "Head",
            "Locator",
            "Nickname",
            "Messages",
            "Xp",
            "Tablist",
            "Openable",
        ] {
            assert!(names.contains(&expected), "missing module {expected}");
        }
    }

    #[test]
    fn disabled_module_reports_disabled() {
        let status = ModuleStatus {
            name: "Test",
            enabled: false,
            availability: Availability::Ready,
        };
        assert_eq!(status.summary(), "disabled (ready)");
    }

    #[test]
    fn enabled_stub_reports_enabled_stub() {
        let status = ModuleStatus {
            name: "Test",
            enabled: true,
            availability: Availability::Stub,
        };
        assert_eq!(status.summary(), "enabled (stub)");
    }

    #[test]
    fn availability_labels() {
        assert_eq!(Availability::Ready.label(), "ready");
        assert_eq!(Availability::Partial.label(), "partial");
        assert_eq!(Availability::Stub.label(), "stub");
    }
}
