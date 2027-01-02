//! The surfaces of the city, whose pictures are not seen to come back.
//!
//! What may be done with each picture is said by its [`Weave`]; here it
//! becomes numbers for the card, and `assets/shaders/trama.wesl` does it point
//! by point. The engine lights these surfaces like all the others: only from
//! where they take colour, relief and roughness is ours.

use bevy::material::AlphaMode;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{
    ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline,
};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
};
use bevy::shader::ShaderRef;
use game_app::scenery::Surface;
use game_app::weave::{Courses, Cuts, MOST_NUMBERS, Rows, Way, Weave};

use crate::config::{Choices, Quality};

const SHADER: &str = "shaders/trama.wesl";

/// What is true of a surface, a bit each: see the shader.
mod bit {
    pub const UNEVEN: u32 = 1;
    pub const ONE: u32 = 2;
    pub const FIXED: u32 = 4;
    pub const SHUFFLED: u32 = 8;
    pub const UPRIGHT: u32 = 16;
    pub const TURNS: u32 = 32;
    pub const RELIEF: u32 = 64;
}

/// The numbers of a surface, as the shader reads them.
#[derive(Debug, Clone, Copy, PartialEq, ShaderType)]
struct Rule {
    tone: Vec4,
    dirt: Vec4,
    way: Vec4,
    list: UVec4,
    numbers: [Vec4; MOST_NUMBERS / 4],
}

/// How the picture is taken apart: each way is a shader of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    /// It is not.
    Still,
    /// Copies that fade into each other.
    Free,
    /// Course by course.
    Courses,
    /// Tile by tile.
    Tiles,
}

/// What is ours of a surface: its pictures, and how they are taken apart.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
#[bind_group_data(Kind)]
pub struct Weaving {
    #[uniform(100)]
    rule: Rule,
    #[texture(101)]
    #[sampler(102)]
    colour: Option<Handle<Image>>,
    #[texture(103)]
    relief: Option<Handle<Image>>,
    #[texture(104)]
    matter: Option<Handle<Image>>,
    kind: Kind,
}

/// A surface of the city as it is drawn.
pub type Woven = ExtendedMaterial<StandardMaterial, Weaving>;

impl From<&Weaving> for Kind {
    fn from(weaving: &Weaving) -> Self {
        weaving.kind
    }
}

impl MaterialExtension for Weaving {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn prepass_fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn alpha_mode() -> Option<AlphaMode> {
        Some(AlphaMode::Opaque)
    }

    fn specialize(
        _: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        let name = match key.bind_group_data {
            Kind::Still => return Ok(()),
            Kind::Free => "WEAVE_FREE",
            Kind::Courses => "WEAVE_COURSES",
            Kind::Tiles => "WEAVE_TILES",
        };
        if let Some(fragment) = &mut descriptor.fragment {
            fragment.shader_defs.push(name.into());
        }
        Ok(())
    }
}

/// Courses as numbers: how many they are and where they are cut, and what is
/// true of them.
fn courses(courses: &Courses) -> (Vec4, UVec4) {
    let (phase, mut bits) = match courses.rows() {
        Rows::Even { phase, .. } => (*phase, 0),
        Rows::Uneven(_) => (0.0, bit::UNEVEN),
        Rows::One => (0.0, bit::ONE),
    };
    let (every, fades) = match courses.cuts() {
        Cuts::Soft { every, fades } => (*every, *fades),
        Cuts::Joints { every, fixed, .. } => {
            bits |= if *fixed { bit::FIXED } else { 0 };
            (*every, 0.0)
        }
    };
    bits |= if courses.shuffled() { bit::SHUFFLED } else { 0 };
    bits |= if courses.upright() { bit::UPRIGHT } else { 0 };
    let [alike, joints] = courses.strides().map(|stride| stride as u32);
    (
        Vec4::new(courses.count() as f32, phase, every, fades),
        UVec4::new(alike, joints, bits, 0),
    )
}

impl Weaving {
    /// That of a surface, with its pictures.
    pub fn of(surface: &Surface, weave: &Weave, pictures: &[Handle<Image>], light: bool) -> Self {
        let picture = |index: Option<usize>| index.and_then(|index| pictures.get(index)).cloned();
        let relief = picture(surface.relief);
        let (kind, way, mut list, told) = match &weave.way {
            Way::Still => (Kind::Still, Vec4::ZERO, UVec4::ZERO, Vec::new()),
            Way::Free { wide, turns } => (
                Kind::Free,
                Vec4::new(*wide, 0.0, 0.0, 0.0),
                UVec4::new(0, 0, if *turns { bit::TURNS } else { 0 }, 0),
                Vec::new(),
            ),
            Way::Courses(rows) => {
                let (way, list) = courses(rows);
                (Kind::Courses, way, list, rows.numbers())
            }
            Way::Tiles(tiles) => (
                Kind::Tiles,
                Vec4::new(tiles.own, 0.0, 0.0, 0.0),
                UVec4::ZERO,
                tiles.numbers(),
            ),
        };
        list.z |= if relief.is_some() { bit::RELIEF } else { 0 };
        list.w = u32::from(light);
        let mut numbers = [Vec4::ZERO; MOST_NUMBERS / 4];
        for (at, number) in told.into_iter().take(MOST_NUMBERS).enumerate() {
            numbers[at / 4][at % 4] = number;
        }
        let (strength, dirt) = weave
            .worn
            .map_or((0.0, Vec4::ONE.truncate().extend(0.0)), |worn| {
                let runs = f32::from(u8::from(worn.runs));
                (worn.strength, Vec3::from(worn.dirt).extend(runs))
            });
        Self {
            rule: Rule {
                tone: Vec4::new(weave.tone, weave.patches, strength, surface.side.max(0.01)),
                dirt,
                way,
                list,
                numbers,
            },
            colour: picture(surface.colour),
            relief,
            matter: picture(surface.occlusion_roughness),
            kind,
        }
    }
}

/// How a piece of the city looks: as the engine draws it, or woven.
#[derive(Debug, Clone, PartialEq)]
pub enum Look {
    /// Windows, leaves, signs, dirt.
    Plain(Handle<StandardMaterial>),
    /// Everything that is laid, built or spread.
    Woven(Handle<Woven>),
}

impl Look {
    /// Puts it on something.
    pub fn dress(&self, piece: &mut EntityCommands<'_>) {
        match self {
            Self::Plain(look) => piece.insert(MeshMaterial3d(look.clone())),
            Self::Woven(look) => piece.insert(MeshMaterial3d(look.clone())),
        };
    }

    /// Changes what of it is of the engine.
    pub fn change(
        &self,
        plain: &mut Assets<StandardMaterial>,
        woven: &mut Assets<Woven>,
        how: impl FnOnce(&mut StandardMaterial),
    ) {
        match self {
            Self::Plain(look) => {
                if let Some(mut look) = plain.get_mut(look) {
                    how(&mut look);
                }
            }
            Self::Woven(look) => {
                if let Some(mut look) = woven.get_mut(look) {
                    how(&mut look.base);
                }
            }
        }
    }
}

/// See the [module docs](self).
#[derive(Debug)]
pub struct WeavePlugin;

impl Plugin for WeavePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<Woven>::default())
            .add_systems(Update, ease.run_if(resource_exists_and_changed::<Choices>));
    }
}

/// Whether with this quality one does with less.
pub fn is_light(quality: Quality) -> bool {
    quality == Quality::Low
}

/// Does with less where the card cannot keep up.
fn ease(choices: Res<Choices>, mut woven: ResMut<Assets<Woven>>) {
    let wanted = u32::from(is_light(choices.0.quality));
    let others = woven
        .iter()
        .filter(|(_, look)| look.extension.rule.list.w != wanted);
    let others: Vec<AssetId<Woven>> = others.map(|(id, _)| id).collect();
    for id in others {
        if let Some(mut look) = woven.get_mut(id) {
            look.extension.rule.list.w = wanted;
        }
    }
}

#[cfg(test)]
mod tests {
    use game_app::scenery::Cover;
    use game_app::weave::Worn;

    use super::*;

    fn surface() -> Surface {
        Surface {
            name: "stone".to_owned(),
            base: [1.0; 4],
            roughness: 1.0,
            colour: Some(0),
            relief: Some(1),
            occlusion_roughness: None,
            cover: Cover::Whole,
            side: 3.0,
            weave: None,
        }
    }

    #[test]
    fn the_numbers_of_the_courses_are_where_the_shader_looks_for_them() {
        let way = Courses::new(
            Rows::Uneven(vec![0.1, 0.5]),
            Cuts::Joints {
                every: 1.0,
                at: vec![vec![0.2, 0.7], vec![0.3]],
                fixed: false,
            },
            true,
            true,
        );
        let weave = Weave {
            way: Way::Courses(way.expect("courses")),
            tone: 0.08,
            patches: 0.0,
            worn: Some(Worn {
                strength: 0.28,
                runs: true,
                dirt: Worn::DIRT,
            }),
        };
        let pictures = [Handle::default()];
        let Weaving { rule, kind, .. } = Weaving::of(&surface(), &weave, &pictures, true);
        assert_eq!(kind, Kind::Courses);
        assert_eq!(rule.way, Vec4::new(2.0, 0.0, 1.0, 0.0));
        let bits = bit::UNEVEN | bit::SHUFFLED | bit::UPRIGHT;
        // The relief has been promised but is not among the pictures.
        assert_eq!(rule.list, UVec4::new(1, 2, bits, 1));
        // Two lines, two heights, one alike each, two joints each.
        assert_eq!(rule.numbers[0], Vec4::new(0.1, 0.5, 0.4, 0.6));
        assert_eq!(rule.numbers[1], Vec4::new(0.0, 1.0, 0.2, 0.7));
        assert_eq!(rule.numbers[2], Vec4::new(0.3, 0.3, 0.0, 0.0));
        assert_eq!((rule.tone.w, rule.dirt.w), (3.0, 1.0));
    }
}
