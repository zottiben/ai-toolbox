import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { api } from "./api";
import { Machine, machineLabel, toggled } from "./Machine";
import type { MachineSetup, SetupItem, SetupLocal } from "./types";

vi.mock("./api", () => ({
  api: {
    setup: vi.fn(),
    setupPlan: vi.fn(),
    setupApply: vi.fn(),
    setupLocal: vi.fn(),
    setupSave: vi.fn(),
  },
}));

const herd: SetupItem = {
  id: "mcp:herd", kind: "mcp", name: "herd", from: ["work"], chosen: false, state: "leftover",
  act: "keep", status: "here, but not in this machine's profiles", detail: null, yours: null,
  ours: null, needs: null, toggle: { label: "remove it", decline: false, accept: true },
};
const theme: SetupItem = {
  id: "setting:theme", kind: "setting", name: "theme", from: ["base"], chosen: true,
  state: "edited", act: "keep", status: "yours, so it is kept", detail: null,
  yours: 'theme: "mine"', ours: 'theme: "dark"', needs: null,
  toggle: { label: "use the setup's", decline: false, accept: true },
};
const setup: MachineSetup = {
  id: "one", first_run: false,
  profiles: [
    { name: "base", label: "Base", summary: "Every machine.", chosen: true },
    { name: "work", label: "Work", summary: "Only work.", chosen: false },
  ],
  items: [theme, herd], changes: [], commands: [], warnings: [], after: [], blocked: null,
  choices: { profiles: [], decline: [], accept: [] },
};
const removing: MachineSetup = {
  ...setup, id: "two",
  items: [theme, { ...herd, act: "remove", status: "will be removed" }],
  changes: [{ id: "mcp:herd", act: "remove", summary: "remove MCP server herd" }],
  after: ["Restart Pi, or run `/reload` in it."],
  choices: { profiles: [], decline: [], accept: ["mcp:herd"] },
};

beforeEach(() => {
  vi.resetAllMocks();
  vi.mocked(api.setup).mockResolvedValue(setup);
  vi.mocked(api.setupPlan).mockResolvedValue(removing);
  vi.mocked(api.setupApply).mockResolvedValue({
    files: 1, stale: [], commands: [], backup: "/Users/me/.ai-toolbox/backups/setup-1",
  });
});

async function open(step: string) {
  const onChanged = vi.fn();
  render(<Machine onChanged={onChanged} />);
  fireEvent.click(await screen.findByRole("button", { name: new RegExp(step) }));
  return onChanged;
}

describe("this machine", () => {
  it("writes nothing until the shown changes are applied", async () => {
    const onChanged = await open("MCP servers");
    fireEvent.click(screen.getByRole("button", { name: "herd: remove it" }));
    await screen.findByText("will be removed");
    expect(screen.getByRole("button", { name: /Review/ }).textContent).toContain("1 change");
    expect(api.setupPlan).toHaveBeenCalledExactlyOnceWith(removing.choices);
    expect(api.setupApply).not.toHaveBeenCalled();

    fireEvent.click(screen.getByRole("button", { name: /Review/ }));
    expect(screen.getByText("remove MCP server herd")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Apply 1 change" }));
    await screen.findByText("This machine is set up.");
    expect(api.setupApply).toHaveBeenCalledExactlyOnceWith("two", removing.choices);
    expect(onChanged).toHaveBeenCalledOnce();
    expect(screen.getByText("Restart Pi, or run /reload in it.")).toBeTruthy();
  });

  it("plans again when a profile is ticked, and never offers to untick the base", async () => {
    await open("Profiles");
    const base = screen.getByRole("checkbox", { name: /Base/ }) as HTMLInputElement;
    expect([base.checked, base.disabled]).toEqual([true, true]);
    const work = screen.getByRole("checkbox", { name: /Work/ }) as HTMLInputElement;
    vi.mocked(api.setupPlan).mockRejectedValue(new Error("no"));
    fireEvent.click(work);
    expect(work.checked).toBe(true);
    await screen.findByRole("alert");
    expect(work.checked).toBe(false);
    await waitFor(() =>
      expect(api.setupPlan).toHaveBeenCalledWith({ profiles: ["work"], decline: [], accept: [] }),
    );
  });

  it("shows both sides of a value somebody changed", async () => {
    await open("Settings and packages");
    const row = screen.getByText("theme").closest("li")!;
    expect(within(row).getByText('theme: "mine"')).toBeTruthy();
    expect(within(row).getByText('theme: "dark"')).toBeTruthy();
    expect(screen.queryByText("herd")).toBeNull();
  });

  it("says which package failed, with what it printed", async () => {
    vi.mocked(api.setup).mockResolvedValue(removing);
    vi.mocked(api.setupApply).mockResolvedValue({
      files: 0, stale: [], backup: null,
      commands: [{ line: "pi install npm:x", ok: false, output: "offline" }],
    });
    await open("Review");
    fireEvent.click(screen.getByRole("button", { name: "Apply 1 change" }));
    await screen.findByText("pi install npm:x failed");
    expect(screen.getByText("offline")).toBeTruthy();
    expect(screen.queryByText("This machine is set up.")).toBeNull();
  });

  it("shows the new changes when the old ones were out of date", async () => {
    vi.mocked(api.setup).mockResolvedValue(removing);
    vi.mocked(api.setupApply).mockRejectedValue(new Error("nothing was written"));
    await open("Review");
    fireEvent.click(screen.getByRole("button", { name: "Apply 1 change" }));
    expect((await screen.findByRole("alert")).textContent).toBe("nothing was written");
    expect(api.setupPlan).toHaveBeenCalledWith(removing.choices);
  });

  it("lets a machine that already matches be remembered", async () => {
    vi.mocked(api.setup).mockResolvedValue({ ...setup, first_run: true });
    await open("Review");
    fireEvent.click(screen.getByRole("button", { name: "Remember these choices" }));
    await screen.findByText("This machine is set up.");
    expect(api.setupApply).toHaveBeenCalledExactlyOnceWith("one", setup.choices);
  });

  it("has nothing to press once everything is applied", async () => {
    await open("Review");
    const button = screen.getByRole("button", { name: "Nothing to apply" }) as HTMLButtonElement;
    expect(button.disabled).toBe(true);
  });

  it("cannot apply what is blocked", async () => {
    vi.mocked(api.setup).mockResolvedValue({ ...removing, blocked: "Pi is not installed." });
    await open("Review");
    expect(screen.getByText("Pi is not installed.")).toBeTruthy();
    const button = screen.getByRole("button", { name: "Apply 1 change" }) as HTMLButtonElement;
    expect(button.disabled).toBe(true);
  });

  it("keeps the two lists of choices apart", () => {
    const start = { profiles: [], decline: ["mcp:herd"], accept: ["other"] };
    expect(toggled(start, herd)).toEqual({
      profiles: [], decline: [], accept: ["other", "mcp:herd"],
    });
    expect(toggled(start, { ...herd, toggle: null })).toBe(start);
  });

  it("names its state for the sidebar", () => {
    expect(machineLabel(setup)).toBe("up to date");
    expect(machineLabel(removing)).toBe("1 change");
    expect(machineLabel({ ...setup, first_run: true })).toBe("not set up");
  });
});

describe("saving from this machine", () => {
  const local: SetupLocal[] = [
    { id: "mcp:new", kind: "mcp", name: "new", replaces: null, detail: "starts x", blocked: null },
    { id: "setting:key", kind: "setting", name: "key", replaces: null, detail: "", blocked: "it holds a secret" },
  ];

  it("picks nothing, and saves only what is picked to the chosen profile", async () => {
    vi.mocked(api.setupLocal).mockResolvedValue(local);
    vi.mocked(api.setupSave).mockResolvedValue({ files: ["setup/work.json"], root: "/c" });
    await open("Save from this machine");
    const box = (await screen.findByRole("checkbox", { name: /new/ })) as HTMLInputElement;
    expect(box.checked).toBe(false);
    expect((screen.getByRole("button", { name: "Save 0 items" }) as HTMLButtonElement).disabled).toBe(true);
    expect((screen.getByRole("checkbox", { name: /key/ }) as HTMLInputElement).disabled).toBe(true);

    fireEvent.click(box);
    fireEvent.change(screen.getByRole("combobox"), { target: { value: "work" } });
    fireEvent.click(screen.getByRole("button", { name: "Save 1 item" }));
    await screen.findByText(/Saved 1 file in/);
    expect(api.setupSave).toHaveBeenCalledExactlyOnceWith(["mcp:new"], "work");
  });

  it("can put new items in a profile that does not exist yet, as the CLI can", async () => {
    vi.mocked(api.setupLocal).mockResolvedValue(local);
    vi.mocked(api.setupSave).mockResolvedValue({ files: ["setup/home-lab.json"], root: "/c" });
    await open("Save from this machine");
    fireEvent.click(await screen.findByRole("checkbox", { name: /new/ }));
    fireEvent.change(screen.getByRole("combobox"), { target: { value: "" } });
    const save = screen.getByRole("button", { name: "Save 1 item" }) as HTMLButtonElement;
    expect(save.disabled).toBe(true);

    vi.mocked(api.setupPlan).mockResolvedValue({
      ...setup,
      profiles: [...setup.profiles, { name: "home-lab", label: "Home lab", summary: "", chosen: false }],
    });
    fireEvent.change(screen.getByRole("textbox", { name: "Name of the new profile" }), {
      target: { value: "home-lab" },
    });
    fireEvent.click(save);
    await screen.findByText(/Saved 1 file in/);
    expect(api.setupSave).toHaveBeenCalledExactlyOnceWith(["mcp:new"], "home-lab");
    await screen.findByRole("option", { name: "Home lab" });
    expect((screen.getByRole("combobox") as HTMLSelectElement).value).toBe("home-lab");
  });
});
