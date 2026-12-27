# Design

## Context

An adapter plans, creates, starts, renews and removes one thing, from a record that has to be enough to remove it
without a worktree. With `add-resource-start`, it gets the folder of the namespace for everything but the removal, and
`attach` calls it for ready resources too. With `copy-before-resources`, copied files are there when it plans.

What is said here about Compose was tried with the versions 5.1.3 and 2.26.0.

## Goals / Non-Goals

**Goals:**

- The Compose file of the project works as it is, in any number of worktrees.
- Removing needs only what the record holds.

**Non-Goals:**

- Understanding everything a Compose file can say. wtctl looks only at what makes two environments clash.

## Decisions

### 1. A second file on standard input

```
docker --host ENGINE compose -p PROJECT -f FILE -f - up --detach --wait --build --remove-orphans [SERVICE...]
```

`docker compose config --format json` with `--profile '*'` first says which services, networks and volumes the file
has, with every `include` resolved. It fails when the `env_file` of any service is missing, although `up` does not need
that of a service which it does not start. So `config --services` comes before it, and `config` then gets a second file
that takes the `env_file` away from each. From what it says, the adapter writes the second file for `up`:

| What the file has | What the second file says |
| --- | --- |
| A service with ports, or one that `ports` names | `ports: !override` with those of `ports`, on `127.0.0.1`, or `!reset null` |
| `container_name` | `!reset null` |
| `build` | `image: PROJECT-SERVICE`, the name that Compose would give it, without what Docker refuses in one |
| The same `image` in a service without `build` | The same name, because Compose would look for the other one in a registry |
| `tags` in `build` | `tags: !reset null` |
| A network or a volume that is not external | `name: !reset null`, so that Compose names it after the project |

The version has to be 2.26.0, because no earlier one lets a second file change what the first includes. The tags
`!override` and `!reset` are older. Nothing is written to the disk. The second file
holds no value of the first, so no secret either.

*Alternative:* changing the output of `config` and starting that. It holds every value filled in, and what Compose
prints and what it reads are not always the same. A mistake would then be ours.

*Alternative:* letting the project write `${DB_PORT}` in its Compose file. This is what wtctl is to make unnecessary, and
does not help with fixed names.

### 2. The name of the project

It is the name that the core gives, such as `wtctl_w8n3r6ty_k7m2x9qd_root_stack`. It has only characters that Compose
accepts. `-p` counts more than a `name` in the file and than `COMPOSE_PROJECT_NAME`.

### 3. The record

It holds the engine, the name of the project, the path of the file as the config has it, the services, the names and
container ports of `ports`, and the names in `environment` without their values. The ports of the host are generated
values, from the range for everything that is not named. The folder of the worktree is not in it.

### 4. The engine

`docker context inspect` gives the address that `docker` would use, from `DOCKER_HOST`, `DOCKER_CONTEXT` or the
context that was chosen. The record keeps the address, and every later call passes it with `--host`. Otherwise `cleanup`
in another shell would look on another engine, find nothing, and take that for removed.

An address with TLS also needs certificates, which are not recorded. That is an engine on another machine, which is out
of scope.

The address can be the socket of Podman. Docker Compose works with it as with Docker's, as far as the documentation of
both says. The check looks at what `docker compose version` prints, because `docker` can also be a script that calls
`podman-compose`. That one cannot remove a project without its file.

### 5. Values

Compose gets the environment of the shell, with the values of `environment` put over it. It reads `.env` itself. So a
value of `environment` counts more than one of the shell, and that more than one of `.env`.

wtctl does not hand over all variables of the namespace. Most projects have one that holds the port of the database, which
would depend on the resource that depends on it. Naming the values also tells the core which resource uses which value.

Every value of `environment` is a secret setting, also one of the shell or one that the config itself holds. Nobody can
tell which of them are secrets, and the vault is where such a value has to be stored. It also decides what another value
does: the core creates a resource from scratch when a plain setting changes, and hands the new value of a secret one to
`start`, so that the volumes stay. Adding or removing a name is still a changed setting.

Whatever Compose says on standard error can become the reason in a message. The adapter takes the values of
`environment` out of it first. This can also hide a harmless one, such as a version.

### 6. create, start and renew

All three run the same command, with `--progress quiet`, so that only what went wrong is on standard error. Compose
refuses `--remove-orphans` when the shell or `.env` has `COMPOSE_IGNORE_ORPHANS`, so the adapter sets that to `false`.

Compose compares each container with what the files say, starts what has stopped,
replaces what differs, and leaves the rest. `--build` does nothing for a service without `build`, and is quick when the
build is cached. Without it, a changed Dockerfile would not count.

`--wait` returns when all services run or are healthy. A service that does its work and ends makes it fail, unless
another service waits for it with `service_completed_successfully`. `services` can leave such a service out.

For a service without a health check, `--wait` only sees that it runs at one moment. One that fails and has
`restart: always` does so again and again. So after `up`, the adapter notes when each running container without a health
check was started, waits for two seconds, and fails when one of them does not run or was started anew. This makes
`attach` two seconds slower where a service has no health check. A service that takes longer to fail is still missed, so
`README.md` advises a health check.

When the definition of a volume changes, Compose asks whether to delete it. Its standard input has ended by then, so it
takes that for a no, and goes on with the volume as it is.

When the command fails, `docker compose ps --all --format json` says which services do not run or are not healthy. Those
that ended with an error or are unhealthy count first, because others only wait for them. The message names them and
`docker --host ENGINE compose -p PROJECT logs SERVICE`. The lines of the logs are not shown, because they can hold
secrets.

After `rotate`, the image of Postgres still has the old password, because it reads `POSTGRES_PASSWORD` only while its
volume is empty. wtctl cannot know which values are of that sort. The example uses a fixed password, which is safe
enough: the server belongs to one environment, and only this machine reaches it. Whoever wants a generated one runs
`detach` and `attach` after `rotate`. `README.md` says so.

`start` may not hide that the data is gone, and `up` would make empty volumes without a word. So before `up`, `start`
looks for containers and volumes with the label of the project, and fails when there are none. A volume cannot be deleted
while a container uses it, also a stopped one, so this finds what `down --volumes` leaves. After `docker compose down`,
the volumes are there, and `start` goes on. `start` compares the containers before and after `up` to say whether it
changed anything.

### 7. remove

```
docker --host ENGINE compose -p PROJECT down --volumes --remove-orphans
```

With `-p` and without `-f`, Compose finds everything by its labels and reads no file, not even one in the folder. This
matters: with a file, `--volumes` would also delete a volume to which that file gives a fixed name, such as that of the
developer. For the same reason, `COMPOSE_FILE` is taken out of the environment.

The adapter then removes the images with the label of the project. `--rmi local` would miss those that a later build has
replaced, which have no name any more. An image that somebody built on top of one has the label too, so of those with a
name, only the ones that start with that of the project count.

`down` succeeds when a volume is still in use, and only says so. So the adapter asks afterwards which volumes and
networks with the label of the project are left, and returns them as parts that have to stay.

### 8. What is checked

`check` looks for `docker compose`, its version and the engine. It does not look at the file, because that and the `.env`
beside it can be copied only later. `plan` reads the file with `config`, so when it is missing or has a mistake, this is
found before the resource is recorded. A new environment is then removed again.

### 9. The outputs

`ports.db` has two parts, which a reference could not name so far. The first part groups the ports, so a port can be
called `project` without being taken for `PROJECT`. The other kinds go on with one part.

### 10. Platforms

On macOS, Docker runs in a virtual machine and publishes ports on `127.0.0.1` of the Mac. The socket is somewhere else for
each product, which `docker context inspect` knows. Folders that a service mounts have to be shared with the virtual
machine, as for any Compose file. On Windows, the address is that of a named pipe, and nothing else would change.

### 11. Tests

- **In the plain run:** the settings, the schema, the outputs, the second file for a table of Compose files, and through
  the binary, a missing `docker`.
- **With `test-compose`:** one test for each scenario that needs an engine. They use small images, and services that need
  no build where they can. Each test removes what it made, also when it fails.
- The whole way is tested once: `attach` in two worktrees, data in one, a changed image, stopped containers, `rotate`
  and `detach`.

## Risks / Trade-offs

- [Somebody deletes one of several volumes by hand after `docker compose down`, and the next `attach` makes an empty
  one] → Accepted. A volume that the file got since looks the same.
- [A volume without a name stays behind when its service leaves the Compose file, or after `docker compose down` by hand]
  → Accepted. Compose does the same, and gives such a volume no label by which it could be found.
- [Changing a setting of the resource, such as adding a port or a name in `environment`, creates it from scratch, and
  its volumes are gone] → The rule is the same for every kind, and `attach` says so. A change in the Compose file or of
  a value in `environment` keeps them.
- [`wtctl exec docker compose up` uses the ports of the file, and `down --volumes` deletes a volume with a fixed name] →
  `README.md` and the skill name only `logs`, `ps` and `exec`.
- [Two environments still clash over a fixed subnet, a service in the network of the host, or a folder that is mounted
  with an absolute path] → `README.md` names these. The reason that Docker gives is in the message.
- [The first `attach` can take minutes while images are pulled, and prints nothing meanwhile] → Accepted for now.
- [An `.env` that wtctl writes is there only from the second `attach` on, or has the values of the main checkout at
  first] → What Compose needs of wtctl belongs in `environment`, which counts more.
- [A new version of a database cannot read the old volume] → The service does not start, and the message leads to its
  logs. `detach` and `attach` start with an empty one.
