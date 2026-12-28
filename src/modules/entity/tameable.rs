//! Tameable module — planned pet ownership transfers between players using a lead.
//!
//! The intended mechanic transfers a source player's tamed, leashed pet when
//! they right-click another player with a lead, then re-leashes the pet to the
//! target. The current implementation resolves the target but does not transfer
//! ownership.
//!
//! ## Status
//!
//! **Partially implemented** — the target player is now resolved through APIs
//! that exist (entity lookup, `Entity::get_type`, `Entity::get_uuid`). The actual
//! ownership transfer is still blocked because the API cannot enumerate a
//! player's leashed entities or re-leash a pet.
//!
//! ## Implemented pieces
//!
//! - Resolving the right-clicked entity from `event.entity_id` via
//!   `World::get_entities()`
//! - Confirming the target is a player (`EntityType::Player`) and reading its
//!   UUID (`Entity::get_uuid`)
//! - The lead-in-hand, hand-config, and permission gates
//!
//! ## Still-missing APIs
//!
//! | API | Purpose |
//! |-----|---------|
//! | `Player.get_leashed_entities()` | Find the pets currently leashed to the source player |
//! | `Entity.set_leash_holder(entity)` | Re-leash the transferred pet to the target player |
//!
//! Tracked upstream in [Pumpkin#5446](https://github.com/Pumpkin-MC/Pumpkin/issues/5446)
//! (leash control). This is the smallest useful API contribution of the unfinished
//! modules and the first to pursue: owner setters and `is_tamed` already exist, so
//! only leash enumeration and hand-off are blocked.
//!
//! Once those exist, per pet: `Wolf`/`Cat::from_entity(&pet)` → `is_tamed()` &&
//! `get_owner() == Some(source_uuid)` → `set_owner(Some(target_uuid))` →
//! re-leash to the target. `Wolf`/`Cat` owner setters and `is_tamed` already
//! exist; only the leash enumeration/hand-off is blocked.
//!
//! ## Permissions
//!
//! | Node | Default | Description |
//! |------|---------|-------------|
//! | `pumpkinplus:tameable.transfer` | allow | Permission gate for planned pet ownership transfers |
//!
//! ## Configuration
//!
//! | Field        | Default    | Description                                          |
//! |--------------|------------|------------------------------------------------------|
//! | `enabled`    | `false`    | Whether this module is active                        |
//! | `tool_item`  | `"minecraft:lead"` | Registry key of the item used to transfer ownership |
//! | `hand`       | `["Right"]` | Hands the tool item can be held in                   |
//!
//! `IllyriaPlus` behavior reference:
//! - On `PlayerInteractEntityEvent`: if source holds lead and target is a player,
//!   find source's leashed tamed pet, transfer ownership to target, re-leash to target.

use crate::MirrorHand;
use crate::config::ConfigManager;
use crate::modules::module::{Module, allow_permission};
use pumpkin_plugin_api::events::{
    EventHandler, EventPriority, EventRef, PlayerInteractEntityEvent,
};
use pumpkin_plugin_api::host::event::EntityInteractionAction;
use pumpkin_plugin_api::permission::Permission;
use pumpkin_plugin_api::world::EntityType;
use pumpkin_plugin_api::{Context, Server};
use serde::{Deserialize, Serialize};
use tracing::debug;

/// Permission gate for planned pet ownership transfers.
pub(crate) const PERM_TAMEABLE_TRANSFER: &str =
    concat!(env!("CARGO_PKG_NAME"), ":tameable.transfer");

/// Handles interaction gates for planned pet ownership transfers.
///
/// See module-level docs for the current implementation status and missing APIs.
#[derive(Default)]
pub(crate) struct Tameable;

impl Module for Tameable {
    fn enabled(&self) -> bool {
        ConfigManager::is_enabled(|m| m.tameable.enabled)
    }

    fn perms(&self) -> Vec<Permission> {
        vec![allow_permission(
            PERM_TAMEABLE_TRANSFER,
            "Allows transferring pet ownership with a lead.",
        )]
    }

    fn events(&self, context: &Context) {
        self.register_event::<PlayerInteractEntityEvent>(context, EventPriority::Normal, true);
    }
}

impl EventHandler<PlayerInteractEntityEvent> for Tameable {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerInteractEntityEvent>) {
        let config: TameableConfig = ConfigManager::section(|m| &m.tameable);

        if !config.enabled {
            return;
        }

        let Ok(data) = event.get() else { return };

        if data.cancelled {
            return;
        }

        if data.action != EntityInteractionAction::Interact {
            return;
        }

        let mut holding_tool = false;
        for h in [MirrorHand::Right, MirrorHand::Left] {
            if !h.matches_config(&config.hand) {
                continue;
            }
            if let Some(stack) = data.player.get_item_in_hand(h.into())
                && stack.get_registry_key().await == config.tool_item
            {
                holding_tool = true;
                break;
            }
        }

        if !holding_tool {
            return;
        }

        if !data
            .player
            .has_permission(PERM_TAMEABLE_TRANSFER.to_string())
            .await
        {
            return;
        }

        let Ok(target_id) = u32::try_from(data.entity_id) else {
            return;
        };
        let Some(target) = data
            .player
            .get_world()
            .get_entities()
            .into_iter()
            .find(|entity| entity.get_id() == target_id)
        else {
            return;
        };
        if target.get_type() != EntityType::Player {
            return;
        }

        let source_id = data.player.get_id();
        let target_uuid = target.get_uuid();
        if source_id.high == target_uuid.high && source_id.low == target_uuid.low {
            return;
        }

        // TODO: complete the transfer once the leash APIs exist. Everything
        // else is available now:
        //   for pet in data.player.get_leashed_entities() {        // missing API
        //       for pet in ...::<Wolf/Cat> via EntityCastExt {
        //           if pet.is_tamed() && pet.get_owner() == Some(source_id) {
        //               pet.set_owner(Some(target_uuid));               // available
        //               pet.set_leash_holder(&target);                 // missing API
        //               let _ = event.set(PlayerInteractEntityEvent { cancelled: true, ..data });
        //           }
        //       }
        //   }
        debug!(
            source = %source_id,
            target = %target_uuid,
            "tameable: player-to-player interaction; transfer pending leash APIs"
        );
    }
}

/// Configuration for the tameable mechanics module.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct TameableConfig {
    /// Whether this module is active.
    pub enabled: bool,
    /// Registry key of the item held to trigger the ownership transfer.
    /// Defaults to `minecraft:lead`.
    pub tool_item: String,
    /// Which hands the tool item can be held in to trigger the transfer.
    /// Use variant names like "Left" or "Right". Leave empty to allow either hand.
    pub hand: Vec<MirrorHand>,
}

impl Default for TameableConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            tool_item: "minecraft:lead".to_string(),
            hand: vec![MirrorHand::Right],
        }
    }
}
