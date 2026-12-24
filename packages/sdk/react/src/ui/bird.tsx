// The brand's birds (src/art/, written by docs/brand/system/assets.mjs): one scene where a page has nothing to show or something went wrong.
import { FOR_ICON, OTHER, SCENES, type Scene } from "../art/scenes.ts";

export function Bird({ scene }: { scene: Scene }) {
  return <img className="ow-bird" src={SCENES[scene]} alt="" loading="lazy" />;
}

/** The scene of an `empty` block, by its icon (packages/contracts/ui/scenes.json): the same one on the web, iPhone and Android. */
export const sceneFor = (icon: string): Scene => FOR_ICON[icon] ?? OTHER;
