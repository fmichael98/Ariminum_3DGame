//! Every word the player reads.

use game_app::domain::car::tuning::{Group, Knob, Preset};
use game_app::domain::event::{PLAYER, Who};
use game_app::domain::mind::Level;
use game_app::domain::range::{Phase, Score};
use game_app::domain::skirmish::{Format, Rules};
use game_app::domain::weapon::Gun;
use game_app::ports::{Stage, Version};
use game_app::settings::{Foes, Hour, Motor, Pixels, Play, Quality, Resolution, Somewhere};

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
/// The keys of who is on foot, shown at the start: the key, and what it does.
pub const KEYS: [(&str, &str); 10] = [
    ("W A S D", "muovi"),
    ("Maiusc", "corri"),
    ("Spazio", "salta, tenuto: balzo"),
    ("Ctrl", "giù; di corsa scivola, in salto scavalca"),
    ("F", "torcia"),
    ("C", "cannocchiale e rotella"),
    ("V", "volo (rotella: velocità)"),
    ("M", "mappa"),
    ("F3", "numeri"),
    ("Esc", "pausa"),
];
/// Those of who has guns.
pub const GUN_KEYS: [(&str, &str); 3] = [
    ("Mouse", "spara e mira"),
    ("R", "ricarica"),
    ("1  2  Q", "armi"),
];
/// That of a match.
pub const MATCH_KEYS: [(&str, &str); 1] = [("Tab", "classifica")];
/// That of who only walks around.
pub const WALK_KEYS: [(&str, &str); 1] = [("T", "torna alla partenza")];
/// Those of the car, on the keyboard and on an Xbox pad.
pub const DRIVE_KEYS: [(&str, &str); 17] = [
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
    ("M  ·  View", "mappa"),
    ("F4", "regola la guida"),
    ("F8  ·  LB + View", "qui c'è un problema"),
    ("F3", "numeri"),
    ("Esc  ·  Menu", "pausa"),
];
/// A tape that cannot be driven.
pub const NO_CAR: &str = "la registrazione non ha un'auto da guidare";
/// The car lies on a side or on its roof.
pub const OVER: &str = "R  ·  B  rimetti in strada, o dondola con lo sterzo";
/// Those of the range.
pub const RANGE_KEYS: [(&str, &str); 2] =
    [("E", "inizia la prova"), ("T", "torna al posto di tiro")];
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
        ("W S  ·  croce", "scegli"),
        ("A D  ·  croce", "cambia"),
        ("Invio  ·  A", "conferma"),
        ("Esc  ·  B", "indietro"),
    ];
    /// One more, where there are more pages side by side.
    pub const TABS_KEY: (&str, &str) = ("Tab  ·  LB RB", "altra pagina");
    /// The pages of the settings.
    pub const TABS: [&str; 3] = ["Audio", "Video", "Comandi"];
    /// Starts a game.
    pub const GO: &str = "GIOCA";
    /// What is played.
    pub const PLAY: &str = "Modalità";
    /// Where.
    pub const PLACE: &str = "Luogo";
    /// Against whom.
    pub const FOES: &str = "Avversari";
    /// Who fights whom.
    pub const FORMAT: &str = "Scontro";
    /// How many places of one's own there are, when they are not all seen.
    pub fn so_many(many: usize) -> String {
        format!("{many} luoghi: scorri per vedere gli altri")
    }

    /// Opens the large map.
    pub const MAP: &str = "Mappa";
    /// The same, to choose where one begins.
    pub const ON_THE_MAP: &str = "Scegli sulla mappa";
    /// The places of one's own.
    pub const PLACES: &str = "I miei luoghi";
    /// Makes one of them of where one is.
    pub const KEEP_HERE: &str = "Salva dove sono";
    /// What is done with one of them.
    pub const BERTH: [&str; 3] = ["Parti da qui", "Rinomina", "Togli"];
    /// Asked before it is thrown away.
    pub const SURE: &str = "Sicuro?";
    /// When there is none.
    pub const NO_PLACES: &str =
        "Non ce n'è ancora. Mentre giochi: Esc, poi «Salva dove sono».\nOppure L sulla mappa.";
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
    /// How loud everything is.
    pub const VOLUME: &str = "Volume generale";
    /// Engine, tyres, road.
    pub const ENGINE: &str = "Motore";
    /// Shots and what they hit.
    pub const GUNS: &str = "Armi";
    /// All the rest.
    pub const AROUND: &str = "Ambiente";
    /// The voice of the engine.
    pub const MOTOR: &str = "Suono del motore";
    /// How the tyres of the car hold in a bend.
    pub const TYRES: &str = "Guida dell'auto";
    /// See [`super::TITLE`].
    pub const TUNE: &str = "Regola la guida";
    /// Rendering quality.
    pub const QUALITY: &str = "Grafica";
    /// How many pixels the picture has.
    pub const RESOLUTION: &str = "Risoluzione";
    /// How many of them are drawn.
    pub const PIXELS: &str = "Scala interna";
    /// Full screen.
    pub const FULLSCREEN: &str = "Schermo intero";
    /// Waiting for the screen.
    pub const VSYNC: &str = "Sincronia schermo";
    /// Goes back.
    pub const BACK: &str = "Indietro";
}

/// The words of the large map.
pub mod map {
    /// Its title.
    pub const TITLE: &str = "MAPPA";
    /// What is done there while one plays.
    pub const KEYS: [(&str, &str); 7] = [
        ("Trascina, W A S D  ·  levette", "sposta"),
        ("Rotella, + −  ·  RT LT", "ingrandisci"),
        ("Clic, Invio  ·  A", "destinazione"),
        ("Canc  ·  X", "togli la destinazione"),
        ("R  ·  Y", "riparti da un luogo"),
        ("L  ·  LB", "salva dove sono"),
        ("M, Esc  ·  B", "chiudi"),
    ];
    /// What is done there to choose where one begins.
    pub const CHOOSING: [(&str, &str); 4] = [
        ("Trascina, W A S D  ·  levette", "sposta"),
        ("Rotella, + −  ·  RT LT", "ingrandisci"),
        ("Clic su un luogo, Invio  ·  A", "parti da lì"),
        ("Esc  ·  B", "indietro"),
    ];
    /// Until it is drawn.
    pub const WAITING: &str = "La mappa è quasi pronta…";
    /// Where there is no name.
    pub const GROUND: &str = "Un punto della mappa";
    /// Nobody has said where they go.
    pub const NO_GOAL: &str = "Nessuna destinazione: clicca dove vuoi andare";
    /// What one does in the menu.
    pub const CHOOSE: &str = "Scegli il luogo da cui partire";

    /// Where one goes, and how far it is.
    pub fn goal(name: &str, metres: f32) -> String {
        format!("Destinazione: {name}  ·  {}", super::metres(metres))
    }

    /// What is under the pointer, and how far it is.
    pub fn under(name: &str, metres: Option<f32>) -> String {
        let far = metres.map_or_else(String::new, |far| format!("  ·  {}", super::metres(far)));
        format!("{name}{far}")
    }

    /// One is there.
    pub fn arrived(name: Option<&str>) -> String {
        name.map_or_else(
            || "Sei arrivato".to_owned(),
            |name| format!("Sei arrivato: {name}"),
        )
    }
}

/// The words of who gives a name to a place.
pub mod name {
    /// For a new one.
    pub const NEW: &str = "NUOVO LUOGO";
    /// For one that has a name already.
    pub const AGAIN: &str = "RINOMINA";
    /// What one has to do.
    pub const HINT: &str = "Scrivi il nome, oppure sceglilo lettera per lettera";
    /// When nobody knows a better one.
    pub const USUAL: &str = "Il mio luogo";
    /// Below the letters.
    pub const ACTIONS: [&str; 4] = ["Spazio", "Cancella", "Annulla", "Fatto"];
    /// The keys.
    pub const KEYS: [(&str, &str); 4] = [
        ("Frecce  ·  croce", "scegli"),
        ("Lettere  ·  A", "scrivi"),
        ("Backspace  ·  X", "cancella"),
        ("Invio  ·  Menu", "fatto"),
    ];

    /// It is kept.
    pub fn kept(name: &str) -> String {
        format!("Salvato: {name}")
    }

    /// There are too many.
    pub const FULL: &str = "Ci sono già troppi luoghi: togline qualcuno";

    /// The file cannot be written.
    pub fn not_kept(problem: &str) -> String {
        format!("I tuoi luoghi non si possono salvare: {problem}")
    }
}

/// So far, as one says it.
pub fn metres(far: f32) -> String {
    if far < 995.0 {
        format!("{:.0} m", (far / 10.0).round() * 10.0)
    } else {
        format!("{:.1} km", far / 1000.0).replace('.', ",")
    }
}

/// How fast one flies.
pub fn flight(metres_a_second: f32, hurries: bool) -> String {
    let pace = metres_a_second * if hurries { 2.0 } else { 1.0 };
    format!("VOLO  ·  {:.0} km/h  ·  rotella: velocità", pace * 3.6)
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
pub fn place(place: &Somewhere) -> String {
    match place {
        Somewhere::Place(name) => name.clone(),
        Somewhere::Everywhere => "Tutta la città".to_owned(),
        Somewhere::Mine(name) => format!("{name} (mio)"),
    }
}

/// The name of what is played.
pub fn play(play: Play) -> &'static str {
    match play {
        Play::Drive => "Guida libera",
        Play::Shooter => "Sparatutto",
        Play::Explore => "Esplora",
    }
}

/// What one does there, in a line.
pub fn about(play: Play) -> &'static str {
    match play {
        Play::Drive => "In auto per tutta la città, senza niente da vincere.",
        Play::Shooter => "Con le armi, contro sagome ferme o avversari.",
        Play::Explore => "A piedi e in volo, senza armi e senza avversari.",
    }
}

/// Against whom one shoots.
pub fn foes(foes: Foes) -> &'static str {
    match foes {
        Foes::Targets => "Bersagli",
        Foes::Fighters(Level::Easy) => "Facili",
        Foes::Fighters(Level::Normal) => "Normali",
        Foes::Fighters(Level::Hard) => "Difficili",
    }
}

/// Who fights whom.
pub fn format(format: Format) -> &'static str {
    match format {
        Format::Everyone => "Tutti contro tutti",
        Format::Sides => "A squadre",
    }
}

/// How many pixels the picture has; those of the screen, if they are known.
pub fn resolution(resolution: Resolution, screen: (u32, u32)) -> String {
    match resolution {
        Resolution::Of(wide, tall) => format!("{wide} × {tall}"),
        Resolution::Screen if screen.0 == 0 => "Quella dello schermo".to_owned(),
        Resolution::Screen => format!("{} × {} (schermo)", screen.0, screen.1),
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
        Format::Everyone => format(rules.format),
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

/// Words of the panel the driving is tuned with.
pub mod tuner {
    use super::{Group, Knob, Preset};

    /// Its title.
    pub const TITLE: &str = "REGOLA LA GUIDA";
    /// What the keys do there.
    pub const KEYS: [(&str, &str); 5] = [
        ("Tab", "gruppo"),
        ("Su Giù", "voce"),
        ("Sin. Des.", "cambia"),
        ("Invio", "fai"),
        ("F4", "chiudi"),
    ];
    /// How one goes on driving meanwhile.
    pub const MEANWHILE: &str = "Intanto si guida con W A S D, o col controller.";
    /// A line to start from one of the usual tunings.
    pub const FROM: &str = "Parti da";
    /// A line with the tunings one has kept.
    pub const MINE: &str = "Le mie";
    /// When there is none.
    pub const NONE: &str = "nessuna";
    /// A line to keep this one with a name.
    pub const KEEP: &str = "Salva con nome";
    /// While the name is written.
    pub const NAME: &str = "Nome, poi Invio";
    /// Put at the end of what is being written.
    pub const CARET: &str = "_";
    /// A line to put a group as it was.
    pub const RESET: &str = "Ripristina questo gruppo";
    /// The name of the file to send.
    pub const TO_SEND: &str = "da-mandare";
    /// A line to write the file to send.
    pub const SEND: &str = "Salva il file da mandare";

    /// What is said when a file is kept.
    pub fn kept(path: &str) -> String {
        format!("Salvato: {path}")
    }

    /// What is said when it is not.
    pub fn not_kept(problem: &str) -> String {
        format!("Non si può salvare: {problem}")
    }

    /// A tuning by its name; one that is changed is one's own.
    pub fn preset(preset: Option<Preset>) -> &'static str {
        match preset {
            Some(Preset::City) => "GTA",
            Some(Preset::Real) => "Realistica",
            Some(Preset::Before) => "Com'era",
            None => "La mia",
        }
    }

    /// A group of knobs.
    pub fn group(group: Group) -> &'static str {
        match group {
            Group::Steering => "Sterzo",
            Group::Tyres => "Gomme",
            Group::HandBrake => "Freno a mano",
            Group::Brakes => "Freni",
            Group::Engine => "Motore",
            Group::Weight => "Peso",
            Group::Camera => "Camera",
        }
    }

    /// A knob, and what it does.
    pub fn knob(knob: Knob) -> (&'static str, &'static str) {
        match knob {
            Knob::Ready => (
                "Prontezza con i tasti",
                "quanto in fretta gira il volante tenendo premuto",
            ),
            Knob::Returns => (
                "Ritorno al centro",
                "quanto in fretta torna dritto lasciando",
            ),
            Knob::Counters => (
                "Controsterzo",
                "quanto è più svelto dall'altra parte, in una sbandata",
            ),
            Knob::Touches => ("Tocchi brevi", "più alto: un tocco corto sterza meno"),
            Knob::Lock => ("Quanto gira piano", "angolo massimo delle ruote da fermi"),
            Knob::Reach => ("Quanto gira forte", "quanto chiede alle gomme in velocità"),
            Knob::Helps => ("Aiuto nelle sbandate", "quanto controsterza da sola"),
            Knob::Grip => ("Presa", "quanto tengono in curva"),
            Knob::Edge => (
                "Gradualità del limite",
                "più alto: il limite si sente arrivare prima",
            ),
            Knob::Keeps => ("Presa scivolando", "quanto resta oltre il limite"),
            Knob::Drifts => (
                "Tenuta in derapata",
                "quanto la sbandata continua dando gas",
            ),
            Knob::Scrubs => (
                "Velocità persa in curva",
                "più basso: le curve fanno rallentare meno",
            ),
            Knob::Drags => ("Quanto frena", "più basso: la derapata conserva velocità"),
            Knob::Tail => ("Presa della coda", "più bassa: la coda parte prima"),
            Knob::Swings => (
                "Velocità di rotazione",
                "quanto in fretta la coda può girare",
            ),
            Knob::Stops => ("Forza", "quanto frena"),
            Knob::Front => ("Freni davanti", "la parte che frena davanti"),
            Knob::Turning => ("Sterzo in frenata", "quanto gira ancora frenando forte"),
            Knob::Push => ("Spinta", "quanto spinge il motore"),
            Knob::Top => ("Velocità massima", "in km/h"),
            Knob::Holds => ("Freno motore", "quanto rallenta lasciando il gas"),
            Knob::Leans => ("Rollio", "quanto si piega in curva"),
            Knob::Nods => (
                "Beccheggio",
                "quanto il muso scende frenando e sale partendo",
            ),
            Knob::High => (
                "Altezza del peso",
                "più alto: si corica di più, e si ribalta prima",
            ),
            Knob::Bounces => (
                "Rimbalzo negli urti",
                "quanto torna indietro contro un muro",
            ),
            Knob::Far => ("Distanza", "metri dietro l'auto"),
            Knob::Over => ("Altezza", "metri da terra"),
            Knob::Down => ("Inclinazione", "più alto: guarda più in basso"),
            Knob::Soft => ("Morbidezza", "quanto tardi gira dietro all'auto"),
            Knob::Lags => (
                "Ritardo in accelerazione",
                "quanto resta indietro quando si spinge",
            ),
            Knob::Lens => ("Campo visivo", "quanto si vede ai lati"),
            Knob::Widens => ("Campo in velocità", "quanto si allarga andando forte"),
            Knob::Shakes => ("Scossa negli urti", "quanto trema"),
        }
    }
}

/// Words of who keeps the last moments of a drive.
pub mod tape {
    /// It has been asked, and a few seconds more are kept.
    pub const MARKED: &str = "Segnato. Ancora 3 secondi…";

    /// It is there.
    pub fn kept(path: &str) -> String {
        format!("Gli ultimi 20 secondi sono qui: {path}")
    }

    /// It is not.
    pub fn not_kept(problem: &str) -> String {
        format!("La registrazione non si può salvare: {problem}")
    }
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
    fn a_distance_is_said_as_one_says_it() {
        assert_eq!(metres(3.0), "0 m");
        assert_eq!(metres(643.0), "640 m");
        assert_eq!(metres(996.0), "1,0 km");
        assert_eq!(metres(8230.0), "8,2 km");
        assert_eq!(map::under("Arco", None), "Arco");
        assert!(flight(12.0, true).contains("86 km/h"));
    }

    #[test]
    fn a_resolution_is_in_pixels() {
        let screen = (2560, 1440);
        let of = |one| resolution(one, screen);
        assert_eq!(of(Resolution::Of(1920, 1080)), "1920 × 1080");
        assert_eq!(of(Resolution::Screen), "2560 × 1440 (schermo)");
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
