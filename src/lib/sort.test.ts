import { expect, test } from "vitest";
import { sortChildren } from "./sort";
import type { Entry } from "./types";

const folder = (id: string, title: string, addedAt: string): Entry => ({
  kind: "folder", id, title, icon: null, notes: "", children: [], addedAt, updatedAt: addedAt,
});

const items = [
  folder("1", "game 10", "2026-01-02T00:00:00Z"),
  folder("2", "Game 2", "2026-01-03T00:00:00Z"),
  folder("3", "alpha", "2026-01-01T00:00:00Z"),
];

const ids = (e: Entry[]) => e.map((x) => x.id);

test("manual keeps order", () => expect(ids(sortChildren(items, "manual"))).toEqual(["1", "2", "3"]));
test("name is natural and case-insensitive", () => expect(ids(sortChildren(items, "name"))).toEqual(["3", "2", "1"]));
test("added is newest first", () => expect(ids(sortChildren(items, "added"))).toEqual(["2", "1", "3"]));
test("does not mutate input", () => {
  sortChildren(items, "name");
  expect(ids(items)).toEqual(["1", "2", "3"]);
});
