# Built from the root of the repository, because the guides live in docs/:
#   docker build -f site/Dockerfile -t anyvox-site .
FROM node:26.15.1-alpine AS build
ENV ASTRO_TELEMETRY_DISABLED=1
WORKDIR /repo/site
COPY site/package.json site/package-lock.json ./
RUN npm ci
COPY docs /repo/docs
COPY site ./
RUN npm run build
# The installer of release.json, checked: a wrong file stops the build.
RUN node scripts/fetch-installer.mjs dist /repo/download.conf

FROM nginx:1.30.9-alpine
COPY site/nginx/site.conf /etc/nginx/conf.d/default.conf
COPY site/nginx/security-headers.conf /etc/nginx/security-headers.conf
COPY --from=build /repo/download.conf /etc/nginx/download.conf
COPY --from=build /repo/site/dist /usr/share/nginx/html
HEALTHCHECK --interval=30s --timeout=3s --start-period=5s \
    CMD wget -q -O /dev/null http://127.0.0.1/en/ || exit 1
