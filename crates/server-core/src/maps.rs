//! Which map is in use.
//!
//! One comes with the game; the administrator can send others. Of those that
//! were sent the one in use and the one before it are kept. An update of the
//! game brings its own map: it takes the place of the one in use only if it
//! is newer, and never throws it away.

/// What a prepared map says of itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    /// The commit of the repository of the map.
    pub commit: String,
    /// The day its package was made: `2027-01-02`.
    pub date: String,
    /// The version of the files it was prepared in.
    pub version: u32,
    /// The version of the package it was prepared from.
    pub package: u32,
    /// Its zones.
    pub zones: usize,
    /// Bytes on the disk.
    pub bytes: u64,
}

/// A map, by name: the one of the game, or one that was sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MapId {
    /// The one that came with the game.
    OfTheGame,
    /// One that was sent, by the name of its folder.
    Sent(String),
}

/// A map that was sent, prepared and kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kept {
    /// The name of its folder.
    pub folder: String,
    /// What it is.
    pub card: Card,
    /// When it was sent: seconds from 1970.
    pub sent: u64,
}

/// The maps there are, and the one in use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Maps {
    of_the_game: Card,
    kept: Vec<Kept>,
    using: MapId,
    before: Option<MapId>,
}

impl Maps {
    /// Only the one of the game.
    pub fn new(of_the_game: Card) -> Self {
        Self {
            of_the_game,
            kept: Vec::new(),
            using: MapId::OfTheGame,
            before: None,
        }
    }

    /// What was written the last time, looked at again: `of_the_game` is the
    /// map the game has now, `seen` the one it had then. What is no longer
    /// there, or was prepared for another version, is not used.
    pub fn again(
        of_the_game: Card,
        seen: &Card,
        kept: Vec<Kept>,
        using: MapId,
        before: Option<MapId>,
    ) -> Self {
        let mut maps = Self {
            of_the_game,
            kept,
            using,
            before,
        };
        // Packed again, the same map has a later date and is no newer.
        let another = maps.of_the_game.commit != seen.commit;
        let later = maps
            .card()
            .is_none_or(|card| maps.of_the_game.date > card.date);
        let newer = another && later;
        if newer || !maps.fits(&maps.using) {
            maps.switch(MapId::OfTheGame);
        }
        maps.before = maps.before.take().filter(|map| maps.fits(map));
        maps
    }

    /// Whether a map is there, and is for this version.
    pub fn fits(&self, map: &MapId) -> bool {
        self.card_of(map)
            .is_some_and(|card| card.version == self.of_the_game.version)
    }

    fn card_of(&self, map: &MapId) -> Option<&Card> {
        match map {
            MapId::OfTheGame => Some(&self.of_the_game),
            MapId::Sent(folder) => {
                let kept = self.kept.iter().find(|kept| kept.folder == *folder);
                kept.map(|kept| &kept.card)
            }
        }
    }

    /// The card of the one in use.
    pub fn card(&self) -> Option<&Card> {
        self.card_of(&self.using)
    }

    /// The one in use.
    pub fn using(&self) -> &MapId {
        &self.using
    }

    /// The one that was in use before.
    pub fn before(&self) -> Option<&MapId> {
        self.before.as_ref()
    }

    /// The one of the game.
    pub fn of_the_game(&self) -> &Card {
        &self.of_the_game
    }

    /// Those that were sent, the latest first.
    pub fn kept(&self) -> &[Kept] {
        &self.kept
    }

    fn switch(&mut self, to: MapId) {
        if to != self.using {
            self.before = Some(core::mem::replace(&mut self.using, to));
        }
    }

    /// Uses a map that has just been prepared; gives the folders nobody needs
    /// any more. The one that was in use stays, for who is playing in it and
    /// to go back to.
    pub fn take(&mut self, new: Kept) -> Vec<String> {
        let to = MapId::Sent(new.folder.clone());
        self.kept.insert(0, new);
        self.switch(to);
        let needed = |kept: &Kept| {
            let map = MapId::Sent(kept.folder.clone());
            map == self.using || Some(&map) == self.before.as_ref()
        };
        let (stay, go): (Vec<Kept>, Vec<Kept>) = self.kept.drain(..).partition(needed);
        self.kept = stay;
        go.into_iter().map(|kept| kept.folder).collect()
    }

    /// Uses another of those there are; `false` if it cannot be.
    pub fn choose(&mut self, map: MapId) -> bool {
        let fits = self.fits(&map);
        if fits {
            self.switch(map);
        }
        fits
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(date: &str) -> Card {
        Card {
            commit: format!("c{date}"),
            date: date.to_owned(),
            version: 1,
            package: 1,
            zones: 168,
            bytes: 90_000_000,
        }
    }

    fn kept(folder: &str, date: &str) -> Kept {
        Kept {
            folder: folder.to_owned(),
            card: card(date),
            sent: 7,
        }
    }

    /// No folder to throw away.
    const NONE: [String; 0] = [];

    fn sent(folder: &str) -> MapId {
        MapId::Sent(folder.to_owned())
    }

    #[test]
    fn the_last_two_are_kept_and_one_goes_back_with_a_press() {
        let mut maps = Maps::new(card("2027-01-01"));
        assert_eq!(maps.take(kept("a", "2027-01-02")), NONE);
        assert_eq!(
            (maps.using(), maps.before()),
            (&sent("a"), Some(&MapId::OfTheGame))
        );
        assert_eq!(maps.take(kept("b", "2027-01-03")), NONE);
        assert_eq!(maps.take(kept("c", "2027-01-04")), ["a"]);
        assert!(maps.choose(sent("b")));
        assert_eq!(
            (maps.using(), maps.before()),
            (&sent("b"), Some(&sent("c")))
        );
        assert!(!maps.choose(sent("a")), "it is gone");
        assert!(maps.choose(MapId::OfTheGame));
        assert_eq!(maps.card(), Some(&card("2027-01-01")));
        // Sent while the one of the game is in use, what nobody needs goes.
        assert_eq!(maps.take(kept("d", "2027-01-05")), ["c", "b"]);
    }

    fn again(game: &str, seen: &str, using: MapId) -> Maps {
        let all = vec![kept("a", "2027-01-05")];
        Maps::again(card(game), &card(seen), all, using, None)
    }

    #[test]
    fn an_update_of_the_game_takes_over_only_with_a_newer_map() {
        let older = again("2027-01-03", "2027-01-01", sent("a"));
        assert_eq!(older.using(), &sent("a"));
        let same_day = again("2027-01-05", "2027-01-01", sent("a"));
        assert_eq!(same_day.using(), &sent("a"), "who sent it wants it");
        let newer = again("2027-02-01", "2027-01-01", sent("a"));
        assert_eq!(newer.using(), &MapId::OfTheGame);
        assert_eq!(newer.before(), Some(&sent("a")), "one can go back");
        assert_eq!(newer.kept().len(), 1);
        let repacked = Card {
            date: "2027-02-01".to_owned(),
            ..card("2027-01-01")
        };
        let all = vec![kept("a", "2027-01-05")];
        let same = Maps::again(repacked, &card("2027-01-01"), all, sent("a"), None);
        assert_eq!(same.using(), &sent("a"), "the same map, packed later");
        // Chosen knowing of the newer one, at the next start it stays.
        let chosen = again("2027-02-01", "2027-02-01", sent("a"));
        assert_eq!(chosen.using(), &sent("a"));
    }

    #[test]
    fn a_map_that_is_gone_or_of_another_version_is_not_used() {
        let gone = again("2027-01-01", "2027-01-01", sent("z"));
        assert_eq!(gone.using(), &MapId::OfTheGame);
        assert_eq!(gone.before(), None);
        let game = Card {
            version: 2,
            ..card("2027-01-01")
        };
        let all = vec![kept("a", "2027-01-05")];
        let mut old = Maps::again(game.clone(), &game, all, sent("a"), None);
        assert_eq!(old.using(), &MapId::OfTheGame);
        assert!(!old.choose(sent("a")));
        assert_eq!(old.kept().len(), 1, "it is still there, to be said");
    }
}
