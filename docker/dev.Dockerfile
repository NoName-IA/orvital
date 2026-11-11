# Entorno de desarrollo: Rust + Python para documentación.
FROM rust:1-slim-trixie
RUN apt-get update \
    && apt-get install -y --no-install-recommends python3 python3-venv curl ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && rustup component add rustfmt clippy
COPY docs/requirements.txt /tmp/docs-requirements.txt
RUN python3 -m venv /opt/docs && /opt/docs/bin/pip install --no-cache-dir -r /tmp/docs-requirements.txt
ENV PATH="/opt/docs/bin:${PATH}"
WORKDIR /work
