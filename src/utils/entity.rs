//! Entity lookup helpers.

use pumpkin_plugin_api::EntityType;
use pumpkin_plugin_api::{Server, World};

/// Looks up an entity's type by its runtime ID.
///
/// Runtime IDs are only unique per world, so pass the world the event happened in whenever the
/// event carries one. `EntityChangeBlockEvent` does not, so `None` falls back to scanning every
/// loaded world and returns the first match, which is what `EntityExplodeEvent` no longer needs.
#[must_use]
pub(crate) fn entity_type_by_id(
    server: &Server,
    world: Option<&World>,
    id: i32,
) -> Option<EntityType> {
    if let Some(world) = world {
        return world.get_entity_by_id(id).map(|entity| entity.get_type());
    }

    for world in server.get_all_worlds() {
        if let Some(entity) = world.get_entity_by_id(id) {
            return Some(entity.get_type());
        }
    }
    None
}
