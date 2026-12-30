#!/bin/sh
set -eu
# Without it, Prisma looks for a new version, and keeps a file for each worktree in the home folder.
export CHECKPOINT_DISABLE=1
npx prisma generate
npx prisma migrate deploy
wtctl exec --namespace web --variant test npx prisma migrate deploy
