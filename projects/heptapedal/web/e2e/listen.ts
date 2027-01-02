// Starts an HTTP server for the browser tests on a port the operating system picks, on 127.0.0.1,
// and returns its URL and a function that stops it.
import { createServer, type RequestListener } from "node:http";
import type { AddressInfo } from "node:net";

export type Running = { url: string; stop: () => Promise<void> };

export async function listen(handler: RequestListener): Promise<Running> {
  const server = createServer(handler);
  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  const { port } = server.address() as AddressInfo;
  return {
    url: `http://127.0.0.1:${port}`,
    stop: () => new Promise<void>((resolve) => server.close(() => resolve())),
  };
}

// The request's body, as text.
export async function body(req: Parameters<RequestListener>[0]): Promise<string> {
  const chunks: Buffer[] = [];
  for await (const chunk of req) chunks.push(chunk as Buffer);
  return Buffer.concat(chunks).toString("utf8");
}

export function json(res: Parameters<RequestListener>[1], status: number, value: unknown): void {
  res.writeHead(status, { "content-type": "application/json" });
  res.end(JSON.stringify(value));
}
