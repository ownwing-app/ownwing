# 0005 The sorter learns from the owner's folders

Date: 2026-11-28. Status: accepted.

## Question
The zero-shot prompts (0002) sort photo / meme / screenshot / document at 82% accuracy. The owner's
sorted folders are about 11,000 agreed labels, and every file filed by hand out of To review is one
more. Can a model trained on them do better, cheaply, without a new inference model?

## Method (reproducible: `photos learn`, run on a catalogue copy)
- Inputs: the SigLIP2 image embeddings already stored for every photo (no new inference).
- Labels: the top-level folder (Camera and Photos without camera info = photo, Memes & graphics,
  Screenshots, Documents & receipts); files moved out of To review by the owner weigh 3x. To review,
  Duplicates and Camera Uploads are left out.
- Model: multinomial logistic regression in Rust (`server/src/learn.rs`), Adam, L2, class weights
  of the square root of the inverse frequency. Trains in about 3 s on the CPU.
- A fixed fifth of the library (by id) is held out; per class, the lowest confidence at which at
  least 97% of its answers are right becomes that class's threshold (never below 0.5). Below it the
  file goes to To review.

## Results (10,887 sorted photos, 2,179 held out)
| setting | accuracy | answered with confidence | precision of those |
|---|---|---|---|
| 300 iterations, L2 1e-4 | 0.916 | 77% | 0.972 |
| 1000, 1e-3 | 0.916 | 80% | 0.974 |
| 600, 3e-3 | 0.920 | 84% | 0.978 |
| **600, 1e-2** | **0.927** | **85%** | **0.980** |
| 600, 3e-2 | 0.921 | 83% | 0.979 |
| 600, 1e-1 | 0.913 | 78% | 0.978 |

Stronger L2 helps: the folder labels are slightly noisy (some came from the earlier sorter).

Confusion on the held-out fifth (rows: folder, columns: answer):

| | photo | meme | screenshot | document |
|---|---|---|---|---|
| photo | 1422 | 15 | 17 | 16 |
| meme | 13 | 192 | 27 | 3 |
| screenshot | 15 | 27 | 338 | 11 |
| document | 6 | 3 | 5 | 69 |

A real photo read as a meme: 1.0% before thresholds (zero-shot: 1.0%), fewer once the per-class
thresholds apply (meme 0.875, screenshot 0.856, document 0.949, photo 0.5).

## Decision
- The probe replaces the prompts once trained (the prompts stay as the cold-start fallback).
- It retrains nightly and 20 s after the owner files photos (one run at a time).
- The Desk shows its held-out accuracy, and offers to pre-label the To review photos it is sure
  about; the owner checks the list and applies (nothing moves without that).
