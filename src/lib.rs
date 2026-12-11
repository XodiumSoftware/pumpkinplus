//! `PumpkinPlus` is a [Pumpkin](https://github.com/Pumpkin-MC/Pumpkin) Minecraft plugin written in Rust
//! that enhances vanilla gameplay without replacing it.
//!
//! Every feature is modular and toggled via the plugin's JSON config file.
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

impl PumpkinPlus {
    /// Registers all modules and their commands/permissions.
    ///
    /// Each module is registered inline rather than through a `Vec<&dyn Module>`: an async
    /// trait method makes the `Module` trait not dyn-compatible, so the list is expanded here
    /// and the enabled count is taken from the same set of `enabled()` calls.
    async fn register_modules(context: &Context) {
        let enabled_modules = [
            Griefing.enabled(),
            Silence.enabled(),
            SpawnEgg.enabled(),
            Tameable.enabled(),
            Anvil.enabled(),
            Condense.enabled(),
            Enderchest.enabled(),
            Head.enabled(),
            Locator.enabled(),
            Nickname.enabled(),
            Messages.enabled(),
            Xp.enabled(),
            Tablist.enabled(),
            Openable.enabled(),
        ]
        .into_iter()
        .filter(|enabled| *enabled)
        .count();

        let start = Instant::now();

        Griefing.register(context).await;
        Silence.register(context).await;
        SpawnEgg.register(context).await;
        Tameable.register(context).await;
        Anvil.register(context).await;
        Condense.register(context).await;
        Enderchest.register(context).await;
        Head.register(context).await;
        Locator.register(context).await;
        Nickname.register(context).await;
        Messages.register(context).await;
        Xp.register(context).await;
        Tablist.register(context).await;
        Openable.register(context).await;

        info!(
            "Registered: {} module(s) | Took {}ms",
            enabled_modules,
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
        ConfigManager::load(&context);

        Self::register_modules(&context).await;

        info!("Pumpkin+ loaded. NICE TO CYA!");
        Ok(())
    }

    #[expect(
        clippy::unused_async_trait_impl,
        reason = "Plugin::on_unload is async by the trait; this body only logs"
    )]
    async fn on_unload(&self, _context: Context) -> pumpkin_plugin_api::Result<()> {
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
