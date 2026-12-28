//! Anvil module — planned custom anvil operations including disenchantment and cost bypass.
//!
//! The intended features are:
//! - Disenchant: Extract enchantments from items to books
//! - Cost bypass: Remove "Too Expensive!" limit and allow high-cost operations
//! - `MiniMessage` rename: Apply formatting to anvil rename text
//!
//! ## Status
//!
//! **Stub module** — Cannot be implemented due to missing Pumpkin plugin APIs.
//! This module requires extensive anvil GUI and packet manipulation APIs that
//! don't exist in the current Pumpkin plugin API.
//!
//! ## Missing APIs
//!
//! The following Pumpkin plugin APIs are required to implement this module:
//!
//! | API | Purpose |
//! |-----|---------|
//! | `InventoryOpenEvent` | Configure anvil when opened |
//! | `PrepareAnvilEvent` | Intercept anvil result preparation |
//! | `AnvilView` | Access/modify repair cost, result, rename text |
//! | `AnvilInventory` | Access anvil slots (input, material, result) |
//! | `ItemStack.set_item_on_cursor()` | Place result on cursor after disenchant |
//! | Enchantment data components | Read/write `STORED_ENCHANTMENTS` on books |
//! | `Player.give_exp_levels()` | Deduct XP levels for cost |
//! | Player abilities packet | Creative mode bypass for cost limit |
//!
//! Tracked upstream in [Pumpkin#5189](https://github.com/Pumpkin-MC/Pumpkin/issues/5189)
//! (anvil parity) and the missing-API tracker [Pumpkin#5446](https://github.com/Pumpkin-MC/Pumpkin/issues/5446)
//! (anvil result write-back). This is the largest upstream effort of the unfinished
//! modules and is pursued last.
//!
//! ## Configuration
//!
//! | Field     | Default | Description                     |
//! |-----------|---------|---------------------------------|
//! | `enabled` | `false` | Whether this module is active   |
//!
//! `IllyriaPlus` behavior reference:
//! - Disenchant: place enchanted item + book → extract enchantments to enchanted book
//! - Cost bypass: allows operations > 40 levels by manipulating player abilities
//! - `MiniMessage`: rename text uses formatted text instead of plain

use crate::config::ConfigManager;
use crate::modules::module::Module;
use serde::{Deserialize, Serialize};

/// Represents the custom anvil operations stub.
///
/// See module-level docs for the current implementation status and missing APIs.
#[derive(Default)]
pub(crate) struct Anvil;

impl Module for Anvil {
    fn enabled(&self) -> bool {
        ConfigManager::is_enabled(|m| m.anvil.enabled)
    }
}

/// Configuration for the anvil mechanics module.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct AnvilConfig {
    /// Whether this module is active.
    pub enabled: bool,
}
