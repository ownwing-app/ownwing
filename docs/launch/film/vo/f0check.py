import sys, numpy as np, librosa
for p in sys.argv[1:]:
    y, sr = librosa.load(p, sr=16000)
    a, va, _ = librosa.pyin(y, fmin=60, fmax=180, sr=sr); b, vb, _ = librosa.pyin(y, fmin=150, fmax=450, sr=sr)
    c = librosa.feature.spectral_centroid(y=y, sr=sr)[0]
    print(p.split("/")[-1], "low-band voiced %.2f med %.0f" % (np.mean(va), np.nanmedian(a)), "| high-band voiced %.2f med %.0f" % (np.mean(vb), np.nanmedian(b)), "| centroid %.0f" % np.median(c), flush=True)
