//! Table assignment: seat a shuffled pool of players so that no table holds two players of the
//! same team.

use std::collections::BTreeMap;

/// Go's `IsAssignable`: whole tables only, every team at full strength, and at least as many tables
/// as players per team.
pub fn is_assignable(teams: &BTreeMap<i32, Vec<i32>>, team_size: i32, table_size: i32) -> bool {
    if team_size <= 0 || table_size <= 0 || team_size % table_size > 0 {
        return false;
    }

    let expected = usize::try_from(team_size).unwrap_or_default();

    if teams
        .iter()
        .any(|(id, players)| *id < 1 || players.len() != expected)
    {
        return false;
    }

    let players = i32::try_from(teams.len()).unwrap_or(i32::MAX) * team_size;

    players / table_size >= team_size
}

/// Team id → player ids to table index → player ids. A permutation that cannot seat everybody is
/// retried with the next seed, exactly like the Go implementation.
pub fn assign_tables(
    teams: &BTreeMap<i32, Vec<i32>>,
    team_size: i32,
    table_size: i32,
    seed: i64,
) -> Option<BTreeMap<i32, Vec<i32>>> {
    if !is_assignable(teams, team_size, table_size) {
        return None;
    }

    let players: Vec<(i32, i32)> = teams
        .iter()
        .flat_map(|(team, members)| members.iter().map(|player| (*team, *player)))
        .collect();

    let table_size = usize::try_from(table_size).ok()?;
    let table_count = players.len() / table_size;
    let rounds = usize::try_from(team_size).ok()?;

    // shortcut: 1_000 attempts, a valid permutation always shows up long before; an endless loop
    // must never hang the request.
    (0..1_000).find_map(|attempt| seat(&players, table_count, rounds, seed + attempt))
}

fn seat(
    players: &[(i32, i32)],
    table_count: usize,
    rounds: usize,
    seed: i64,
) -> Option<BTreeMap<i32, Vec<i32>>> {
    let mut pool = players.to_vec();
    shuffle(&mut pool, seed);

    let mut tables = vec![Vec::new(); table_count];

    for _ in 0..rounds {
        for table in &mut tables {
            let free = pool
                .iter()
                .position(|(team, _)| !table.iter().any(|(seated, _)| seated == team));

            if let Some(index) = free {
                table.push(pool.remove(index));
            }
        }
    }

    if !pool.is_empty() {
        return None;
    }

    Some(
        tables
            .into_iter()
            .enumerate()
            .map(|(table, seated)| {
                let player_ids = seated.into_iter().map(|(_, player)| player).collect();

                (i32::try_from(table).unwrap_or_default(), player_ids)
            })
            .collect(),
    )
}

/// Go's `rand.Shuffle` order with a tiny xorshift generator: a permutation is all this needs, not
/// Go's exact bit stream.
fn shuffle(players: &mut [(i32, i32)], seed: i64) {
    let mut state = seed.cast_unsigned().wrapping_add(0x9E37_79B9_7F4A_7C15);

    for index in (1..players.len()).rev() {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;

        let bound = u64::try_from(index).unwrap_or_default() + 1;
        let swap = usize::try_from(state % bound).unwrap_or_default();

        players.swap(index, swap);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn teams(count: i32, team_size: usize) -> BTreeMap<i32, Vec<i32>> {
        (1..=count)
            .map(|team| {
                let first = (team - 1) * i32::try_from(team_size).unwrap_or_default() + 1;

                (
                    team,
                    (first..first + i32::try_from(team_size).unwrap_or_default()).collect(),
                )
            })
            .collect()
    }

    #[test]
    fn seats_every_player_once_and_never_two_players_of_the_same_team() {
        let teams = teams(8, 4);

        let tables = assign_tables(&teams, 4, 4, 1).expect("assignable");

        assert_eq!(tables.len(), 8);

        let mut seated: Vec<i32> = tables.values().flatten().copied().collect();
        seated.sort_unstable();
        assert_eq!(seated, (1..=32).collect::<Vec<_>>());

        for players in tables.values() {
            let mut team_ids: Vec<i32> =
                players.iter().map(|player| (player - 1) / 4 + 1).collect();
            team_ids.sort_unstable();
            team_ids.dedup();

            assert_eq!(team_ids.len(), players.len(), "two players of one team");
        }
    }

    #[test]
    fn rejects_a_setup_whose_tables_do_not_fit() {
        assert!(!is_assignable(&teams(8, 4), 4, 3));
        assert!(!is_assignable(&teams(8, 3), 4, 4));
        assert!(!is_assignable(&teams(2, 4), 4, 4));
        assert!(assign_tables(&teams(2, 4), 4, 4, 1).is_none());
    }
}
