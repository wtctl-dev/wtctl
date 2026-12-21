# vault Specification

## Purpose

How the server keeps secret values: the key they are encrypted with, what is
never shown of them, and what happens when the key is lost. Which values are
secret belongs to the capability that has them.

## Requirements

### Requirement: Secret values are encrypted
The server SHALL store a secret value only in encrypted form. Neither the value
nor a part of it SHALL be readable in the database or in the server's log.

#### Scenario: Somebody gets the database
- **WHEN** an environment has a secret value and the file `wtctl.db` is searched
  for it
- **THEN** it is not found

#### Scenario: Two equal values
- **WHEN** two secret values are the same text
- **THEN** their encrypted forms in the database differ

### Requirement: A value that was changed in the database
The server SHALL notice when the encrypted form of a value was changed or
damaged, and SHALL treat the value as one that it cannot decrypt.

#### Scenario: A byte is changed
- **WHEN** a byte of the encrypted form is changed in the database while the
  server is stopped, and `wtctl env` is run after its start
- **THEN** the command succeeds and prints a new value

### Requirement: The key
The server SHALL keep the key in the file `vault.key` in the state directory.
Only the owner SHALL be able to read or write it. The server SHALL read it when
it starts, and SHALL create it with a random key when there is none. The key
SHALL be safely on disk before a value is encrypted with it.

#### Scenario: The first start
- **WHEN** a server starts and the state directory holds no `vault.key`
- **THEN** the file is there, and only its owner can read or write it

#### Scenario: The server is started again
- **WHEN** an environment has a secret value and the server is stopped and
  started
- **THEN** `wtctl env` prints the same value as before

#### Scenario: Others could read the file
- **WHEN** `vault.key` can be read by other users and a server starts
- **THEN** only its owner can read it

### Requirement: A lost key
When a secret value cannot be decrypted, it SHALL count as missing. The server
SHALL start all the same, and SHALL NOT delete the value. A value that is made or
set in its place SHALL overwrite it, encrypted with the present key.

#### Scenario: The key file was deleted
- **WHEN** the server is stopped, `vault.key` is deleted, and the server is
  started
- **THEN** it starts with a new key
- **AND** ports, texts that are not secret and environments are as before

#### Scenario: The key comes back
- **WHEN** a server was started without the key, no command has needed the secret
  value since, and the server is started again with the old `vault.key`
- **THEN** `wtctl env` prints the value from before the key was lost

### Requirement: A key file that cannot be used
When `vault.key` is there but cannot be read, or does not hold a key, the server
SHALL fail to start with the error code `server_start_failed`, and SHALL leave the
file as it is. The message SHALL name the file. When it does not hold a key, the
message SHALL say that a new key is made once the file is deleted.

#### Scenario: Half a key
- **WHEN** `vault.key` holds only a part of a key and `wtctl server` is run
- **THEN** the command fails with the error code `server_start_failed`
- **AND** the message names the file, which is unchanged

#### Scenario: The file cannot be read
- **WHEN** the system does not let the server read `vault.key`, and
  `wtctl server` is run
- **THEN** the command fails with the error code `server_start_failed`
- **AND** the file is unchanged
