//! Spawn Egg module — planned rare spawn egg drops from mob deaths.
//!
//! The intended mechanic gives an entity a small chance (0.1%) to drop its
//! corresponding spawn egg on death. The current handler does not drop an egg.
//!
//! ## Status
//!
//! **Stub module** — Event handler is wired; the actual spawn-egg drop is
//! pending upstream Pumpkin plugin APIs.
//!
//! ## Missing APIs
//!
//! The following Pumpkin plugin APIs are required to complete this module:
//!
//! | API | Purpose |
//! |-----|---------|
//! | `EntityDeathEvent` entity reference | Resolve the dead entity (currently only `entity_id: s32` is exposed) |
//! | `EntityType.to_spawn_egg()` | Convert entity type to spawn egg item (e.g., `Zombie` → `ZombieSpawnEgg`) |
//! | `EntityDeathEvent` drops list / death position | Add or spawn the egg at the death location; `World.drop_item` itself is available |
//! | Random source or `Context.random_f32()` | Roll the 0.1% drop chance |
//!
//! Tracked upstream in [Pumpkin#5446](https://github.com/Pumpkin-MC/Pumpkin/issues/5446)
//! (random source, entity death drop hook, entity loot tables / custom drops).
//!
//! ## Configuration
//!
//! | Field     | Default | Description                     |
//! |-----------|---------|---------------------------------|
//! | `enabled` | `false` | Whether this module is active   |
//!
//! `IllyriaPlus` behavior reference:
//! - On `EntityDeathEvent`: 0.1% chance to drop the entity's spawn egg
//! - Uses `entityType.spawnEgg()` to get the matching spawn egg item

use crate::config::ConfigManager;
use crate::modules::module::Module;
use pumpkin_plugin_api::events::{EntityDeathEvent, EventHandler, EventPriority, EventRef};
use pumpkin_plugin_api::{Context, Server};
use serde::{Deserialize, Serialize};

/// Drop chance for a spawn egg (0.1%).
#[allow(dead_code, reason = "used once random-source host call is available")]
pub(crate) const DROP_CHANCE: f32 = 0.001;

/// Handles entity death events for the planned spawn egg drop mechanic.
///
/// See module-level docs for the current implementation status and missing APIs.
#[derive(Default)]
pub(crate) struct SpawnEgg;

impl Module for SpawnEgg {
    fn enabled(&self) -> bool {
        ConfigManager::is_enabled(|m| m.spawn_egg.enabled)
    }

    fn events(&self, context: &Context) {
        self.register_event::<EntityDeathEvent>(context, EventPriority::Normal, true);
    }
}

impl EventHandler<EntityDeathEvent> for SpawnEgg {
    #[expect(
        clippy::unused_async_trait_impl,
        reason = "EventHandler::handle is async by the trait; this stub does nothing yet"
    )]
    async fn handle(&self, _server: Server, _event: EventRef<'_, EntityDeathEvent>) {
        if self.enabled() {
            // TODO: Implement the spawn-egg drop once the following plugin APIs
            // exist:
            //   1. Random source (for the 0.1% roll against `DROP_CHANCE`).
            //      `rand` doesn't run under WASI without a host-provided entropy
            //      source; a `Context.random_f32()` host call would suffice.
            //   2. Resolve the dead entity from `event.entity_id` — currently the
            //      event only exposes the raw ID, not an `Entity` reference.
            //   3. `EntityType.to_spawn_egg()` (or a lookup table in the API) to
            //      map the entity type to the spawn egg `Item`.
            //   4. A drops list on the event, or a death position for the available
            //      `World.drop_item()` call.
            //
            // Reference (IllyriaPlus):
            //   if rand.nextFloat() < DROP_CHANCE {
            //       let egg = entity.entity_type.spawnEgg();
            //       world.dropItem(entity.location(), ItemStack(egg));
            //   }
        }
    }
}

/// Configuration for the spawn egg mechanics module.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct SpawnEggConfig {
    /// Whether this module is active.
    pub enabled: bool,
}
