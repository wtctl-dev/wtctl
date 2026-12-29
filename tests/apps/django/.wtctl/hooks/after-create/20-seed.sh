#!/bin/sh
exec uv run --no-sync manage.py shell --command \
  "from shop.models import Note; Note.objects.get_or_create(text='seeded')"
