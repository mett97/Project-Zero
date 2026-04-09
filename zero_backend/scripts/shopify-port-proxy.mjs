#!/usr/bin/env node

import http from "node:http";

const listenPort = Number.parseInt(
  process.env.SHOPIFY_PROXY_PORT || process.env.PORT || process.env.SERVER_PORT || "",
  10,
);
const targetPort = Number.parseInt(process.env.API_PORT || "8000", 10);
const targetHost = process.env.SHOPIFY_PROXY_TARGET_HOST || "127.0.0.1";

if (!Number.isFinite(listenPort) || listenPort <= 0) {
  console.error("[shopify-port-proxy] missing SHOPIFY_PROXY_PORT/PORT/SERVER_PORT");
  process.exit(1);
}

if (!Number.isFinite(targetPort) || targetPort <= 0) {
  console.error("[shopify-port-proxy] invalid API_PORT");
  process.exit(1);
}

const server = http.createServer((request, response) => {
  const upstream = http.request(
    {
      hostname: targetHost,
      port: targetPort,
      method: request.method,
      path: request.url,
      headers: {
        ...request.headers,
        host: `${targetHost}:${targetPort}`,
      },
    },
    (upstreamResponse) => {
      response.writeHead(upstreamResponse.statusCode || 502, upstreamResponse.headers);
      upstreamResponse.pipe(response);
    },
  );

  upstream.on("error", (error) => {
    if (response.headersSent) {
      response.destroy(error);
      return;
    }

    response.writeHead(503, { "content-type": "text/plain; charset=utf-8" });
    response.end(`backend proxy unavailable: ${error.message}`);
  });

  request.on("aborted", () => upstream.destroy());
  request.pipe(upstream);
});

server.on("clientError", (error, socket) => {
  socket.end("HTTP/1.1 400 Bad Request\r\n\r\n");
  console.error("[shopify-port-proxy] client error:", error.message);
});

server.listen(listenPort, "0.0.0.0", () => {
  console.log(
    `[shopify-port-proxy] forwarding 0.0.0.0:${listenPort} -> http://${targetHost}:${targetPort}`,
  );
});

function shutdown(signal) {
  server.close(() => process.exit(0));
  setTimeout(() => process.exit(0), 500).unref();
  console.log(`[shopify-port-proxy] received ${signal}, shutting down`);
}

process.on("SIGINT", () => shutdown("SIGINT"));
process.on("SIGTERM", () => shutdown("SIGTERM"));
