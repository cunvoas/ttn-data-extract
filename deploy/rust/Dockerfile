# Image minimale distroless (binaires pré-compilés hors Docker via ./prepare.sh)
FROM gcr.io/distroless/cc-debian12 AS runtime

# COPY --chown + --chmod évite d'avoir besoin d'un shell dans distroless (BuildKit requis)
COPY --chown=1001:1001 --chmod=0550 ttn-data-extract /usr/local/bin/ttn-data-extract
COPY --chown=1001:1001 --chmod=0550 healthcheck      /usr/local/bin/healthcheck
COPY --chown=1001:1001 --chmod=0440 log4rs.yaml      /usr/local/bin/log4rs.yaml

# Utilisateur non-root (aligné avec init.sh : 1001:1001)
USER 1001:1001

ENV LOG4RS_CONFIG=/usr/local/bin/log4rs.yaml \
    API_PORT=8080

EXPOSE 8080

WORKDIR /usr/local/bin
ENTRYPOINT ["/usr/local/bin/ttn-data-extract"]

HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 \
    CMD ["/usr/local/bin/healthcheck", "127.0.0.1:8080", "/health"]
