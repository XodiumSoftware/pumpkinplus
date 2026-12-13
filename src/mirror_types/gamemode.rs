//! Mirror of the API gamemode enum.
//!
//! Matches Minecraft's four gamemodes exactly.

use crate::mirror_enum;

mirror_enum! {
    /// Mirror of the API gamemode enum.
    ///
    /// Matches Minecraft's four gamemodes exactly.
    pub enum GameMode from pumpkin_plugin_api::player::GameMode {
        Survival,
        Creative,
        Adventure,
        Spectator,
    }
}

#[cfg(test)]
mod tests {
    use super::GameMode;

    #[test]
    fn empty_list_allows_all() {
        assert!(GameMode::Survival.matches_config(&[]));
    }

    #[test]
    fn list_restricts_to_members() {
        let allowed = [GameMode::Survival, GameMode::Adventure];
        assert!(GameMode::Survival.matches_config(&allowed));
        assert!(!GameMode::Creative.matches_config(&allowed));
    }

    #[test]
    fn from_round_trips_through_upstream() {
        for mode in [
            GameMode::Survival,
            GameMode::Creative,
            GameMode::Adventure,
            GameMode::Spectator,
        ] {
            let upstream: pumpkin_plugin_api::player::GameMode = mode.into();
            assert_eq!(GameMode::from(upstream), mode);
        }
    }
}
