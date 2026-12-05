# photos-ml: OpenVINO models for Photos (search embeddings, query translation, faces) and Files' AI
# (documents' vectors, OCR, the GPU's language model). Internal only.
FROM openvino/ubuntu24_runtime:2026.4.1
USER root
# opentelemetry-api is pinned: fastapi pulls it in unpinned, and 1.46.0 broke fastapi's own telemetry (every request a 500)
RUN pip install --no-cache-dir torch==2.14.1 --index-url https://download.pytorch.org/whl/cpu \
 && pip install --no-cache-dir transformers==5.24.1 sentencepiece==0.2.3 tokenizers==0.23.3 sacremoses==0.2.0 \
      fastapi==0.165.0 uvicorn==0.54.0 pillow==13.0.0 numpy==2.5.5 opencv-python-headless==4.14.0.94 \
      openvino-genai==2026.4.1.0 \
      opentelemetry-api==1.45.3
COPY app.py /app/app.py
# MALLOC_ARENA_MAX: fewer glibc heaps, so memory freed after a model unloads can go back to the system
ENV HF_HOME=/models/hf HF_HUB_OFFLINE=1 TRANSFORMERS_OFFLINE=1 PYTHONUNBUFFERED=1 MODELS=/models DATA=/data  MALLOC_ARENA_MAX=2
WORKDIR /app
USER 1000:1000
EXPOSE 8000
HEALTHCHECK --interval=30s --timeout=5s --start-period=30s CMD python3 -c "import urllib.request; urllib.request.urlopen('http://127.0.0.1:8000/health')"
CMD ["uvicorn", "app:app", "--host", "0.0.0.0", "--port", "8000", "--workers", "1"]
