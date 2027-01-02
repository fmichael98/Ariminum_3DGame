//! What can be taken home: the game for Windows, and the map it is played in.
//!
//! One game comes with the application; the administrator can send another,
//! and the most recent of the two is the one that is given.

/// The game for Windows, as its package tells.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Game {
    /// Its version.
    pub version: String,
    /// The commit it was made from.
    pub commit: String,
    /// When it was made, from the year down: `2027-01-02T01:31`.
    pub made: String,
    /// The version of the package of the map it reads.
    pub reads: u32,
}

/// Where a game comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// It came with the application.
    Application,
    /// The administrator sent it.
    Sent,
}

impl Game {
    /// Whether it opens a map whose package is of this version.
    pub fn opens(&self, package: u32) -> bool {
        self.reads == package
    }

    /// Whether it was made before another.
    pub fn is_older_than(&self, other: &Self) -> bool {
        self.made < other.made
    }
}

/// Which of the two is given. As recent, the one that was sent: who sent it
/// wants it.
pub fn given(application: Option<&Game>, sent: Option<&Game>) -> Option<Origin> {
    match (application, sent) {
        (Some(application), Some(sent)) if sent.is_older_than(application) => {
            Some(Origin::Application)
        }
        (_, Some(_)) => Some(Origin::Sent),
        (Some(_), None) => Some(Origin::Application),
        (None, None) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(made: &str) -> Game {
        Game {
            version: "0.1.0".to_owned(),
            commit: "abc".to_owned(),
            made: made.to_owned(),
            reads: 1,
        }
    }

    #[test]
    fn the_most_recent_is_given() {
        let (old, new) = (game("2027-01-02T01:31"), game("2027-01-02T09:00"));
        assert_eq!(given(Some(&old), Some(&new)), Some(Origin::Sent));
        assert_eq!(given(Some(&new), Some(&old)), Some(Origin::Application));
        assert_eq!(given(Some(&old), Some(&old)), Some(Origin::Sent));
        assert_eq!(given(Some(&old), None), Some(Origin::Application));
        assert_eq!(given(None, Some(&old)), Some(Origin::Sent));
        assert_eq!(given(None, None), None);
    }

    #[test]
    fn a_game_opens_the_maps_of_its_own_format() {
        assert!(game("2027-01-02").opens(1));
        assert!(!game("2027-01-02").opens(2));
    }
}
