from django.db import models


class Note(models.Model):
    text = models.TextField(unique=True)

    class Meta:
        # The app in Express has the same table, so that the two would clash in one database.
        db_table = "Note"
