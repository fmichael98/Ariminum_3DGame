//! Fonts and colours of what is written over the city.

use bevy::prelude::*;

/// The colours of the interface.
pub mod palette {
    use bevy::prelude::Color;

    /// Behind the title page.
    pub const NIGHT: Color = Color::srgb(0.045, 0.05, 0.06);
    /// Text.
    pub const CHALK: Color = Color::srgb(0.97, 0.97, 0.95);
    /// Text, less important.
    pub const DUST: Color = Color::srgba(0.97, 0.97, 0.95, 0.66);
    /// Panels.
    pub const SHADE: Color = Color::srgba(0.035, 0.043, 0.062, 0.72);
    /// Panels one reads from.
    pub const DARK: Color = Color::srgba(0.03, 0.035, 0.045, 0.93);
    /// Under what is in the hands.
    pub const HELD: Color = Color::srgba(0.42, 0.26, 0.03, 0.95);
    /// Thin lines, and what is not filled yet.
    pub const LINE: Color = Color::srgba(0.97, 0.97, 0.95, 0.16);
    /// What matters now.
    pub const AMBER: Color = Color::srgb(1.0, 0.72, 0.25);
    /// A target down, few rounds left.
    pub const RED: Color = Color::srgb(1.0, 0.27, 0.2);
    /// Who shoots at the player.
    pub const FOE: Color = Color::srgb(1.0, 0.36, 0.1);
    /// Who does not.
    pub const MATE: Color = Color::srgb(0.18, 0.86, 0.9);
    /// Where one is going.
    pub const GOAL: Color = Color::srgb(0.94, 0.31, 0.81);
    /// Text on light paper.
    pub const INK: Color = Color::srgb(0.10, 0.09, 0.08);
    /// The sky when there is no atmosphere to draw it.
    pub const SKY: Color = Color::srgb(0.47, 0.66, 0.9);
}

/// The fonts of the interface.
#[derive(Resource, Debug, Clone)]
pub struct Fonts {
    /// Text.
    pub body: Handle<Font>,
    /// Numbers and names.
    pub bold: Handle<Font>,
    /// Titles, and what is said aloud.
    pub title: Handle<Font>,
}

/// Loads the fonts. Runs before anything is shown.
pub fn load_fonts(mut commands: Commands, assets: Res<AssetServer>) {
    commands.insert_resource(Fonts {
        body: assets.load("fonts/Barlow-Medium.ttf"),
        bold: assets.load("fonts/BarlowCondensed-SemiBold.ttf"),
        title: assets.load("fonts/BarlowCondensed-BoldItalic.ttf"),
    });
}

/// Text with a soft shadow, readable over anything.
pub fn written(font: &Handle<Font>, size: f32, color: Color, content: &str) -> impl Bundle {
    (
        Text::new(content),
        TextFont {
            font: font.clone().into(),
            font_size: FontSize::Px(size),
            ..default()
        },
        TextColor(color),
        TextShadow {
            offset: Vec2::splat((size * 0.05).max(1.0)),
            color: Color::srgba(0.0, 0.0, 0.0, 0.7),
        },
    )
}

/// A diamond of some size, with a light edge: the sign of where one goes.
pub fn diamond(size: f32) -> impl Bundle {
    (
        Node {
            width: px(size),
            height: px(size),
            border: UiRect::all(px((size * 0.14).max(2.0))),
            // It may hang from a point, where there is no room at all.
            flex_shrink: 0.0,
            ..default()
        },
        BackgroundColor(palette::GOAL),
        BorderColor::all(palette::CHALK),
        UiTransform::from_rotation(Rot2::radians(core::f32::consts::FRAC_PI_4)),
    )
}

/// A key as it is on the keyboard, and what it does.
pub fn key_cap(fonts: &Fonts, key: &str, does: &str) -> impl Bundle {
    (
        Node {
            align_items: AlignItems::Center,
            column_gap: px(7),
            ..default()
        },
        children![
            (
                Node {
                    padding: UiRect::axes(px(8), px(1)),
                    border: UiRect {
                        bottom: px(3),
                        ..UiRect::all(px(1))
                    },
                    border_radius: BorderRadius::all(px(5)),
                    ..default()
                },
                BackgroundColor(palette::SHADE),
                BorderColor::all(palette::DUST.with_alpha(0.4)),
                children![written(&fonts.bold, 17.0, palette::CHALK, key)],
            ),
            written(&fonts.body, 16.0, palette::DUST, does),
        ],
    )
}
