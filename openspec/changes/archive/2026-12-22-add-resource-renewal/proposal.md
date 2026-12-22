# Proposal

## Why

`wtctl rotate` replaces generated values, and the password of a database will be one of them.
The database has to get the new password too, or the app can no longer connect. Today, `exec`
also replaces a value when its generator was changed, and a resource that uses it would never
hear of it.

This change belongs to phase 1.

## What Changes

- `rotate` also replaces the generated values of resources, and gives each resource its new one.
  The data of the resource is kept.
- `attach` does the same when the generator of a value was changed, or when the value cannot be
  decrypted any more.
- `env`, `exec` and `shell` no longer replace a value that a resource uses. They give the old
  one until the next `attach`.
- When a renewal is cut short, the next `attach` finishes it.
- `rotate` lists the resources that it renewed.

### Out of scope

- Asking before `rotate` deletes data. An adapter that cannot keep the data does not exist yet.
  The question comes with the first one.
- Rotating the values of a single resource. `rotate` takes a variable, a namespace or everything.
- Noticing a new value in the vault. It comes with containers, in phase 3.

### Requirements delivered

- **GEN-1**, **GEN-2** and **GEN-4**, for resources, as corrected below.

This change also corrects `docs/prd.md`: GEN-2 says that a value which a resource uses is replaced
only by `attach` and `rotate`, and GEN-4 names the values of resources.

### Open questions settled

None.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `resources`: renewing a resource.
- `generators`: who replaces a value that a resource uses, and what `rotate` covers and reports.
- `environments`: `attach` reports a resource that it renewed.

## Impact

- **Code:** the interface of the adapters gains `renew`. The registry marks resources when it
  replaces a value. `rotate` and `attach` renew.
- **Database:** no step. The column for the state takes one more text.
- **Public interface:** `renewed` in the output of `rotate`, and as an `action` of `attach`.

## Depends on

- `add-resource-config`
