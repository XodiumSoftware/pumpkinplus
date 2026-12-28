//! Block state manipulation helpers.

use pumpkin_plugin_api::world::{BlockStateInfo, resolve_block_state};

/// Checks whether the block described by `info` is an openable structure
/// (door, trapdoor, or fence gate).
///
/// Uses name-based suffix matching instead of the typed `BlockType` registry
/// so that custom/modded openables are detected without hardcoding.
#[must_use]
pub(crate) fn is_openable(info: &BlockStateInfo) -> bool {
    let name = &info.name;
    name.ends_with("_door") || name.ends_with("_trapdoor") || name.ends_with("_fence_gate")
}

/// Checks whether the block described by `info` is a door specifically.
///
/// Doors support double-block sync; trapdoors and fence gates do not.
#[must_use]
pub(crate) fn is_door(info: &BlockStateInfo) -> bool {
    info.name.ends_with("_door")
}

/// Returns the `(closed, open)` state ID pair of the door described by `info`,
/// keyed by the `open` property.
///
/// Both states are resolved independently from the door's own properties, so only
/// the `open` flag differs between them and every other property (facing, half,
/// hinge, powered) is preserved. This works across the full set of vanilla state
/// combinations rather than assuming a door has exactly two states. Returns `None`
/// if the block has no `open` property or either state cannot be resolved.
#[must_use]
pub(crate) fn door_open_pair(info: &BlockStateInfo) -> Option<(u16, u16)> {
    let closed_id = door_state_with_open(info, "false")?;
    let open_id = door_state_with_open(info, "true")?;
    Some((closed_id, open_id))
}

/// Resolves the state ID of `info`'s block with its `open` property forced to
/// `open`, keeping every other property unchanged.
fn door_state_with_open(info: &BlockStateInfo, open: &str) -> Option<u16> {
    let mut properties = info.properties.clone();
    let (_, value) = properties.iter_mut().find(|(key, _)| key == "open")?;
    value.clear();
    value.push_str(open);
    resolve_block_state(&info.name, &properties)
}

/// Returns the value of the block property `key`, if present.
#[must_use]
pub(crate) fn property<'a>(info: &'a BlockStateInfo, key: &str) -> Option<&'a str> {
    info.properties
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
}

/// Checks whether two door blocks form a compatible double-door pair.
///
/// A real double door shares its material, facing and half, and the two halves
/// sit on opposite hinges. Anything else — a different wood, a mismatched facing,
/// two lower halves, or two left hinges — is not a pair and must not be synced.
#[must_use]
pub(crate) fn is_double_door_pair(a: &BlockStateInfo, b: &BlockStateInfo) -> bool {
    if !is_door(a) || !is_door(b) || a.name != b.name {
        return false;
    }

    let same = |key: &str| property(a, key).is_some() && property(a, key) == property(b, key);
    if !same("facing") || !same("half") {
        return false;
    }

    match (property(a, "hinge"), property(b, "hinge")) {
        (Some(left), Some(right)) => left != right,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::{is_door, is_double_door_pair, is_openable, property};
    use pumpkin_plugin_api::world::BlockStateInfo;

    fn info(name: &str) -> BlockStateInfo {
        BlockStateInfo {
            name: name.to_string(),
            properties: Vec::new(),
        }
    }

    /// Builds a door info with the given facing, half, hinge and open properties.
    fn door(name: &str, facing: &str, half: &str, hinge: &str, open: &str) -> BlockStateInfo {
        BlockStateInfo {
            name: name.to_string(),
            properties: vec![
                ("facing".to_string(), facing.to_string()),
                ("half".to_string(), half.to_string()),
                ("hinge".to_string(), hinge.to_string()),
                ("open".to_string(), open.to_string()),
                ("powered".to_string(), "false".to_string()),
            ],
        }
    }

    #[test]
    fn doors_are_openable_and_doors() {
        let door = info("minecraft:oak_door");
        assert!(is_openable(&door));
        assert!(is_door(&door));
    }

    #[test]
    fn trapdoors_and_fence_gates_are_openable_but_not_doors() {
        for name in ["minecraft:oak_trapdoor", "minecraft:oak_fence_gate"] {
            let block = info(name);
            assert!(is_openable(&block), "{name} should be openable");
            assert!(!is_door(&block), "{name} should not be a door");
        }
    }

    #[test]
    fn plain_blocks_are_neither() {
        let stone = info("minecraft:stone");
        assert!(!is_openable(&stone));
        assert!(!is_door(&stone));
    }

    #[test]
    fn property_reads_value() {
        let d = door("minecraft:oak_door", "north", "lower", "left", "false");
        assert_eq!(property(&d, "facing"), Some("north"));
        assert_eq!(property(&d, "half"), Some("lower"));
        assert_eq!(property(&d, "missing"), None);
    }

    #[test]
    fn matching_material_facing_half_and_opposite_hinges_form_a_pair() {
        let a = door("minecraft:oak_door", "north", "lower", "left", "false");
        let b = door("minecraft:oak_door", "north", "lower", "right", "true");
        assert!(is_double_door_pair(&a, &b));
        assert!(is_double_door_pair(&b, &a), "pairing is symmetric");
    }

    #[test]
    fn different_material_is_not_a_pair() {
        let a = door("minecraft:oak_door", "north", "lower", "left", "false");
        let b = door("minecraft:iron_door", "north", "lower", "right", "false");
        assert!(!is_double_door_pair(&a, &b));
    }

    #[test]
    fn different_facing_is_not_a_pair() {
        let a = door("minecraft:oak_door", "north", "lower", "left", "false");
        let b = door("minecraft:oak_door", "south", "lower", "right", "false");
        assert!(!is_double_door_pair(&a, &b));
    }

    #[test]
    fn different_half_is_not_a_pair() {
        let a = door("minecraft:oak_door", "north", "lower", "left", "false");
        let b = door("minecraft:oak_door", "north", "upper", "right", "false");
        assert!(!is_double_door_pair(&a, &b));
    }

    #[test]
    fn same_hinge_is_not_a_pair() {
        let a = door("minecraft:oak_door", "north", "lower", "left", "false");
        let b = door("minecraft:oak_door", "north", "lower", "left", "false");
        assert!(!is_double_door_pair(&a, &b));
    }

    #[test]
    fn non_doors_are_not_a_pair() {
        let a = info("minecraft:stone");
        let b = door("minecraft:oak_door", "north", "lower", "right", "false");
        assert!(!is_double_door_pair(&a, &b));
    }
}
