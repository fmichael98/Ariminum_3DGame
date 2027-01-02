cd $R; S=bevy_render-0.20.1/src/view/window/screenshot.rs
sed -n 1,230p $S; grep -n "pub struct PluginGroupBuilder" -A3 bevy_app-0.20.1/src/plugin_group.rs; sed -n 1,140p bevy-0.20.1/examples/app/headless_renderer.rs; grep -n "pub enum ScalingMode" -A40 bevy_camera-0.20.1/src/projection.rs; grep -rn "pub struct OrthographicProjection" -A60 bevy_camera-0.20.1/src/projection.rs | grep "pub "
