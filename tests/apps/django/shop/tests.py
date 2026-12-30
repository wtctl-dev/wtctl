import os
import time
from pathlib import Path

from django.test import TransactionTestCase

from .models import Note


class Notes(TransactionTestCase):
    """It commits, unlike `TestCase`, so that a suite on the same database would see it."""

    def test_nobody_else_uses_the_database(self):
        mine = os.environ.get("SUITE", "alone")
        Note.objects.all().delete()
        Note.objects.create(text=mine)
        if meeting := os.environ.get("MEETING"):
            meet(Path(meeting), mine)
        self.assertEqual([note.text for note in Note.objects.all()], [mine])


def meet(meeting, mine):
    """Waits until every other suite has come this far too."""
    (meeting / mine).touch()
    suites = int(os.environ["SUITES"])
    end = time.monotonic() + 60
    while len(list(meeting.iterdir())) < suites:
        assert time.monotonic() < end, "another suite did not come"
        time.sleep(0.05)
