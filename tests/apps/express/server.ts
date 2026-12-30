import express from "express";
import { db } from "./db.ts";

const app = express();
app.use(express.text());

app.get("/notes", async (_request, response) => {
  response.type("text").send(await notes());
});

app.post("/notes", async (request, response) => {
  await db.note.create({ data: { text: request.body } });
  response.type("text").send(await notes());
});

async function notes() {
  const all = await db.note.findMany({ orderBy: { id: "asc" } });
  return all.map((note) => `${note.text}\n`).join("");
}

app.listen(Number(process.env.PORT), "127.0.0.1");
