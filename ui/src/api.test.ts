import { afterEach, beforeEach, expect, it, vi } from "vitest";

async function tokenSentFrom(url: string): Promise<string | undefined> {
  window.history.replaceState({}, "", url);
  vi.resetModules();
  const { api } = await import("./api");
  await api.projects();
  const init = vi.mocked(fetch).mock.lastCall?.[1];
  return (init?.headers as Record<string, string>)["x-toolbox-token"];
}

beforeEach(() => {
  window.sessionStorage.clear();
  vi.stubGlobal("fetch", vi.fn(async () => new Response("[]")));
});
afterEach(() => vi.unstubAllGlobals());

it("takes the token out of the address bar and still has it after a reload", async () => {
  expect(await tokenSentFrom("/?project=3&t=first")).toBe("first");
  expect(window.location.search).toBe("?project=3");
  expect(await tokenSentFrom(window.location.href)).toBe("first");
});

it("uses a newer token in the URL over the one it kept", async () => {
  await tokenSentFrom("/?t=first");
  expect(await tokenSentFrom("/?t=second")).toBe("second");
  expect(await tokenSentFrom("/")).toBe("second");
});
