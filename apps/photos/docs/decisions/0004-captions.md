# 0004 A written description of each photo

Date: 2026-11-28. Status: accepted.

## Choice
Florence-2-base (0.23B parameters, MIT), the transformers-native port
`florence-community/Florence-2-base` @ 00921df66db728a9ceb750f5eca43e5c203a2051, task
`<MORE_DETAILED_CAPTION>`, at most 64 new tokens, greedy, PyTorch on the CPU (4 threads) in the
picture worker. Two sentences kept, the "The image shows" opening removed.

## Why this model
On 20 recent camera photos every description was right and specific (the cat on its cat tree, the
title on a TV screen, the words on a street sign, selfies vs portraits) at 1.55 s per photo. It is
the smallest candidate, so the SmolVLM comparison planned in the brief was not needed. The OpenVINO
export path (optimum-intel) needs transformers < 5.6 and was not used.

## Compute
Real photos only (no screenshots, memes or documents), and only the best shot of each burst
(dupes.rs), so about 7,000 of 11,000; the existing library only between 01:00 and 07:00 (about
2.5 hours, one night), new photos at once (1 to 2 s each).

## Use
Stored in `caption` (catalogue only, never written into files), searchable in full-text search; a
French or Arabic query also matches descriptions through its English translation ("des oiseaux sur
une table" and "طيور" both find "two small birds perched on a wooden table"). Shown in the viewer's
details as "What Luma sees".
