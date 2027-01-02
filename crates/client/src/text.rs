//! Every word the player reads.

use game_app::domain::car::Tyres;
use game_app::domain::event::{PLAYER, Who};
use game_app::domain::mind::Level;
use game_app::domain::range::{Phase, Score};
use game_app::domain::skirmish::{Format, Rules};
use game_app::domain::weapon::Gun;
use game_app::ports::{Stage, Version};
use game_app::settings::{EVERYWHERE, Hour, Motor, Pixels, Play, Quality};

/// The name of the game: the city as the Romans called it.
pub const TITLE: &str = "ARIMINUM";
/// Under it.
pub const SUBTITLE: &str = "Rimini, centro storico";
/// The first thing said while waiting.
pub const STARTING: &str = "Un momento…";
/// While the pieces of the city are prepared.
pub const DRESSING: &str = "Vesto la città…";
/// While one waits for what is around the place where one begins.
pub const WAITING: &str = "Un momento: si comincia appena la zona è pronta";
/// The licence of the map asks for this line.
pub const CREDIT: &str = "Mappa © OpenStreetMap contributors (ODbL) · rilievi: Regione Emilia-Romagna (CC BY 4.0) · catasto: Agenzia delle Entrate (CC BY 4.0) · texture: Poly Haven (CC0)";
/// When the city cannot be shown.
pub const FAILED: &str = "Il gioco non può partire";
/// What to do about it.
pub const FAILED_HINT: &str = "La cartella «rimini-mappa» va messa accanto al programma, oppure: --map CARTELLA.   Esc per uscire.";
/// While the game waits.
pub const PAUSED: &str = "PAUSA";
/// Title of the page with the sources.
pub const CREDITS: &str = "CREDITI";
/// What is not of the map and not ours.
pub const OUR_CREDITS: &str = "Figure e animazioni: Quaternius, Universal Animation Library (CC0)\nAuto: «Toyota RAV4 5door 2000» di Nieve5677, sketchfab.com/iori308408 (CC BY 4.0), alleggerita e modificata\nPassi e colpi: Kenney, Impact Sounds (CC0)\nCaratteri: Barlow, The Barlow Project Authors (SIL Open Font License)\nMotore: Bevy (MIT / Apache 2.0) · contatti dell'auto: Rapier, di Dimforge (Apache 2.0)\nSuoni del motore: Stunt Rally, di CryHam (CC BY 4.0); Iwan «qubodup» Gabovitch (GPL); scarichi di engine-sim, di Ange Yaghi (MIT); rielaborati\nArmi, spari, luci e regole sono fatti per questo gioco. Fatti e persone sono inventati.";
/// The keys everybody has, shown at the start: the key, and what it does.
pub const KEYS: [(&str, &str); 14] = [
    ("W A S D", "muovi"),
    ("Maiusc", "corri"),
    ("Spazio", "salta, tenuto: balzo"),
    ("Ctrl", "giù; di corsa scivola, in salto scavalca"),
    ("Mouse", "spara e mira"),
    ("R", "ricarica"),
    ("1 2", "armi"),
    ("F", "torcia"),
    ("C", "cannocchiale e rotella"),
    ("M", "mappa (tieni premuto)"),
    ("V", "volo"),
    ("Tab", "classifica"),
    ("F3", "numeri"),
    ("Esc", "pausa"),
];
/// Those of the car, on the keyboard and on an Xbox pad.
pub const DRIVE_KEYS: [(&str, &str); 15] = [
    ("W  ·  RT", "gas"),
    ("S  ·  LT", "freno, retromarcia"),
    ("W + S  ·  RT + LT", "sgommata"),
    ("A D  ·  LS", "sterzo"),
    ("Spazio  ·  A, RB", "freno a mano"),
    ("Maiusc Ctrl  ·  LS", "in volo: muso giù, su"),
    ("Mouse  ·  RS", "guardati intorno"),
    ("X  ·  R3", "guarda dietro (tieni premuto)"),
    ("C  ·  Y", "visuale"),
    ("F  ·  X", "fari"),
    ("N  ·  croce su", "suono del motore"),
    ("R  ·  B", "rimetti in strada"),
    ("M  ·  View", "mappa (tieni premuto)"),
    ("F3", "numeri"),
    ("Esc  ·  Menu", "pausa"),
];
/// The car lies on a side or on its roof.
pub const OVER: &str = "R  ·  B  rimetti in strada, o dondola con lo sterzo";
/// Those of the range.
pub const RANGE_KEYS: [(&str, &str); 2] = [("E", "inizia la prova"), ("T", "torna al poligono")];
/// Going down.
pub const DOWN: &str = "A TERRA";
/// Out of the arena.
pub const COME_BACK: &str = "Torna nella zona dello scontro";
/// After a match.
pub const AGAIN: &str = "E: rivincita     Esc: menu";
/// The names of the two sides; the first is the player's.
pub const SIDES: [&str; 2] = ["BORGO", "MARINA"];

/// The words of the pages one chooses from.
pub mod menu {
    /// How one moves in a page.
    pub const KEYS: [(&str, &str); 4] = [
        ("W S", "scegli"),
        ("A D", "cambia"),
        ("Invio  ·  A", "conferma"),
        ("Esc  ·  B", "indietro"),
    ];
    /// Starts a game.
    pub const GO: &str = "GIOCA";
    /// What is played.
    pub const PLAY: &str = "Modalità";
    /// Where.
    pub const PLACE: &str = "Luogo";
    /// Against whom.
    pub const LEVEL: &str = "Avversari";
    /// When.
    pub const HOUR: &str = "Ora";
    /// How it feels.
    pub const SETTINGS: &str = "Impostazioni";
    /// Sources.
    pub const CREDITS: &str = "Crediti";
    /// Closes the game.
    pub const QUIT: &str = "Esci dal gioco";
    /// Goes on.
    pub const RESUME: &str = "RIPRENDI";
    /// Leaves the match.
    pub const LEAVE: &str = "Torna al menu";
    /// Speed of the mouse.
    pub const MOUSE: &str = "Velocità mouse";
    /// Field of view.
    pub const VIEW: &str = "Campo visivo";
    /// Loudness.
    pub const VOLUME: &str = "Volume";
    /// The voice of the engine.
    pub const MOTOR: &str = "Suono del motore";
    /// How the tyres of the car hold in a bend.
    pub const TYRES: &str = "Tenuta in curva";
    /// Rendering quality.
    pub const QUALITY: &str = "Grafica";
    /// How many pixels are drawn.
    pub const PIXELS: &str = "Risoluzione";
    /// Full screen.
    pub const FULLSCREEN: &str = "Schermo intero";
    /// Waiting for the screen.
    pub const VSYNC: &str = "Sincronia schermo";
    /// Goes back.
    pub const BACK: &str = "Indietro";
}

/// How the fighters are called; the first is the player. Names of ours, from
/// the kitchen, the sea and the wind.
const FIGHTERS: [&str; 12] = [
    "TU",
    "Garbino",
    "Sardoncino",
    "Cocalo",
    "Piadina",
    "Mora",
    "Saraghina",
    "Bragozzo",
    "Canocchia",
    "Squacquerone",
    "Zanzara",
    "Burdel",
];

/// The name of a fighter.
pub fn fighter(who: Who) -> &'static str {
    FIGHTERS.get(who).copied().unwrap_or("Qualcuno")
}

/// A place as the menu calls it.
pub fn place(name: &str) -> &str {
    if name == EVERYWHERE {
        "Tutta la città"
    } else {
        name
    }
}

/// The name of what is played.
pub fn play(play: Play) -> &'static str {
    match play {
        Play::Everyone => "Tutti contro tutti",
        Play::Sides => "A squadre",
        Play::Range => "Poligono",
        Play::Drive => "Guida libera",
    }
}

/// How good the opponents are.
pub fn level(level: Level) -> &'static str {
    match level {
        Level::Easy => "Facili",
        Level::Normal => "Normali",
        Level::Hard => "Difficili",
    }
}

/// The hour.
pub fn hour(hour: Hour) -> &'static str {
    match hour {
        Hour::Night => "Notte",
        Hour::Day => "Giorno",
    }
}

/// How many of the pixels of the screen are drawn.
pub fn pixels(pixels: Pixels) -> String {
    match pixels {
        Pixels::Auto => "Automatica".to_owned(),
        Pixels::Part(part) => format!("{part}%"),
    }
}

/// How the tyres hold.
pub fn tyres(tyres: Tyres) -> &'static str {
    match tyres {
        Tyres::Generous => "Generosa",
        Tyres::Real => "Vera",
    }
}

/// The voice of the engine.
pub fn motor(motor: Motor) -> &'static str {
    match motor {
        Motor::Rumble => "Rombo leggero",
        Motor::Recorded => "Registrato",
        Motor::Boxer => "Boxer",
        Motor::Six => "Sei cilindri",
    }
}

/// What is said while one changes it.
pub fn motor_now(motor: Motor) -> String {
    format!("Motore: {}", self::motor(motor).to_lowercase())
}

/// The quality of the picture.
pub fn quality(quality: Quality) -> &'static str {
    match quality {
        Quality::Low => "Bassa",
        Quality::Medium => "Media",
        Quality::High => "Alta",
    }
}

/// Yes or no.
pub fn yes(yes: bool) -> &'static str {
    if yes { "Sì" } else { "No" }
}

/// The middle of a line of the chronicle: how somebody was brought down.
pub fn how(name: Gun, head: bool) -> String {
    let head = if head { " · TESTA" } else { "" };
    format!("{}{head}", gun(name))
}

/// Who went down for having left the arena, or in the river.
pub const OUTSIDE: &str = "FUORI GIOCO";

/// The word under the cross when the player brings somebody down.
pub fn brought_down(who: Who, head: bool, streak: u32) -> String {
    let how = if head { " · alla testa" } else { "" };
    let more = match streak {
        0..=2 => String::new(),
        many => format!(" · {many} di fila"),
    };
    format!("{} a terra{how}{more}", fighter(who))
}

/// Under the largest words when the player is down.
pub fn down_by(by: Who, seconds: f32) -> String {
    let who = if by == PLAYER {
        "Fuori dalla zona, o in acqua".to_owned()
    } else {
        format!("Ti ha colpito {}", fighter(by))
    };
    format!("{who} · torni fra {}", seconds.ceil())
}

/// Before the match: what is to be done.
pub fn goal(rules: &Rules) -> String {
    let who = match rules.format {
        Format::Everyone => "Tutti contro tutti",
        Format::Sides => "Borgo contro Marina",
    };
    format!("{who} · vince chi arriva a {}", rules.goal)
}

/// Over the table.
pub fn table_title(rules: &Rules) -> String {
    goal(rules).to_uppercase()
}

/// How the match went for the player.
pub fn outcome(won: Option<bool>) -> &'static str {
    match won {
        Some(true) => "VITTORIA",
        Some(false) => "SCONFITTA",
        None => "PARI",
    }
}

/// How far one has driven.
pub fn driven(metres: f32) -> String {
    format!("{:.1} km", metres / 1000.0).replace('.', ",")
}

/// Minutes and seconds.
pub fn clock(seconds: f32) -> String {
    let seconds = seconds.max(0.0).ceil() as u32;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// Which version of something one is looking at, in a line; what is not known
/// is left out.
pub fn version(of: &str, version: &Version) -> String {
    let told = [&version.branch, &version.commit, &version.date];
    let told: Vec<&str> = told
        .into_iter()
        .map(|part| part.trim())
        .filter(|part| !part.is_empty())
        .collect();
    if told.is_empty() {
        return format!("{of}: versione non scritta");
    }
    format!("{of}: {}", told.join(" · "))
}

/// The versions of the map and of the game, one under the other.
pub fn versions(map: Option<&Version>, game: &Version) -> String {
    let map = map.map(|map| version("Mappa", map) + "\n");
    map.unwrap_or_default() + &version("Gioco", game)
}

/// What is being done while waiting.
pub fn stage(stage: Stage) -> &'static str {
    match stage {
        Stage::Reading => "Leggo la mappa…",
        Stage::Sorting => "Preparo muri e strade per i colpi…",
    }
}

/// How much of the city has been dressed, from 0 to 1.
pub fn dressed(part: f32) -> String {
    format!("Vesto la città: {:.0}%", (part * 100.0).floor())
}

/// The name of a gun.
pub fn gun(gun: Gun) -> &'static str {
    match gun {
        Gun::Corso => "CORSO",
        Gun::Pigna => "PIGNA",
    }
}

/// The large line at the top: the clock, or what to do.
pub fn headline(phase: Phase) -> String {
    match phase {
        Phase::Practice => "TIRO LIBERO".to_owned(),
        Phase::Countdown(left) => format!("{}", left.seconds().ceil()),
        Phase::Running(left, _) => clock(left.seconds()),
        Phase::Over(score) => format!("{} PUNTI", score.points),
    }
}

/// The line under it.
pub fn subline(phase: Phase) -> String {
    let told = |score: Score| {
        let accuracy = score
            .accuracy()
            .map_or_else(String::new, |part| format!(" · mira {part}%"));
        format!(
            "{} a terra · {} alla testa{accuracy}",
            score.downed, score.heads
        )
    };
    match phase {
        Phase::Practice => "E per la prova a tempo: un minuto".to_owned(),
        Phase::Countdown(_) => "Pronti…".to_owned(),
        Phase::Running(_, score) => format!("{} punti · {}", score.points, told(score)),
        Phase::Over(score) => format!("{} · E per riprovare", told(score)),
    }
}

/// How many somebody brought down, on the board.
pub fn kills(count: u32) -> String {
    counted(count, "kill", "kills")
}

/// How many times somebody was brought down, on the board.
pub fn deaths(count: u32) -> String {
    counted(count, "death", "deaths")
}

fn counted(count: u32, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

#[cfg(test)]
mod tests {
    use game_app::domain::skirmish::MOST;
    use game_app::domain::units::Ticks;

    use super::*;

    #[test]
    fn the_board_counts_kills_and_deaths() {
        assert_eq!((kills(3), kills(1)), ("3 kills".into(), "1 kill".into()));
        assert_eq!(
            (deaths(0), deaths(1)),
            ("0 deaths".into(), "1 death".into())
        );
    }

    #[test]
    fn a_version_says_what_it_knows() {
        let mut map = Version {
            branch: "foto/centro-cavour".to_owned(),
            commit: "7077657".to_owned(),
            date: "2027-01-02".to_owned(),
        };
        let whole = "Mappa: foto/centro-cavour · 7077657 · 2027-01-02";
        assert_eq!(version("Mappa", &map), whole);
        map.branch.clear();
        let game = Version::default();
        assert_eq!(
            versions(Some(&map), &game),
            "Mappa: 7077657 · 2027-01-02\nGioco: versione non scritta"
        );
        assert!(!versions(None, &game).contains("Mappa"));
    }

    #[test]
    fn everybody_has_a_name_of_their_own() {
        let names: std::collections::HashSet<_> = (0..MOST).map(fighter).collect();
        assert_eq!(names.len(), MOST);
        assert_eq!(how(Gun::Corso, true), "CORSO · TESTA");
        assert_eq!(brought_down(2, false, 3), "Sardoncino a terra · 3 di fila");
    }

    #[test]
    fn the_clock_and_the_result_are_written() {
        let score = Score {
            points: 250,
            downed: 2,
            heads: 1,
            shots: 5,
            hits: 4,
        };
        assert_eq!(headline(Phase::Running(Ticks(3600), score)), "1:00");
        assert_eq!(headline(Phase::Running(Ticks(61), score)), "0:02");
        assert_eq!(headline(Phase::Countdown(Ticks(1))), "1");
        assert_eq!(headline(Phase::Over(score)), "250 PUNTI");
        assert_eq!(
            subline(Phase::Over(score)),
            "2 a terra · 1 alla testa · mira 80% · E per riprovare"
        );
        assert!(!subline(Phase::Running(Ticks(9), Score::default())).contains("mira"));
    }
}
