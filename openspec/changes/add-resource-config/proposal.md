# Proposal

## Why

The orchestrator can set up resources, but a project cannot ask for any yet. This change
lets the config declare them, and lets variables use what they give, such as the address of
a database.

This change belongs to phase 1.

## What Changes

- A namespace can declare `resources`. Each has a `kind`, and the settings of that kind.
- Settings can hold the same references as variables: to variables, the vault, the shell and
  the ID of the environment.
- `${resource.dev.URL}` gives an output of a resource, and `${api.resource.dev.URL}` one of
  another namespace. Variables and resources can both use it.
- `wtctl attach` sets the resources up, and brings them in line with the config when it is
  run again. This can delete a resource and its data without asking, and `attach` says so.
- `wtctl attach` fails when a resource needs a value of the vault or the shell that is
  missing. For a variable, that stays a warning.
- `wtctl status` lists the resources and whether they are ready.
- `wtctl validate` and `wtctl schema` know resources.

No kind exists yet, so a config that declares a resource is still refused. The tests use the
fake adapter.

### Out of scope

- Any real kind: `add-postgres`.
- Replacing generated values that a resource uses: `add-resource-renewal`. Until then, the
  resource keeps the old one.
- Outputs with a dot in their name, such as those for the ports of a container. They come in
  phase 3.
- Attaching only some namespaces. This comes in phase 2.

### Requirements delivered

- **CFG-1**, **CFG-7** and **CFG-8**, for resources.
- **NS-1**, **NS-3** and **NS-5**, for resources.
- **VAR-1** and **VAR-10**, for the outputs of resources.
- **RES-6**.
- **ENV-10** and **CLI-3**, as corrected below.

This change also corrects these documents, as `docs/design/resources.md` explains:

- `docs/prd.md`: ENV-10 needs no flag. VLT-2 and VAR-10 say when a missing value is an error,
  and that outputs can be referred to. Section 5 no longer calls a port or a cache directory a
  resource.
- `docs/constitution/product-principles.md` and `openspec/config.yaml`: the principle on
  destructive operations gets an exception for `attach`.
- `docs/constitution/rust.md`: the JSON Schema for the settings of a kind belongs to its
  adapter.

### Open questions settled

None.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `project-config`: the setting `resources`, and references to outputs.
- `variables`: the value of an output, and when a value of the shell is stored.
- `environments`: `attach` sets resources up, and `status` shows them.

## Impact

- **Code:** `wtctl-config` reads resources and sorts them together with variables. The
  orchestrator fills in their settings. `attach`, `status`, `env`, `exec`, `shell`, `validate`,
  `schema` and `vault` change.
- **Public interface:** `resources` in the config and in the output of `attach` and `status`,
  the references to outputs, and the error code `value_missing`.

## Depends on

- `add-adapters`
