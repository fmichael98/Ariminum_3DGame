use glam::Vec3; use rapier3d::prelude::*;
fn prova(shell: u8, set: bool, flag_wake: bool) {
    let mut w = PhysicsWorld::new(); w.gravity = Vec3::ZERO;
    let m = MassProperties::new(Vec3::ZERO, 1.0, Vec3::new(1.5, 1.75, 0.46));
    let b = RigidBodyBuilder::dynamic().additional_mass_properties(m).can_sleep(false);
    let h = match shell { 0 => w.insert_body(b), n => { let c = ColliderBuilder::cuboid(0.8,0.4,2.0).density(0.0); let c = if n==2 { ColliderBuilder::round_convex_hull(&[Vec3::new(-0.8,-0.1,-2.),Vec3::new(0.8,-0.1,-2.),Vec3::new(-0.8,-0.1,2.),Vec3::new(0.8,-0.1,2.),Vec3::new(-0.6,1.,-1.),Vec3::new(0.6,1.,-1.),Vec3::new(-0.6,1.,2.),Vec3::new(0.6,1.,2.)],0.06).unwrap().density(0.0) } else {c}; w.insert(b,c).0 } };
    w.integration_parameters.dt = 1.0/240.0;
    let (mut p, mut v, mut s) = (*w.bodies[h].position(), Vec3::ZERO, Vec3::ZERO);
    for i in 0..240 { let x = &mut w.bodies[h];
        if set { x.set_position(p, true); x.set_linvel(v, true); x.set_angvel(s, true); }
        x.reset_forces(flag_wake); x.add_force(Vec3::new(2.0,0.,0.), true); x.add_torque(Vec3::new(0.15,0.,0.), true);
        w.step(); let x = &w.bodies[h]; p = *x.position(); v = x.linvel(); s = x.angvel();
        if i==0||i==1||i==239 { println!("shell {shell} set {set} i {i}: v {v} s {s} com {:?} mp {:?}", x.center_of_mass(), x.mass_properties().local_mprops); } }
}
fn main(){ prova(0,false,true); prova(0,true,true); prova(1,true,true); prova(2,true,true); }
