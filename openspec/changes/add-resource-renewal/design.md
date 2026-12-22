# Design

## Context

The server replaces generated values in two requests, `RotateValues` and `MakeValues`. It has the
row of each resource, and in `uses` which values and other resources that one uses. The values of
a resource itself are generated values with the resource as their owner, which both requests have
left alone so far.

The hash of the settings holds references in place of generated values, so replacing one does not
look like a changed setting.

## Goals / Non-Goals

**Goals:**

- A value and the resource that uses it never differ without the server knowing it.

**Non-Goals:**

- Renewing without a moment in which a running app has the old password. Programs keep the old
  values until they are started again, as today.

## Decisions

### 1. The server marks, the CLI renews

In the transaction that replaces a value, the server sets the state of every resource that uses it
to `renewing`, and of every one that uses such a resource, as far as the links go. It finds them in
`uses`. The answer names them.

The CLI then renews them in the order of their links, and reports each as ready. If it dies, the
state says what is left to do.

*Alternative:* the CLI tells the server which resources to mark. The server already knows, and the
CLI could be wrong when another command has changed something.

### 2. `renewing` is not `creating`

An unfinished resource with the same settings is finished with the operation that was begun:
`create` for `creating`, and `renew` for `renewing`. A resource that was still `creating` stays so
when a value is replaced, because `create` uses the new one anyway.

### 3. The operation

```rust
async fn renew(record: &Self::Record, values: &Values) -> Result<(), Failure>;
```

It puts the values in place, keeps the data, and can be repeated. It has no default: removing and
creating would lose the data without anybody saying so. The record does not change, because it
names the values and does not hold them.

It does not get the old value. After a crash or a lost key, nobody has it, so no adapter may rely
on it.

### 4. Who may replace

`MakeValues` gains a field that says what happens to a value that a resource uses: `Replace`, which
`attach` sends, or `Keep`, which the others send. With `Keep`, the answer has the old value, and
none when it cannot be decrypted. A value that is only missing is made in both cases.

`rotate` keeps a value that the config no longer asks for as long as a recorded resource uses it.
The next `attach` removes the resource, and the next `rotate` the value.

### 5. What rotate does

```
 read the resources -> look up what renewing needs: fail when it is missing
   -> compare with the config: fail when `attach` has to come first
   -> replace the values -> renew each marked resource -> report
```

The scope covers the values of a resource by its namespace. `Scope::Variable` covers only that
variable, and the resources that use it are renewed all the same.

`attach` has to come first when a resource needs the config for its new value and has other
settings there, or is gone from it, and when it uses an unfinished resource that is not renewed
too. Renewing it then would store a value that nobody has.

After the values are replaced, there is no way back. When `renew` fails, the command fails, and
its message says that `wtctl attach` finishes it. Until then, an app that is started gets the new
password and cannot connect.

*Alternative:* giving the resource the new value first, and storing it afterwards. A crash in between
would leave a database whose password nobody knows.

### 6. Platforms

Nothing here differs between Linux and macOS, or would on Windows.

### 7. Tests

- **In `wtctl-registry`:** marking through one and two links, `Keep` and `Replace` for a changed
  generator and a lost key, and a value that is kept because a resource uses it.
- **In the orchestrator, with the fake adapter:** a renewal that fails and is finished by the next
  `attach`, the order, and a missing value that stops `rotate` before it replaces anything.
- **Through the binary:** the empty list `renewed`. The tests that exist for `rotate` pass.

## Risks / Trade-offs

- [`rotate` can now fail after it has replaced values] → The message says what to run. The resource is
  shown as unfinished by `wtctl status`.
- [Two commands at once in one worktree could leave a resource with the first of two new values] →
  Commands are taken to run one after the other in a worktree, so nothing guards against it.
- [More is renewed than needed, because every link counts] → Renewing keeps the data and can be
  repeated, so it costs only time.
