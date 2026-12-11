//! Griefing module - prevents mob griefing (block changes and explosions).
//!
//! ## Configuration
//!
//! | Field               | Default                                                                  | Description                                         |
//! |---------------------|--------------------------------------------------------------------------|-----------------------------------------------------|
//! | `enabled`           | `false`                                                                  | Whether this module is active                       |
//! | `cancelled_entities`| `["Blaze", "Creeper", "EnderDragon", "Enderman", "Fireball", "SmallFireball", "Wither"]` | Entity types whose griefing is blocked              |
//!
//! ## Mechanics
//!
//! When enabled, this module cancels two kinds of griefing events for configured
//! entity types:
//!
//! - `EntityChangeBlockEvent` — prevents the entity from changing blocks
//!   (e.g., Endermen picking up blocks, Creepers igniting fire).
//! - `EntityExplodeEvent` — prevents the entity from exploding
//!   (e.g., Creeper explosions, Wither projectile explosions).
//!
//! ## Notes
//!
//! `EntityExplodeEvent` only supports cancelling the whole explosion; the API does
//! not expose a per-block explode list to selectively remove affected blocks.

use crate::config::ConfigManager;
use crate::modules::module::Module;
use crate::utils::entity::entity_type_by_id;
use pumpkin_plugin_api::EntityType;
use pumpkin_plugin_api::events::{
    EntityChangeBlockEvent, EntityExplodeEvent, EventHandler, EventPriority, EventRef,
};
use pumpkin_plugin_api::{Context, Server};
use serde::{Deserialize, Serialize};

/// Handles mob griefing prevention.
#[derive(Default)]
pub(crate) struct Griefing;

impl Module for Griefing {
    fn enabled(&self) -> bool {
        ConfigManager::get().is_some_and(|cm| cm.mechanics.griefing.enabled)
    }

    fn events(&self, context: &Context) {
        self.register_event::<EntityChangeBlockEvent>(context, EventPriority::Normal, true);
        self.register_event::<EntityExplodeEvent>(context, EventPriority::Normal, true);
    }
}

impl EventHandler<EntityChangeBlockEvent> for Griefing {
    #[expect(
        clippy::unused_async_trait_impl,
        reason = "EventHandler::handle is async by the trait; this body only reads sync state"
    )]
    async fn handle(&self, server: Server, event: EventRef<'_, EntityChangeBlockEvent>) {
        let Ok(data) = event.get() else {
            return;
        };
        if let Some(entity_type) = entity_type_by_id(
            &server,
            data.entity_id
                .try_into()
                .expect("entity id should fit in u32"),
        ) {
            let config: GriefingConfig =
                ConfigManager::get().map_or_else(Default::default, |cm| cm.mechanics.griefing);
            if config.cancelled_entities.contains(&entity_type) {
                let _ = event.set(EntityChangeBlockEvent {
                    cancelled: true,
                    ..data
                });
            }
        }
    }
}

impl EventHandler<EntityExplodeEvent> for Griefing {
    #[expect(
        clippy::unused_async_trait_impl,
        reason = "EventHandler::handle is async by the trait; this body only reads sync state"
    )]
    async fn handle(&self, server: Server, event: EventRef<'_, EntityExplodeEvent>) {
        let Ok(data) = event.get() else {
            return;
        };
        if let Some(entity_type) = entity_type_by_id(
            &server,
            data.entity_id
                .try_into()
                .expect("entity id should fit in u32"),
        ) {
            let config: GriefingConfig =
                ConfigManager::get().map_or_else(Default::default, |cm| cm.mechanics.griefing);
            if config.cancelled_entities.contains(&entity_type) {
                let _ = event.set(EntityExplodeEvent {
                    cancelled: true,
                    ..data
                });
            }
        }
    }
}

/// Configuration for the griefing mechanics module.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct GriefingConfig {
    /// Whether this module is active.
    pub enabled: bool,
    /// Entity types whose griefing actions (block changes and explosions) are blocked.
    /// Leave empty to disable entity filtering.
    #[serde(with = "crate::mirror_types::entity_type::entity_type_vec")]
    pub cancelled_entities: Vec<EntityType>,
}

impl Default for GriefingConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            cancelled_entities: vec![
                EntityType::Blaze,
                EntityType::Creeper,
                EntityType::EnderDragon,
                EntityType::Enderman,
                EntityType::Fireball,
                EntityType::SmallFireball,
                EntityType::Wither,
            ],
        }
    }
}
