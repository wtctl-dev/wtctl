# Proposal

## Why

The tests of an app need other values than the app itself: another database, another port, a quieter log. A
namespace has only one set of variables today. A `.env.test` next to it does not help under `wtctl exec`, because
most tools let a variable of the process win over the file, so the tests would run on the development database.

This change belongs to phase 1.

## What Changes

```yaml
namespace: root
env_files: [.env]
resources:
  dev: { kind: postgres }
  test: { kind: postgres }
variables:
  PORT: { generate: port }
  APP_URL: http://localhost:${PORT}
  DATABASE_URL: ${resource.dev.URL}
variants:
  test:
    env_files: [.env.test]
    variables:
      PORT: { generate: port }
      DATABASE_URL: ${resource.test.URL}
```

- A namespace can declare `variants`. Each lists only the variables that differ, and has all others of the
  namespace. It can have `env_files` of its own, which hold the complete set.
- `wtctl env`, `exec` and `shell` take `--variant <name>`. Without it, they give the default values. A variant that the
  namespace does not have is the new error `variant_not_found`.
- In a variant, `${NAME}` is the value of the variant, also in a text that it does not list: `APP_URL` above has the
  port of `test`. `${root.PORT}` is always a default value, and `${root.test.PORT}` that of a variant.
- A variant can have generated values of its own. One that it does not list is shared with the default.
- `wtctl rotate` replaces the values of the variants together with those of the namespace. It has no flag for them.
- `wtctl status` shows the ports and the leftovers of variants.
- `wtctl validate` and `wtctl schema` know `variants`.

### Out of scope

- Resources in a variant. A namespace declares all of its resources, and a variant refers to the one that it needs.
- Rotating one variant alone.
- A variant for the whole project. Each namespace has its own, and a reference says which one it means.
- Choosing a variant without the flag, such as by the name of the program or by a setting.

### Requirements delivered

- **VAR-11**, which this change adds to `docs/prd.md`: "A namespace can have variants, such as one for tests, that give
  other values to the same variables. A flag of `wtctl env`, `wtctl exec` and `wtctl shell` chooses one, and a variant
  can have env files of its own."
- **VAR-2** and **VAR-3**, for variants.
- **CFG-1**, **CFG-7** and **CFG-8**, for `variants`. CFG-1 names them too.

### Open questions settled

None.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `project-config`: the setting `variants`, its names, and references to a variable of a variant.
- `variables`: the flag `--variant`, and which value a variable has in a variant.
- `generators`: generated values of a variant, and what `rotate` does with them.
- `environments`: ports and leftovers of variants in `status`.
- `env-files`: the files of a variant.

## Impact

- **Code:** `VariableName` in `wtctl-model` gets a variant. `wtctl-config` reads the setting and completes each variant.
  `wtctl-registry` stores the variant with a generated value. The commands pass it on.
- **Public interface:** `variants` in the config, `--variant`, the error code `variant_not_found`, and a field `variant`
  in the JSON of `env`, `rotate`, `status` and in `env_files` of `attach`. It is `null` for a default value. Fields are
  only added, so `schema_version` stays.
- **Database:** one new column. Values that are there are kept.
- **Dependencies:** none are new.

## Depends on

None
