# Serveur HTTP statique Rust minimal (gzip/brotli + /health natif)
FROM joseluisq/static-web-server:2 AS sws

# Image minimale distroless (dist/ et healthcheck pré-compilés hors Docker via ./prepare.sh)
FROM gcr.io/distroless/cc-debian12 AS runtime

COPY --from=sws --chown=1001:1001 --chmod=0550 /static-web-server /usr/local/bin/static-web-server
COPY --chown=1001:1001 --chmod=0550 healthcheck /usr/local/bin/healthcheck
COPY --chown=1001:1001 dist /var/www

USER 1001:1001

ENV SERVER_PORT=8080 \
    SERVER_ROOT=/var/www \
    SERVER_HEALTH=true \
    SERVER_COMPRESSION=true \
    SERVER_LOG_LEVEL=info

EXPOSE 8080

WORKDIR /var/www
ENTRYPOINT ["/usr/local/bin/static-web-server"]

HEALTHCHECK --interval=30s --timeout=5s --start-period=5s --retries=3 \
    CMD ["/usr/local/bin/healthcheck", "127.0.0.1:8080", "/health"]
