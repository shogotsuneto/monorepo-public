# Pre-bakes the embedding model into the Text Embeddings Inference (TEI) image so
# the server needs no model download at startup. Used by both the Kind
# `embeddings` release (deploy/charts/embeddings) and docker-compose, so a fresh
# pod / container is ready immediately and works offline.
#
# TEI's CPU image is x86_64-only, so this builds linux/amd64 (runs under Rosetta
# on Apple Silicon, like the base image did before).
ARG TEI_IMAGE=ghcr.io/huggingface/text-embeddings-inference:cpu-latest
ARG MODEL_ID=intfloat/multilingual-e5-small

# Stage 1: fetch the model into TEI's cache layout (/data) at build time.
FROM python:3.11-slim AS fetch
ARG MODEL_ID
RUN pip install --no-cache-dir huggingface_hub
RUN python -c "from huggingface_hub import snapshot_download; snapshot_download('$MODEL_ID', cache_dir='/data')"

# Stage 2: the TEI server with the model baked in.
FROM ${TEI_IMAGE}
ARG MODEL_ID
COPY --from=fetch /data /data
# TEI resolves models from this cache; ship the model and force offline so the
# server never reaches the Hub. MODEL_ID drives the router with no CLI args, so
# neither docker-compose nor the Helm chart needs to repeat it.
ENV HUGGINGFACE_HUB_CACHE=/data \
    HF_HUB_OFFLINE=1 \
    MODEL_ID=${MODEL_ID}
