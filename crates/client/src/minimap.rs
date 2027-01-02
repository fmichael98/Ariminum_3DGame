//! The map in the corner of the screen: the city from above, turned as one
//! looks, with one's own, with who has just been heard shooting, and with
//! where one is going. The large one is another page: [`worldmap`](crate::worldmap).

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, Extent3d, ShaderType, TextureDimension, TextureFormat,
};
use bevy::shader::ShaderRef;
use bevy::ui_render::UiMaterialPlugin;
use game_app::chart::Chart;
use game_app::domain::event::PLAYER;
use game_app::domain::fighter::Fighter;
use game_app::domain::skirmish::MOST;
use game_app::domain::world::World;
use game_app::session::{Event, Session as Game};

use crate::config::{Choices, Hour};
use crate::flow::{Happened, Screen, Seen, Session, Step};
use crate::hud::Overlay;
use crate::look::{Fonts, palette, written};
use crate::marks::Marks;
use crate::scene::{self, field_of_view};
use crate::text;

/// How far one sees on it, from the middle to the top, in metres.
const REACH: f32 = 75.0;
/// How large it is on the screen.
const TALL: f32 = 250.0;
/// How far from the corner.
const ASIDE: f32 = 34.0;
/// How long a shot is remembered on it, in seconds.
const HEARD_FOR: f32 = 2.2;

/// What the shader reads: see `assets/shaders/pianta.wesl`.
#[derive(Debug, Clone, Copy, Default, ShaderType)]
pub struct Numbers {
    view: Vec4,
    sheet: Vec4,
    shape: Vec4,
    me: Vec4,
    goal: Vec4,
    people: [Vec4; MOST],
    /// 1 by day, when the paper is light.
    hour: Vec4,
}

/// A piece of the chart on the screen.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct Paper {
    #[uniform(0)]
    numbers: Numbers,
    #[texture(1)]
    #[sampler(2)]
    chart: Handle<Image>,
}

impl UiMaterial for Paper {
    fn fragment_shader() -> ShaderRef {
        "shaders/pianta.wesl".into()
    }
}

/// The chart, ready to be drawn; or where it will be, until it is.
#[derive(Resource, Debug, Clone)]
pub struct Sheet {
    /// Whether the picture is there. Until then nothing is seen of it.
    pub is_drawn: bool,
    image: Handle<Image>,
    corner: Vec2,
    metres: Vec2,
}

impl Sheet {
    /// A chart that somebody is still drawing.
    pub fn promised(world: &World, images: &Assets<Image>) -> Self {
        let (corner, metres) = Chart::frame(world);
        Self {
            is_drawn: false,
            image: images.reserve_handle(),
            corner,
            metres,
        }
    }

    /// Hands it to the renderer.
    pub fn draw(&mut self, chart: Chart, images: &mut Assets<Image>) {
        let (columns, rows) = chart.squares();
        (self.corner, self.metres) = (chart.corner(), chart.metres());
        let size = Extent3d {
            width: columns as u32,
            height: rows as u32,
            depth_or_array_layers: 1,
        };
        let mut image = Image::new(
            size,
            TextureDimension::D2,
            chart.into_pixels(),
            TextureFormat::Rgba8Unorm,
            RenderAssetUsages::RENDER_WORLD,
        );
        image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor::linear());
        match images.insert(self.image.id(), image) {
            Ok(()) => self.is_drawn = true,
            Err(problem) => warn!("the chart has lost its place: {problem}"),
        }
    }

    /// The south-west and the north-east corner of what is drawn.
    pub fn corners(&self) -> (Vec2, Vec2) {
        let (west, north) = (self.corner.x, self.corner.y);
        (
            Vec2::new(west, north - self.metres.y),
            Vec2::new(west + self.metres.x, north),
        )
    }

    /// The city around a point: how far one sees, where up is, how large
    /// (width over height, height in pixels) and how round it is.
    pub fn around(
        &self,
        middle: Vec2,
        (reach, up): (f32, f32),
        (wide, tall): (f32, f32),
        round: f32,
    ) -> Paper {
        Paper {
            numbers: Numbers {
                view: middle.extend(reach).extend(up),
                sheet: self.corner.extend(self.metres.x).extend(self.metres.y),
                shape: Vec4::new(round, 0.0, wide, tall / 2.0),
                me: Vec4::ZERO,
                goal: Vec4::ZERO,
                people: [Vec4::ZERO; MOST],
                hour: Vec4::ZERO,
            },
            chart: self.image.clone(),
        }
    }
}

impl Paper {
    /// Shows who plays at a point, looking somewhere, with their eyes so wide
    /// and drawn so long: 1 is as far as the border.
    #[must_use]
    pub fn with_me(mut self, from_middle: Vec2, yaw: f32, (wide, long): (f32, f32)) -> Self {
        self.numbers.me = from_middle.extend(yaw).extend(long);
        self.numbers.shape.y = wide;
        self
    }

    /// Drawn as on paper, or as on a screen in the dark.
    #[must_use]
    pub fn at(mut self, hour: Hour) -> Self {
        self.numbers.hour.x = f32::from(u8::from(hour == Hour::Day));
        self
    }
}

/// The map of who plays.
#[derive(Component, Debug)]
struct Map;

/// The name of where one is, under it.
#[derive(Component, Debug)]
struct Where;

/// How far one still has to go, under that.
#[derive(Component, Debug)]
struct HowFar;

/// When each one was last heard shooting, in seconds since then.
#[derive(Resource, Debug)]
struct Heard([f32; MOST]);

/// See the [module docs](self).
#[derive(Debug)]
pub struct MinimapPlugin;

impl Plugin for MinimapPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(UiMaterialPlugin::<Paper>::default())
            .insert_resource(Heard([f32::INFINITY; MOST]))
            .add_systems(OnEnter(Screen::Playing), spawn)
            .add_systems(
                Update,
                (listen, draw)
                    .chain()
                    .in_set(Step::View)
                    .after(scene::look)
                    .run_if(in_state(Screen::Playing)),
            );
    }
}

fn spawn(
    mut commands: Commands,
    fonts: Res<Fonts>,
    sheet: Res<Sheet>,
    mut papers: ResMut<Assets<Paper>>,
    mut heard: ResMut<Heard>,
) {
    heard.0 = [f32::INFINITY; MOST];
    let paper = sheet.around(Vec2::ZERO, (REACH, 0.0), (1.0, TALL), 1.0);
    commands.spawn((
        DespawnOnExit(Screen::Playing),
        Overlay,
        Map,
        MaterialNode(papers.add(paper)),
        Node {
            position_type: PositionType::Absolute,
            left: px(ASIDE),
            top: px(ASIDE),
            width: px(TALL),
            height: px(TALL),
            ..default()
        },
        GlobalZIndex(2),
    ));
    commands.spawn((
        DespawnOnExit(Screen::Playing),
        Overlay,
        Node {
            position_type: PositionType::Absolute,
            left: px(ASIDE),
            top: px(ASIDE + TALL + 8.0),
            width: px(TALL),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            ..default()
        },
        children![
            (written(&fonts.bold, 22.0, palette::CHALK, ""), Where),
            (
                written(&fonts.bold, 21.0, palette::GOAL, ""),
                HowFar,
                Node {
                    padding: UiRect::axes(px(8), px(0)),
                    border_radius: BorderRadius::all(px(6)),
                    ..default()
                },
                BackgroundColor(palette::DARK),
                Visibility::Hidden,
            ),
        ],
    ));
}

fn listen(time: Res<Time>, mut happened: MessageReader<Happened>, mut heard: ResMut<Heard>) {
    for since in &mut heard.0 {
        *since += time.delta_secs();
    }
    for Happened(event) in happened.read() {
        if let Event::Shot { who, .. } = event
            && let Some(since) = heard.0.get_mut(*who)
        {
            *since = 0.0;
        }
    }
}

/// Who is on the map, from its middle: one's own always, the others for a
/// while after a shot.
fn people(game: &Game, heard: &Heard, middle: Vec2) -> [Vec4; MOST] {
    let mut marks = [Vec4::ZERO; MOST];
    let Some(played) = game.skirmish() else {
        return marks;
    };
    let others = game.fighters().iter().enumerate().skip(1);
    for (who, one) in others.filter(|(_, one)| Fighter::is_up(one)) {
        let from = one.body().at() - middle;
        let mate = played.are_mates(PLAYER, who);
        let left = 1.0 - heard.0[who] / HEARD_FOR;
        if mate {
            marks[who] = from.extend(1.0).extend(1.0);
        } else if left > 0.0 {
            marks[who] = from.extend(left.sqrt()).extend(2.0);
        }
    }
    marks
}

fn draw(
    session: Res<Session>,
    seen: Res<Seen>,
    choices: Res<Choices>,
    (heard, marks): (Res<Heard>, Res<Marks>),
    sheet: Res<Sheet>,
    eyes: Single<&Transform, With<scene::Camera>>,
    window: Single<&Window>,
    scale: Res<UiScale>,
    time: Res<Time<Fixed>>,
    map: Single<&MaterialNode<Paper>, With<Map>>,
    mut words: Single<&mut Text, With<Where>>,
    left: Single<(&mut Text, &mut Visibility), (With<HowFar>, Without<Where>)>,
    mut papers: ResMut<Assets<Paper>>,
) {
    let game = &session.0;
    let at = seen.between(time.overstep_fraction()).at;
    let middle = Vec2::new(at.x, -at.z);
    // Turned as the picture is, not as the last step was; in a car, as it
    // goes: one looks around without turning the map.
    let pose = seen.car(time.overstep_fraction());
    let ahead = eyes.forward();
    let up = pose.map_or_else(|| (-ahead.x).atan2(-ahead.z), |pose| pose.yaw);
    // The faster, the farther one sees.
    let speed = game.drive().map_or(0.0, |drive| drive.car().speed().abs());
    let reach = REACH + speed * 3.0;
    let wide = field_of_view(&choices) * window.width() / window.height();
    let mut fresh = sheet
        .around(middle, (reach, up), (1.0, TALL * scale.0), 1.0)
        .with_me(Vec2::ZERO, up, (wide, 1.0))
        .at(choices.0.hour);
    fresh.numbers.people = people(game, &heard, middle);
    let goal = marks.0.goal();
    if let Some(goal) = goal {
        fresh.numbers.goal = (goal - middle).extend(1.0).extend(0.0);
    }
    if let Some(mut paper) = papers.get_mut(&map.0) {
        paper.numbers = fresh.numbers;
    }
    let street = game.drive().and_then(|drive| drive.street(game.world()));
    let name = street.or_else(|| game.nearest_place()).unwrap_or_default();
    if words.0 != name {
        name.clone_into(&mut words.0);
    }
    let far = goal.map(|goal| text::metres(goal.distance(middle)));
    let far = far.unwrap_or_default();
    let (mut left, mut shown) = left.into_inner();
    shown.set_if_neq(if goal.is_some() {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    });
    if left.0 != far {
        left.0 = far;
    }
}
