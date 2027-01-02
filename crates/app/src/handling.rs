//! How the car drives, as a short file a person can read, change and send:
//! lines `name = value`. What is not understood is left at its usual value.

use game_domain::car::tuning::{Knob, Tuning};

/// What every file begins with.
const HEAD: &str = "# Ariminum: regolazioni della guida";

/// The lines of a tuning.
pub fn lines(tuning: &Tuning) -> String {
    let line = |knob: &Knob| format!("{} = {}\n", knob.spec().key, number(tuning.get(*knob)));
    Knob::ALL.iter().map(line).collect()
}

/// A number with no more digits than a knob has.
fn number(value: f32) -> String {
    let text = format!("{value:.3}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// A whole file.
pub fn write(name: &str, tuning: &Tuning) -> String {
    format!("{HEAD}\n# nome: {name}\n{}", lines(tuning))
}

/// Puts one line in a tuning; `false` if it is not one of its own.
pub fn read_line(line: &str, tuning: &mut Tuning) -> bool {
    let Some((name, value)) = line.split_once('=') else {
        return false;
    };
    let Some(knob) = Knob::named(name.trim()) else {
        return false;
    };
    let value = value.trim().replace(',', ".");
    tuning.set(knob, value.parse().unwrap_or(f32::NAN));
    true
}

/// What [`write()`] wrote, or what a person changed of it.
pub fn read(text: &str) -> Tuning {
    let mut tuning = Tuning::default();
    for line in text.lines() {
        read_line(line, &mut tuning);
    }
    tuning
}

/// A name that can be that of a file everywhere: letters, digits, a few
/// signs; `None` if nothing is left of it.
pub fn file_name(name: &str) -> Option<String> {
    let good = |one: &char| one.is_alphanumeric() || matches!(one, ' ' | '-' | '_');
    let name: String = name.chars().filter(good).take(32).collect();
    let name = name.trim();
    (!name.is_empty()).then(|| name.to_owned())
}

#[cfg(test)]
mod tests {
    use game_domain::car::tuning::Preset;

    use super::*;

    #[test]
    fn what_is_written_is_read_back() {
        for preset in Preset::ALL {
            let mut tuning = Tuning::of(preset);
            tuning.turn(Knob::Grip, -2);
            tuning.turn(Knob::Down, -3);
            assert_eq!(read(&write("prova", &tuning)), tuning);
        }
    }

    #[test]
    fn a_hand_may_write_it_and_nonsense_does_nothing() {
        let tuning = read("gomme.presa = 1,2\nfreni.forza = tanta\nche cosa?\nx = 3");
        assert!((tuning.get(Knob::Grip) - 1.2).abs() < 1e-4);
        assert_eq!(tuning.get(Knob::Stops), Tuning::default().get(Knob::Stops));
    }

    #[test]
    fn a_name_is_no_path() {
        assert_eq!(file_name(" ../la mia/1 "), Some("la mia1".to_owned()));
        assert_eq!(file_name("/.."), None);
    }
}
