#!/usr/bin/env bash
set -euo pipefail

SRC_DIR="${1:-/tmp/orianna-build}"
TAG="${2:-local/orianna-hub:2.0.0-alpha.1}"
VITE_BASE_PATH="${VITE_BASE_PATH:-/orianna/}"

if [ ! -f "${SRC_DIR}/deploy/Dockerfile.debian" ]; then
  echo "ERROR: ${SRC_DIR}/deploy/Dockerfile.debian not found" >&2
  exit 1
fi

# Never route bulk Docker/APT/Cargo/NPM downloads through slow SSH tunnels
unset HTTP_PROXY HTTPS_PROXY http_proxy https_proxy ALL_PROXY all_proxy

echo "Building ${TAG} from ${SRC_DIR} (VITE_BASE_PATH=${VITE_BASE_PATH}, CARGO_BUILD_JOBS=2)..."
docker build \
  --build-arg NODE_IMAGE=swr.cn-north-4.myhuaweicloud.com/ddn-k8s/docker.io/library/node:24-slim \
  --build-arg RUST_IMAGE=swr.cn-north-4.myhuaweicloud.com/ddn-k8s/docker.io/library/rust:1.93-bookworm \
  --build-arg RUNTIME_IMAGE=swr.cn-north-4.myhuaweicloud.com/ddn-k8s/docker.io/library/debian:bookworm-slim \
  --build-arg APT_MIRROR=http://mirrors.ustc.edu.cn \
  --build-arg CARGO_BUILD_JOBS=2 \
  --build-arg CARGO_CRATES_MIRROR=sparse+https://mirrors.ustc.edu.cn/crates.io-index/ \
  --build-arg NPM_REGISTRY=https://registry.npmmirror.com \
  --build-arg VITE_BASE_PATH="${VITE_BASE_PATH}" \
  -f "${SRC_DIR}/deploy/Dockerfile.debian" \
  -t "${TAG}" \
  "${SRC_DIR}"
