---
title: Tests
description: Other values for your tests, and a second database that they can empty.
summary: Other values, and a second database
group: Guides
order: 4
search:
  title: A test database for each git worktree
  description: Run tests in several git worktrees at the same time. Each has a test database of its own, which the tests can empty without touching your data.
---

With this guide, your tests run on a database of their own in each worktree. They can empty it without touching the data
that you work with, and the tests of two worktrees never meet.

## Add a variant

A **variant** gives other values to the same variables. This one is called `test`:

```yaml title="wtctl.yaml"
resources:
  dev:
    kind: postgres
  test:
    kind: postgres
variables:
  PORT:
    generate: port
    range: web
  APP_URL: http://localhost:${PORT}
  DATABASE_URL: ${resource.dev.URL}
  LOG_LEVEL: debug
variants:
  test:
    variables:
      PORT:
        generate: port
      DATABASE_URL: ${resource.test.URL}
      LOG_LEVEL: warn
```

A variant lists only what differs, and has everything else from the app. `APP_URL` is not in the list, but it still has
the port of the tests, because `${PORT}` always means the value of the variant that you use.

> **Give the variant its own generator**
>
> A value that wtctl makes is shared, unless the variant has a generator too. Without its own `PORT`, the tests here
> would use the port of your app.

## Run your tests

Commit the change on your base branch. `wtctl attach` creates the second database, and `--variant` chooses the values:

```console
$ wtctl attach
$ wtctl exec --variant test npm run migrate
$ wtctl exec --variant test npm test
```

`wtctl env` and `wtctl shell` take `--variant` too.

> **Without `--variant`, your tests use the database of your app**
>
> `wtctl exec npm test` works too, and if your tests empty their tables, the data that you work with is gone. A person or
> an agent forgets the flag sooner or later.

## Do without the flag

If your app can read another variable in its tests, give the test database one of its own, and no variant:

```yaml title="wtctl.yaml"
resources:
  dev:
    kind: postgres
  test:
    kind: postgres
variables:
  DATABASE_URL: ${resource.dev.URL}
  TEST_DATABASE_URL: ${resource.test.URL}
```

Let the test settings of your app read `TEST_DATABASE_URL`, and fail when it is missing. In Phoenix, that is
`config/runtime.exs`:

```elixir title="config/runtime.exs"
database_url = if config_env() == :test, do: "TEST_DATABASE_URL", else: "DATABASE_URL"
config :shop, Shop.Repo, url: System.fetch_env!(database_url)
```

Then `wtctl exec mix test` always uses the right one.

## An env file for the tests

Some tools read `.env.test` on their own. Name it in the variant, and add it to `.gitignore`. wtctl replaces the whole
file, so [save your own values first](/docs/env-files/):

```yaml title="wtctl.yaml"
env_files:
  - .env
variables:
  PORT:
    generate: port
    range: web
variants:
  test:
    env_files:
      - .env.test
    variables:
      PORT:
        generate: port
```

## If your framework creates the test database itself

Some frameworks create a database for each run, under a name that they make from that of your app's database, and delete
it afterwards. Django is one: it puts `test_` in front of the name. The database of your app already has another name in
each worktree, so that of the tests has too. You need neither a second database nor a variant:

```console
$ wtctl exec python manage.py test --noinput
```

With `--noinput`, Django does not stop to ask when a run that was cut short has left its database behind.

> **Do not point such a framework at a database from wtctl**
>
> Django deletes the database that it runs its tests on. Your next run would then have none, and `wtctl attach` does not
> bring it back.

wtctl does not delete a database that your framework created. If a run was cut short, its database stays behind after
`wtctl detach`, which names it.
