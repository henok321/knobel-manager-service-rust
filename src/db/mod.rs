//! Every SQL statement of the service.
//!
//! Reads load a game as one graph because the API publishes it that way. Writes run on the caller's
//! transaction: the audit triggers record one event per commitment change.

mod audit;
mod game;
mod player;
mod table;
mod team;

pub use self::{
    audit::{audit_events, set_actor, was_owner},
    game::{
        add_owner, count_related, delete_game, find_all_by_owner, find_by_id, game_exists,
        game_status, insert_game, is_owner, is_super_admin, lock_game, remove_owner, update_game,
    },
    player::{delete_player, insert_player, player_game, rename_player},
    table::{find_table, insert_round, insert_table, reset_tables, table_by_id, upsert_score},
    team::{delete_team, insert_team, rename_team, team_game},
};
