// Starts the production build (.next/, from //projects/heptapedal/web:build) for the browser tests,
// on a port the operating system picks, so parallel runs never collide. e2e/setup.ts calls it before
// the tests and the returned function after them; the address reaches the tests through
// HEPTA_WEB_URL, which Playwright passes on to its workers
// (specs/017-heptapedal-nextjs-scaffold/research.md, R7).
import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import next from "next";

export default async function startServer(): Promise<() => Promise<void>> {
  const app = next({ dev: false, dir: process.cwd() });
  await app.prepare();
  const handle = app.getRequestHandler();

  const server = createServer((req, res) => {
    void handle(req, res);
  });
  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  const { port } = server.address() as AddressInfo;
  process.env.HEPTA_WEB_URL = `http://127.0.0.1:${port}`;

  return async () => {
    await new Promise<void>((resolve) => server.close(() => resolve()));
    await app.close();
  };
}
