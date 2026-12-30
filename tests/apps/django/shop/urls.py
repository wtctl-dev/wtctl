from django.http import HttpResponse
from django.urls import path

from .models import Note


def notes(request):
    if request.method == "POST":
        Note.objects.create(text=request.body.decode())
    lines = [f"{note.text}\n" for note in Note.objects.order_by("id")]
    return HttpResponse("".join(lines), content_type="text/plain")


urlpatterns = [path("notes", notes)]
