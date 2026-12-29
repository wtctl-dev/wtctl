import assert from "node:assert/strict";
import { readdir, writeFile } from "node:fs/promises";
import { basename, join } from "node:path";
import { after, test } from "node:test";
import { setTimeout } from "node:timers/promises";
import { db } from "./db.ts";

after(() => db.$disconnect());

test("nobody else uses the database", async () => {
  const mine = basename(process.cwd());
  await db.note.deleteMany();
  await db.note.create({ data: { text: mine } });
  if (process.env.MEETING) await meet(process.env.MEETING, mine);
  const notes = await db.note.findMany();
  assert.deepEqual(notes.map((note) => note.text), [mine]);
});

/** Waits until the suite of the other worktree has come this far too. */
async function meet(meeting: string, mine: string) {
  await writeFile(join(meeting, mine), "");
  const end = Date.now() + 60_000;
  while ((await readdir(meeting)).length < 2) {
    assert(Date.now() < end, "the other suite did not come");
    await setTimeout(50);
  }
}
