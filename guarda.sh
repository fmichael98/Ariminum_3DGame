exec > uscita.txt 2>&1
git clone -q --depth 1 https://github.com/fmichael98/Ariminum_3DGame g; cd g; rustup toolchain install; cargo fetch --locked > /dev/null 2>&1
R=$(ls -d ~/.cargo/registry/src/*/ | head -1); cd ..; mkdir -p bevy
cp $R/bevy_mesh-0.20*/src/mesh.rs bevy/; cp $R/bevy_mesh-0.20*/src/vertex.rs bevy/; cp $R/bevy_render-0.20*/src/render_asset.rs bevy/; ls $R | grep -E "^(half|bytemuck|bevy_mesh|serde|wgpu-types)-"; rm -rf g; ls -la bevy
