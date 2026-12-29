#!/bin/sh
exec uv run --no-sync manage.py migrate
