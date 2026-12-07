// Film-wide constants read by engine.js (written by scripts/scaffold.py; edit freely).
window.FILM = {
  fps: 30,            // frame numbering of DIRECTION.md; the master renders at 60 fps with continuous values
  seed: 2026,         // seeded PRNG / hashes (typing jitter, scatter)
  stage: "stage",     // data-composition-id of the stage composition
  motif: ["#1060F0", "#4A94FF", "#CFE2FF", "#1D1D1F"],   // OwnWing blue only (docs/brand/README.md)
  demoPrompt: "Find the right people for this problem.",   // demo shots only
  hookWord: "cloud",                                    // demo shots only: the word S1 splits on
};
