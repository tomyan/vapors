<script>
use vapors_scene3d_components::{Group, GroupProps, Mesh, MeshProps, Scene, SceneProps};

#[prop] let scene: Option<std::rc::Rc<std::cell::RefCell<vapors_scene3d::Scene>>> = None;
#[prop] let surface: Option<vapors_app::SurfaceHandle> = None;
#[prop] let square: Option<vapors_scene3d::GeometryHandle> = None;
#[prop] let count: u32 = 1;
#[prop] let whole: Signal<vapors_scene3d::Transform> = Signal::new(vapors_scene3d::Transform::IDENTITY);
#[prop] let one: Signal<vapors_scene3d::Transform> = Signal::new(vapors_scene3d::Transform::IDENTITY);

/// Mesh `i`'s place, which nothing moves.
fn still(i: u32) -> ReadSignal<vapors_scene3d::Transform> {
    let x = f32::from(u16::try_from(i).expect("a few hundred meshes"));
    let at = vapors_scene3d::Vec3::new(x, 0.0, 0.0);
    Signal::new(vapors_scene3d::Transform::from_translation(at).unwrap()).read_only()
}
</script>

<gpu-surface name="view"></gpu-surface>
<Scene scene={scene} surface={surface}>
  <Group transform={whole}>
    <Mesh geometry={square.clone()} transform={one} />
    {for i in (1..count).collect::<Vec<u32>>() key=i}
      <Mesh geometry={square.clone()} transform={still(i.get())} />
    {/for}
  </Group>
</Scene>
