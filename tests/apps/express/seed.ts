import { db } from "./db.ts";

const text = "seeded";
await db.note.upsert({ where: { text }, create: { text }, update: {} });
await db.$disconnect();
