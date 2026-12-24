// The brand's birds (src/art/, written by docs/brand/system/assets.mjs): one stands where a page has nothing to show or something went wrong.
import owen from "../art/owen.svg";
import sleep from "../art/owen-sleep.svg";
import think from "../art/owen-think.svg";

const BIRDS = { owen, sleep, think };

export function Bird({ name = "owen" }: { name?: keyof typeof BIRDS }) {
  return <img className="ow-bird" src={BIRDS[name]} alt="" loading="lazy" />;
}
