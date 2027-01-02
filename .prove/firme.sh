cd $R; ls | grep -E "^(rapier3d|parry3d|glam|glamx)-"
RA=$(ls -d rapier3d-0.36*); PA=$(ls -d parry3d-0.31*)
echo "=== contact"; grep -rn "pub fn contact\b\|pub fn contact(" $PA/src/query | head; sed -n '/pub fn contact(/,/^}/p' $PA/src/query/contact/contact.rs; grep -n "pub struct Contact" -A22 $PA/src/query/contact/contact.rs
echo "=== dispatcher"; cat $PA/src/query/contact/mod.rs | head -60
echo "=== physics world"; F=$(grep -rln "pub struct PhysicsWorld" $RA/src); echo $F; grep -n "pub fn \|pub struct\|    pub [a-z_]*:" -A3 $F
echo "=== rigid body builder"; grep -n "pub fn " $RA/src/dynamics/rigid_body.rs
echo "=== collider"; grep -n "pub fn " $RA/src/geometry/collider.rs
echo "=== activation"; grep -n "pub struct RigidBodyActivation" -A45 $RA/src/dynamics/rigid_body_components.rs
echo "=== params"; grep -n "^    pub [a-z_]*:" $RA/src/dynamics/integration_parameters.rs; grep -n "fn default" -A45 $RA/src/dynamics/integration_parameters.rs
echo "=== groups"; grep -n "pub struct InteractionGroups" -B3 -A12 $RA/src/geometry/interaction_groups.rs; grep -n "pub const fn\|pub fn" $RA/src/geometry/interaction_groups.rs; grep -n "pub struct Group\|const GROUP_[1-5]\b" $RA/src/geometry/interaction_groups.rs
echo "=== contact pair"; grep -n "pub fn \|pub struct\|^    pub " $RA/src/geometry/contact_pair.rs
echo "=== hull"; grep -rn "pub fn convex_hull\|pub fn try_convex_hull\|pub fn from_convex_hull" -A4 $PA/src
echo "=== shared shape"; grep -n "pub fn " $PA/src/shape/shared_shape.rs | head -80
echo "=== glam in rapier"; grep -n "glam" $RA/Cargo.toml $PA/Cargo.toml
echo "=== wake"; grep -n "wake_up" $RA/src/geometry/narrow_phase.rs | head -20
echo "=== convex polyhedron"; grep -n "pub fn " $PA/src/shape/convex_polyhedron.rs
