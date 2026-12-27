const T = window.THREE;

/**
 * Replaces the built-in hero's meshes with a .glb file chosen by the user.
 * Accepts the hero group or a getter for it (character can switch).
 */
export function enableImport(getHero) {
  const $ = (id) => document.getElementById(id);
  let current = null;

  $("model").onchange = async (e) => {
    const file = e.target.files[0];
    if (!file) return;
    try {
      const data = await file.arrayBuffer();
      const gltf = await new Promise((ok, fail) => new T.GLTFLoader().parse(data, "", ok, fail));
      const model = gltf.scene;

      // Fit to the hero's height and stand it on the floor, centred.
      const size = new T.Box3().setFromObject(model).getSize(new T.Vector3());
      if (!size.y) throw new Error("empty model");
      model.scale.multiplyScalar(3.3 / size.y);
      const box = new T.Box3().setFromObject(model);
      const centre = box.getCenter(new T.Vector3());
      model.position.x -= centre.x;
      model.position.z -= centre.z;
      model.position.y -= box.min.y;

      const hero = typeof getHero === "function" ? getHero() : getHero;
      if (current?.parent) current.parent.remove(current);
      hero.children.forEach((child) => (child.visible = false));
      hero.add((current = model));
      $("note").textContent = `Loaded ${file.name}`;
    } catch {
      $("note").textContent = "Could not load that model. Use a .glb file without compression.";
    }
  };
}
