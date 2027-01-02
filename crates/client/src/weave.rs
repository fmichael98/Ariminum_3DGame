//! The surfaces of the city, whose pictures are not seen to come back.
//!
//! What may be done with each picture is said by its [`Weave`]; here it
//! goes to the card as numbers, and `assets/shaders/trama.wesl` does it point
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
use game_app::weave::{Kind, MOST_NUMBERS, Weave};

use crate::config::{Choices, Quality};

const SHADER: &str = "shaders/trama.wesl";

/// Two bits more than those of the [`Card`](game_app::weave::Card): there is
/// a relief, and it is known on which cube each point is.
const RELIEF: u32 = 64;
const CUBES: u32 = 128;

/// The numbers of a surface, as the shader reads them.
#[derive(Debug, Clone, Copy, PartialEq, ShaderType)]
struct Rule {
    tone: Vec4,
    dirt: Vec4,
    way: Vec4,
    list: UVec4,
    numbers: [Vec4; MOST_NUMBERS / 4],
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
    #[texture(105)]
    cubes: Option<Handle<Image>>,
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
            Kind::Cubes => "WEAVE_CUBES",
        };
        if let Some(fragment) = &mut descriptor.fragment {
            fragment.shader_defs.push(name.into());
        }
        Ok(())
    }
}

impl Weaving {
    /// That of a surface, with its pictures.
    pub fn of(surface: &Surface, weave: &Weave, pictures: &[Handle<Image>], light: bool) -> Self {
        let picture = |index: Option<usize>| index.and_then(|index| pictures.get(index)).cloned();
        let (relief, cubes) = (picture(surface.relief), picture(surface.cubes));
        let card = weave.card(surface.side);
        let [alike, joints, bits] = card.list;
        let bits = bits
            | if relief.is_some() { RELIEF } else { 0 }
            | if cubes.is_some() { CUBES } else { 0 };
        let mut numbers = [Vec4::ZERO; MOST_NUMBERS / 4];
        for (at, number) in card.numbers.into_iter().take(MOST_NUMBERS).enumerate() {
            numbers[at / 4][at % 4] = number;
        }
        Self {
            rule: Rule {
                tone: Vec3::from(card.tone).extend(0.0),
                dirt: card.dirt.into(),
                way: card.way.into(),
                list: UVec4::new(alike, joints, bits, u32::from(light)),
                numbers,
            },
            colour: picture(surface.colour),
            relief,
            matter: picture(surface.occlusion_roughness),
            cubes,
            kind: card.kind,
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

    use super::*;

    #[test]
    fn a_surface_has_its_pictures_and_knows_if_it_is_in_relief() {
        let mut surface = Surface {
            name: "moonstone".to_owned(),
            base: [1.0; 4],
            roughness: 1.0,
            colour: Some(0),
            relief: Some(1),
            occlusion_roughness: None,
            cover: Cover::Whole,
            cubes: None,
            side: 3.0,
            weave: None,
        };
        let pictures = [Handle::default()];
        let of = |surface: &Surface| Weaving::of(surface, &Weave::unknown(), &pictures, true);
        // The relief has been promised but is not among the pictures.
        let flat = of(&surface);
        assert_eq!(
            (flat.kind, flat.rule.list),
            (Kind::Still, UVec4::new(0, 0, 0, 1))
        );
        assert!(flat.colour.is_some() && flat.relief.is_none());
        (surface.relief, surface.cubes) = (Some(0), Some(0));
        assert_eq!(of(&surface).rule.list.z, RELIEF | CUBES);
    }
}
