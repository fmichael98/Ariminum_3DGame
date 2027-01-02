//! `luci.json`: the lights of the night. The file is younger than the format:
//! a package may not have it.

use game_app::scenery::{Beam, Lamp};
use game_domain::math::{facing, sight, to_world, yaw_of_bearing};
use glam::{Vec2, Vec3};
use serde::Deserialize;
use serde_json::Value;

/// The colour of a street lamp, where the map does not say one we can read.
const LAMPLIGHT: [f32; 3] = [1.0, 0.72, 0.4];

#[derive(Debug, Deserialize)]
struct File {
    campi: Vec<String>,
    valori: Vec<Vec<Value>>,
}

/// Reads the file: each light with the number of its row. A row that is not a
/// light is left out.
pub fn read(text: &[u8]) -> Result<Vec<(u32, Lamp)>, serde_json::Error> {
    let file: File = serde_json::from_slice(text)?;
    let column = |name: &str| file.campi.iter().position(|field| field == name);
    let columns = Columns {
        kind: column("tipo"),
        x: column("x"),
        y: column("y"),
        height: column("quota"),
        bearing: column("bussola"),
        tilt: column("alzo"),
        opening: column("apertura"),
        colour: column("colore"),
        reach: column("portata"),
        source: column("da"),
    };
    Ok(file
        .valori
        .iter()
        .enumerate()
        .filter_map(|(at, row)| Some((at as u32, columns.lamp(row)?)))
        .collect())
}

/// Where each thing is in a row: by name, because columns may be added.
struct Columns {
    kind: Option<usize>,
    x: Option<usize>,
    y: Option<usize>,
    height: Option<usize>,
    bearing: Option<usize>,
    tilt: Option<usize>,
    opening: Option<usize>,
    colour: Option<usize>,
    reach: Option<usize>,
    source: Option<usize>,
}

impl Columns {
    fn lamp(&self, row: &[Value]) -> Option<Lamp> {
        let cell = |at: Option<usize>| at.and_then(|at| row.get(at));
        let number = |at: Option<usize>| cell(at).and_then(Value::as_f64).map(|n| n as f32);
        let plan = Vec2::new(number(self.x)?, number(self.y)?);
        let yaw = number(self.bearing).map(yaw_of_bearing);
        let beam = match (cell(self.kind).and_then(Value::as_str), yaw) {
            (Some("faro"), Some(yaw)) => Beam::Cone {
                axis: sight(yaw, number(self.tilt).unwrap_or(0.0).to_radians()),
                half: (number(self.opening).unwrap_or(60.0) / 2.0).to_radians(),
            },
            (Some("lanterna"), Some(yaw)) => Beam::FromAWall(to_world(facing(yaw), 0.0)),
            // A lamp, or a kind of light we do not know yet.
            _ => Beam::Around,
        };
        let colour = cell(self.colour)
            .and_then(Value::as_str)
            .and_then(colour_of);
        let reach = number(self.reach)
            .filter(|reach| *reach > 0.0)
            .unwrap_or(20.0);
        let at: Vec3 = to_world(plan, number(self.height)?);
        let guessed = cell(self.source).and_then(Value::as_str) == Some("stimato");
        Some(Lamp {
            at,
            beam,
            colour: colour.unwrap_or(LAMPLIGHT),
            reach,
            shown: !(guessed && beam == Beam::Around),
            on: None,
        })
    }
}

/// `#rrggbb` as three numbers from 0 to 1.
fn colour_of(text: &str) -> Option<[f32; 3]> {
    let digits = text.strip_prefix('#').filter(|digits| digits.len() == 6)?;
    let whole = u32::from_str_radix(digits, 16).ok()?;
    Some([16, 8, 0].map(|shift| (whole >> shift & 0xFF) as f32 / 255.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lamps_lanterns_and_floodlights_are_told_apart() {
        let text = r##"{"campi": ["tipo","x","y","alto","quota","bussola","alzo","apertura","colore","portata","da"],
            "valori": [
            ["lampione", 1, 2, 4.2, 9.2, null, null, null, "#ffb765", 20, "mappa"],
            ["lampione", 1, 2, 8, 9.2, null, null, null, "#ffb765", 28, "stimato"],
            ["lanterna", 1, 2, 5, 10, 90, null, null, "#ff0000", 28, "stimato"],
            ["faro", 1, 2, 0, 5, 0, 90, 80, "bah", 14, "visto"],
            ["sole artificiale", 0, 0, 1, 1, null, null, null, null, null, "visto"],
            ["rotto"]]}"##;
        let lamps = read(text.as_bytes()).expect("the lights");
        let rows: Vec<u32> = lamps.iter().map(|(row, _)| *row).collect();
        assert_eq!(rows, [0, 1, 2, 3, 4]);
        let lamps: Vec<Lamp> = lamps.into_iter().map(|(_, lamp)| lamp).collect();
        assert!(
            lamps[0].shown && !lamps[1].shown,
            "a guessed pole is not drawn"
        );
        let lamps = [&lamps[..1], &lamps[2..]].concat();
        assert_eq!(
            (lamps[0].at, lamps[0].beam),
            (Vec3::new(1.0, 9.2, -2.0), Beam::Around)
        );
        let Beam::FromAWall(away) = lamps[1].beam else {
            panic!("a lantern")
        };
        assert!(away.distance(Vec3::X) < 1e-5);
        assert_eq!((lamps[1].colour, lamps[1].reach), ([1.0, 0.0, 0.0], 28.0));
        let Beam::Cone { axis, half } = lamps[2].beam else {
            panic!("a floodlight")
        };
        assert!(axis.distance(Vec3::Y) < 1e-5 && (half.to_degrees() - 40.0).abs() < 1e-3);
        assert_eq!((lamps[2].colour, lamps[3].reach), (LAMPLIGHT, 20.0));
    }
}
