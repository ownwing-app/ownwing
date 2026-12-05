# 0002 Built-in sorter: ported rules + zero-shot SigLIP2, calibrated on the owner's folders

Date: 2026-11-26. Status: accepted.

The app replaces photo_sort.py / organize.py / photo-inbox.sh (owner's request, 2026-11-25). The
rules are ported unchanged (screenshot by name or EXIF, camera Make, camera-style video names; dates:
DateTimeOriginal > QuickTime CreationDate > file name > CreateDate > Camera Uploads folder). Files the
rules do not decide go to the image model with the same prompt sets as before, now on SigLIP2.

## Calibration (`ml/bakeoff/calibrate_sorter.py`, read-only on the catalogue)
Ground truth: the owner's sorted folders (agreed 2026-11-25). Scored only on the 5,775 files the
rules leave to the model (Photos without camera info 2,106, Screenshots 1,867, Memes & graphics
1,173, Documents & receipts 417; To review 212 not scored).

| temperature | confidence floor | accuracy | sent to To review | real photo called meme |
|---|---|---|---|---|
| 50 | 0.35 | 0.842 | 0.8% | 1.3% |
| **50** | **0.40** | **0.824** | **4.1%** | **1.0%** |
| 80 | 0.45 | 0.830 | 2.6% | 1.2% |

Chosen: temperature 50, floor 0.40: when unsure the sorter asks (one tap in the Desk's review queue)
rather than misfiling. Main remaining confusions: memes read as screenshots, documents read as
screenshots (both land in folders the owner sees often).

Tried and rejected: class centroids learned from the owner's own folders (5-fold cross-validated)
reached 0.823 with 4.3% photos called memes, worse than zero-shot, so nothing is trained on the photos.

## Cut-over
The sorter starts in shadow mode (decides, logs, moves nothing). The Desk shows how often its decision
matches where the old service filed each upload. When the owner is satisfied: switch the Desk to
"Files uploads", then `sudo systemctl disable --now nextcloud-photo-inbox.service`.

Done 2026-11-26: the owner disabled and removed `nextcloud-photo-inbox.service`, the sorter was set to
"Files uploads", and a copy of a library photo dropped in `Camera Uploads` was filed to
`Duplicates/Camera Uploads/` after 2 min. Only one real upload had gone through shadow mode (it agreed),
so the first weeks of real uploads are the remaining check: watch the Desk and To review.
