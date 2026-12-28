//! `PumpkinPlus` is a [Pumpkin](https://github.com/Pumpkin-MC/Pumpkin) Minecraft plugin written in Rust
//! that enhances vanilla gameplay without replacing it.
//!
//! Every feature is modular and toggled via the plugin's TOML config file.
//! For installation, configuration, usage, and troubleshooting, see [`GUIDE.md`](../GUIDE.md).
#![allow(clippy::must_use_candidate)]

mod config;
/// Shared helpers used across modules (blocks, entities, text, placeholders).
mod utils {
    pub(crate) mod block;
    pub(crate) mod entity;
    pub(crate) mod placeholders;
    pub(crate) mod text;
}

/// Config-friendly mirrors of API enums that cannot be deserialized directly.
mod mirror_types {
    pub(crate) mod entity_type;
    pub(crate) mod gamemode;
    pub(crate) mod hand;
    pub(crate) mod interaction;
    mod macros;
}

pub(crate) use mirror_types::gamemode::GameMode;
pub(crate) use mirror_types::hand::Hand as MirrorHand;
pub(crate) use mirror_types::interaction::InteractAction;

/// All feature modules, grouped by category.
mod modules {
    pub(crate) mod module;
    /// Entity-related mechanics.
    pub(crate) mod entity {
        pub(crate) mod griefing;
        pub(crate) mod silence;
        pub(crate) mod spawn_egg;
        pub(crate) mod tameable;
    }
    /// World/block-related mechanics.
    pub(crate) mod world {
        pub(crate) mod openable;
    }
    /// Player-related mechanics.
    pub(crate) mod player {
        pub(crate) mod anvil;
        pub(crate) mod condense;
        pub(crate) mod enderchest;
        pub(crate) mod head;
        pub(crate) mod locator;
        pub(crate) mod nickname;
        pub(crate) mod xp;
    }
    /// Server-wide mechanics.
    pub(crate) mod server {
        pub(crate) mod messages;
        pub(crate) mod status;
        pub(crate) mod tablist;
    }
}

pub(crate) use config::ConfigManager;

use crate::modules::entity::griefing::Griefing;
use crate::modules::entity::silence::Silence;
use crate::modules::entity::spawn_egg::SpawnEgg;
use crate::modules::entity::tameable::Tameable;
use crate::modules::module::Module;
use crate::modules::player::anvil::Anvil;
use crate::modules::player::condense::Condense;
use crate::modules::player::enderchest::Enderchest;
use crate::modules::player::head::Head;
use crate::modules::player::locator::Locator;
use crate::modules::player::nickname::Nickname;
use crate::modules::player::xp::Xp;
use crate::modules::server::messages::Messages;
use crate::modules::server::status::Status;
use crate::modules::server::tablist::Tablist;
use crate::modules::world::openable::Openable;
use pumpkin_plugin_api::Context;
use pumpkin_plugin_api::{Plugin, PluginMetadata};
use std::time::Instant;
use tracing::info;

/// The plugin identifier, derived from the crate name.
pub const PLUGIN_ID: &str = env!("CARGO_PKG_NAME");

/// The `PumpkinPlus` plugin entry point.
pub struct PumpkinPlus {}

/// Registers each listed module and returns how many were enabled.
///
/// Expands to one `if <module>.enabled() { count += 1; <module>.register(..).await; }`
/// block per module, so the module list is written exactly once. The `Module`
/// trait's async `register` makes it not dyn-compatible, hence a macro rather than
/// a `Vec<&dyn Module>`.
macro_rules! register_modules {
    ($context:expr, $($module:ident),* $(,)?) => {{
        let mut enabled = 0usize;
        $(
            if $module.enabled() {
                enabled += 1;
                $module.register($context).await;
            }
        )*
        enabled
    }};
}

impl PumpkinPlus {
    /// Registers all modules and their commands/permissions.
    ///
    /// The module list lives in a single place: [`register_modules!`] expands each
    /// module so the enabled-count and the registration share one entry per module,
    /// removing the risk of the two lists drifting apart.
    async fn register_modules(context: &Context) {
        let start = Instant::now();

        let enabled_modules = register_modules!(
            context, Griefing, Silence, SpawnEgg, Tameable, Anvil, Condense, Enderchest, Head,
            Locator, Nickname, Messages, Xp, Tablist, Openable, Status,
        );

        info!(
            "Registered: {enabled_modules} module(s) | Took {}ms",
            start.elapsed().as_millis()
        );
    }
}

impl Plugin for PumpkinPlus {
    fn new() -> Self {
        PumpkinPlus {}
    }

    fn metadata(&self) -> PluginMetadata {
        PluginMetadata {
            name: PLUGIN_ID.into(),
            version: env!("CARGO_PKG_VERSION").into(),
            authors: env!("CARGO_PKG_AUTHORS")
                .split(',')
                .map(ToString::to_string)
                .collect(),
            description: env!("CARGO_PKG_DESCRIPTION").into(),
            dependencies: vec![],
            permissions: vec![
                pumpkin_plugin_api::permissions::FS_READ_DATA.into(),
                pumpkin_plugin_api::permissions::FS_WRITE_DATA.into(),
            ],
        }
    }

    async fn on_load(&self, context: Context) -> pumpkin_plugin_api::Result<()> {
        ConfigManager::load(&context).map_err(|e| e.to_string())?;

        Self::register_modules(&context).await;

        info!("Pumpkin+ loaded. NICE TO CYA!");
        Ok(())
    }

    #[expect(
        clippy::unused_async_trait_impl,
        reason = "Plugin::on_unload is async by the trait; teardown is sync"
    )]
    async fn on_unload(&self, _context: Context) -> pumpkin_plugin_api::Result<()> {
        Tablist::cancel_refresh_task();
        info!("Pumpkin+ unloaded. CYA NEXT TIME!");
        Ok(())
    }
}

/// The plugin entry point the host calls by export name.
///
/// The body is a macro expansion, and the macro documents the `__init_plugin` it generates,
/// so no `missing_docs` expectation is needed on this module any more.
///
/// The module is `pub` because the expansion defines `pub extern "C" fn
/// __init_plugin`, and the host calls it by export name.
pub mod entry {
    use super::PumpkinPlus;

    pumpkin_plugin_api::register_plugin!(PumpkinPlus);
}
