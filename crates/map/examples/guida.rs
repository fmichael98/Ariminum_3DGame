//! How the car drives, measured: `docs/GUIDA.md` says how to use it.
//!
//! `guida misure [FILE…]`: the tunings one starts from, and those of some
//! files, in a few numbers. `guida traccia COSA KMH FILE|gta|… USCITA.csv`: a
//! manoeuvre step by step. `guida strade PACCHETTO EST,NORD,GRADI,METRI…`:
//! somebody with keys and somebody with a stick along real streets.
//! `guida rileggi REGISTRAZIONE PACCHETTO USCITA.csv`: what a player sent.
//! `guida nastro PACCHETTO EST,NORD,GRADI,METRI FILE|gta|… KMH COSA USCITA`:
//! the same kind of file, made by nobody: `tasti` and `leva` follow the
//! street, the names of `traccia` do that once they are fast enough.

use std::error::Error;
use std::fmt::Write as _;
use std::sync::Arc;

use game_app::ports::CitySource;
use game_app::reel::{Facts, Tape};
use game_app::session::{Input, Mode, Session};
use game_app::settings::EVERYWHERE;
use game_app::trial::{Driver, Feel, Moment, Route, Trick, film, follow, looks, on_screen, slides};
use game_app::{chase, handling};
use game_domain::car::tuning::{Preset, Tuning};
use game_domain::car::{By, Car, Pedals};
use game_domain::drive::Drive;
use game_domain::fixtures;
use game_domain::math::{to_world, yaw_of_bearing};
use game_domain::units::{Axis, DT, TICK_RATE};
use game_domain::world::World;
use game_map::Package;
use glam::Vec2;

type Done = Result<(), Box<dyn Error>>;

fn main() -> Done {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["misure", files @ ..] => measures(files),
        ["traccia", what, kmh, how, out] => trace(what, kmh.parse()?, how, out),
        ["strade", package, places @ ..] => streets(package, places),
        ["rileggi", tape, package, out] => replay(tape, package, out),
        ["nastro", package, place, how, kmh, what, out] => {
            make(package, place, &tuning(how)?, kmh.parse()?, what, out)
        }
        _ => Err("misure | traccia | strade | rileggi".into()),
    }
}

/// A tuning by the name of a preset or of a file.
fn tuning(how: &str) -> Result<Tuning, Box<dyn Error>> {
    let preset = Preset::ALL.into_iter().find(|one| one.key() == how);
    Ok(match preset {
        Some(preset) => Tuning::of(preset),
        None => handling::read(&std::fs::read_to_string(how)?),
    })
}

fn all(files: &[&str]) -> Result<Vec<(String, Tuning)>, Box<dyn Error>> {
    let presets = Preset::ALL.iter().map(|one| one.key());
    let names = presets.chain(files.iter().copied());
    names
        .map(|name| Ok((name.to_owned(), tuning(name)?)))
        .collect()
}

fn city(package: &str) -> Result<Arc<World>, Box<dyn Error>> {
    let city = Package(package.into()).load(&mut |_| {})?;
    Ok(Arc::new(city.world))
}

fn most(film: &[Moment], of: impl Fn(&Moment) -> f32) -> f32 {
    film.iter().map(of).fold(f32::MIN, f32::max)
}

/// The first moment something is true, in seconds.
fn when(film: &[Moment], is: impl Fn(&Moment) -> bool) -> f32 {
    film.iter()
        .position(is)
        .map_or(f32::NAN, |at| (at + 1) as f32 * DT)
}

fn measures(files: &[&str]) -> Done {
    let world = fixtures::plain();
    for (name, tuning) in all(files)? {
        println!("== {name}");
        for kmh in [30.0, 60.0, 100.0, 140.0] {
            let touch = Trick::Touch.film(&world, &tuning, kmh);
            let hold = Trick::Hold.film(&world, &tuning, kmh);
            let steady = hold[80].car.turning();
            let part = |part: f32| when(&hold, |one| one.car.turning() > steady * part);
            let (half, whole) = (part(0.5), part(0.9));
            let after = &hold[90..];
            let back = when(after, |one| one.car.turning().abs() < steady * 0.1);
            let past = most(after, |one| -one.car.turning()) / steady;
            let speed = hold[80].car.velocity().length();
            println!(
                "{kmh:>4} km/h  tocco {:.1}°  metà giro {half:.2}s  tutto {whole:.2}s  \
                 torna {back:.2}s  oltre {:.0}%  g {:.2}  raggio {:.1}m  di traverso {:.1}°  \
                 rollio {:.1}+{:.1}°  camera indietro {:.1}°",
                (touch[0].car.yaw() - touch[110].car.yaw()).to_degrees(),
                past * 100.0,
                steady * speed / 9.81,
                speed / steady,
                most(&hold, |one| slides(&one.car).abs()).to_degrees(),
                most(&hold, |one| one.car.roll().abs()).to_degrees(),
                most(&hold, |one| one.car.towards(&one.car, 1.0).lean.x.abs()).to_degrees(),
                most(&hold, |one| lag(one).abs()).to_degrees(),
            );
        }
        for kmh in [45.0, 60.0, 80.0] {
            let slide = Trick::Slide.film(&world, &tuning, kmh);
            let speed = |at: usize| slide[at.min(slide.len() - 1)].car.velocity().length() * 3.6;
            let wide = |one: &Moment| -slides(&one.car).to_degrees();
            let held = slide.iter().filter(|one| wide(one) > 15.0).count() as f32 * DT;
            println!(
                "derapata da {kmh}: dopo il freno a mano {:.0} km/h e {:.0}° di coda; \
                 al massimo {:.0}°, tenuta {held:.1}s; a 2s {:.0} km/h, a 3.5s {:.0}; alla fine {:.1}°",
                speed(42),
                wide(&slide[42]),
                most(&slide, wide),
                speed(120),
                speed(210),
                wide(&slide[slide.len() - 1]),
            );
        }
        let stop = Trick::Stop.film(&world, &tuning, 100.0);
        let still = when(&stop, |one| one.car.speed() < 0.3);
        let nod = |one: &Moment| {
            let lean = one.car.towards(&one.car, 1.0).lean.y;
            (one.car.pitch() + lean).to_degrees()
        };
        println!(
            "frena da 100 in {still:.2}s, {:.1}m, muso giù {:.1}°",
            stop[0]
                .car
                .at()
                .distance(stop[(still / DT) as usize - 1].car.at()),
            most(&stop, |one| -nod(one))
        );
        let car = parked(&tuning);
        let go = film(&world, car, 900, |_, _| Some(Pedals::foot(1.0)));
        let to = |kmh: f32| when(&go, |one| one.car.speed() * 3.6 > kmh);
        let far = |one: &Moment| away(one);
        println!(
            "0-50 {:.2}s 0-100 {:.2}s  muso su {:.1}°  camera da {:.2} a {:.2}m, frenando {:.2}m",
            to(50.0),
            to(100.0),
            most(&go, nod),
            far(&go[0]),
            most(&go[..240], far),
            -most(&stop, |one| -far(one)),
        );
        for (road, route) in roads() {
            for by in [By::Keys, By::Stick] {
                for kmh in [40.0, 60.0, 80.0] {
                    let (_, feel) = follow(&world, &tuning, &route, by, kmh);
                    println!("{road:<9} {}", say(by, kmh, &feel));
                }
            }
        }
    }
    Ok(())
}

fn parked(tuning: &Tuning) -> Car {
    let mut car = Car::parked(&fixtures::plain(), Vec2::new(0.0, -1700.0), 0.0);
    car.fit(*tuning);
    car
}

/// Roads six metres wide on an open ground.
fn roads() -> [(&'static str, Route); 4] {
    let from = Vec2::new(0.0, -1500.0);
    let of = |bends: &[(f32, f32)]| Route::of_bends(from, bends);
    let weave = [
        (40.0, 0.0),
        (25.0, 35.0),
        (25.0, -70.0),
        (25.0, 70.0),
        (25.0, -35.0),
    ];
    let corner = [
        (60.0, 0.0),
        (16.0, 90.0),
        (50.0, 0.0),
        (16.0, -90.0),
        (60.0, 0.0),
    ];
    let hairpin = [(60.0, 0.0), (22.0, 180.0), (60.0, 0.0)];
    [
        ("diritta", of(&[(400.0, 0.0)])),
        (
            "slalom",
            of(&[&weave[..], &weave[1..], &[(40.0, 0.0)]].concat()),
        ),
        ("angoli", of(&corner)),
        ("tornante", of(&hairpin)),
    ]
}

fn say(by: By, kmh: f32, feel: &Feel) -> String {
    format!(
        "{} a {kmh:>3}: media {:.0} km/h, dalla linea {:.2}m (al peggio {:.2}), tasti {:.1}, zigzag {:.1} \
         ogni 10s, di traverso {:.0}°, camera scatti {:.0} avanti-indietro {:.1}/min, nel quadro {:.2}",
        if by == By::Keys { "tasti" } else { "leva " },
        feel.kmh,
        feel.aside,
        feel.most_aside,
        feel.presses,
        feel.zigzags,
        feel.slid,
        feel.jerks,
        feel.pumps,
        feel.off_middle,
    )
}

/// How far the eyes look to a side of where the car does.
fn lag(moment: &Moment) -> f32 {
    game_domain::math::wrap_angle(looks(&moment.shot) - moment.car.yaw())
}

fn away(moment: &Moment) -> f32 {
    let car = to_world(moment.car.at(), moment.car.height());
    moment.shot.eyes.distance(car)
}

const HEAD: &str = "t,est,nord,direzione,kmh,sterzo,gas,freno,mano,ruote,traverso,giro,rollio,beccheggio,\
     lontana,sguardo,nelquadro,campo,linea";

fn row(text: &mut String, step: usize, one: &Moment) {
    let (car, pedals) = (&one.car, &one.pedals);
    let lean = car.towards(car, 1.0).lean;
    let foot = |axis: Axis| axis.get();
    let _ = writeln!(
        text,
        "{:.4},{:.3},{:.3},{:.3},{:.2},{:.2},{:.2},{:.2},{},{:.2},{:.2},{:.2},{:.2},{:.2},{:.3},{:.2},{:.3},{:.3},{:.2}",
        (step + 1) as f32 * DT,
        car.at().x,
        car.at().y,
        car.yaw().to_degrees(),
        car.velocity().length() * 3.6,
        foot(pedals.steer),
        foot(pedals.gas),
        foot(pedals.brake),
        u8::from(pedals.hand_brake),
        car.steer().to_degrees(),
        slides(car).to_degrees(),
        car.turning().to_degrees(),
        (car.roll() + lean.x).to_degrees(),
        (car.pitch() + lean.y).to_degrees(),
        away(one),
        lag(one).to_degrees(),
        on_screen(one),
        one.shot.wide,
        one.aside,
    );
}

fn write(film: &[Moment], out: &str) -> Done {
    let mut text = format!("{HEAD}\n");
    for (step, one) in film.iter().enumerate() {
        row(&mut text, step, one);
    }
    std::fs::write(out, text)?;
    Ok(())
}

fn trace(what: &str, kmh: f32, how: &str, out: &str) -> Done {
    write(
        &trick(what)?.film(&fixtures::plain(), &tuning(how)?, kmh),
        out,
    )
}

fn trick(what: &str) -> Result<Trick, Box<dyn Error>> {
    Ok(match what {
        "tocco" => Trick::Touch,
        "tasto" => Trick::Hold,
        "slalom" => Trick::Slalom,
        "derapata" => Trick::Slide,
        "testacoda" => Trick::Round,
        "frenata" => Trick::Stop,
        "retromarcia" => Trick::Back,
        _ => return Err(format!("{what}: tocco, tasto, slalom, derapata, testacoda…").into()),
    })
}

/// A way along the streets, from where its four numbers say.
fn way(world: &World, place: &str) -> Result<Route, Box<dyn Error>> {
    let numbers: Result<Vec<f32>, _> = place.split(',').map(str::parse).collect();
    let [east, north, bearing, metres] = numbers?.try_into().map_err(|_| "EST,NORD,GRADI,METRI")?;
    // Where the game itself would put a car.
    let at = Vec2::new(east, north);
    let drive = Drive::from(world, place, at, yaw_of_bearing(bearing))?;
    let (at, yaw) = (drive.car().at(), drive.car().yaw());
    Ok(Route::along(world, at, yaw, metres as usize))
}

/// Somebody drives, and it is written down as if a player had sent it.
fn make(package: &str, place: &str, how: &Tuning, kmh: f32, what: &str, out: &str) -> Done {
    let world = city(package)?;
    let route = way(&world, place)?;
    let does = match what {
        "tasti" | "leva" => None,
        _ => Some(trick(what)?),
    };
    let by = if what == "leva" { By::Stick } else { By::Keys };
    let (at, yaw) = route.start();
    let mut game = Session::begin(world, EVERYWHERE, Mode::Drive, 1)?;
    game.stand_at(at, yaw, 0.0);
    game.fit(*how);
    let mut driver = Driver::new(by, kmh / 3.6);
    let mut since = None;
    for step in 0..23 * TICK_RATE {
        let Some(car) = game.drive().map(|drive| drive.car().clone()) else {
            break;
        };
        // A moment still, to see how it leaves.
        let mut pedals = if step < TICK_RATE / 2 {
            Some(Pedals::default())
        } else {
            (!driver.is_there(&route)).then(|| driver.drive(&car, &route))
        };
        if let Some(does) = does {
            if since.is_none() && (car.speed() * 3.6 > kmh - 2.0 || does == Trick::Back) {
                since = Some(step);
            }
            if let Some(since) = since {
                pedals = does.pedals((step - since) as f32 * DT, &car);
            }
        }
        let Some(pedals) = pedals else { break };
        game.step(&Input {
            pedals,
            ..Input::default()
        });
    }
    let tape = game.tape().ok_or("nobody drove")?;
    let facts = Facts {
        game: "prova".to_owned(),
        map: package.to_owned(),
    };
    std::fs::write(out, tape.write(&facts, game.now(), &[]))?;
    println!("{} passi, {} m di strada", tape.steps(), route.long());
    Ok(())
}

fn streets(package: &str, places: &[&str]) -> Done {
    let world = city(package)?;
    for place in places {
        let route = way(&world, place)?;
        let at = route.start().0;
        let name = world
            .streets()
            .near(at, 30.0, true)
            .and_then(|one| one.name);
        println!("== {} da {place}: {} m", name.unwrap_or("?"), route.long());
        for preset in [Preset::Before, Preset::City] {
            for by in [By::Keys, By::Stick] {
                for kmh in [40.0, 60.0] {
                    let (_, feel) = follow(&world, &Tuning::of(preset), &route, by, kmh);
                    println!("{:<8} {}", preset.key(), say(by, kmh, &feel));
                }
            }
        }
    }
    Ok(())
}

/// Drives again what a player has sent, and says how the eyes of the game
/// went, and how long its frames lasted.
fn replay(tape: &str, package: &str, out: &str) -> Done {
    let (tape, frames) = Tape::read(&std::fs::read_to_string(tape)?)?;
    let world = city(package)?;
    let mut game = Session::of_a_tape(world, &tape).ok_or("una registrazione senza auto")?;
    let mut eyes = chase::Chase::default();
    let mut film = Vec::new();
    for act in tape.acts() {
        let game_app::reel::Act::Step(pedals, _) = act else {
            game.act(act);
            continue;
        };
        game.act(act);
        let Some(drive) = game.drive() else { break };
        let car = drive.car().clone();
        let pose = car.towards(&car, 1.0);
        let shot = eyes.step(game.world(), &car, &pose, &chase::Hands::default(), DT);
        film.push(Moment {
            pedals,
            car,
            shot,
            aside: 0.0,
        });
    }
    write(&film, out)?;
    let mut text = "passo,ms,est,su,sud,campo\n".to_owned();
    for frame in &frames {
        let [x, y, z] = frame.eyes;
        let _ = writeln!(
            text,
            "{},{:.2},{x},{y},{z},{}",
            frame.step, frame.lasted, frame.wide
        );
    }
    std::fs::write(format!("{out}.fotogrammi.csv"), text)?;
    println!("{} passi, {} fotogrammi", film.len(), frames.len());
    Ok(())
}
