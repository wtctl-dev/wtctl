defmodule ShopWeb.NoteController do
  use Phoenix.Controller, formats: []

  import Ecto.Query

  alias Shop.{Note, Repo}

  def index(conn, _params) do
    notes = Repo.all(from note in Note, order_by: note.id, select: note.text)
    text(conn, Enum.map(notes, &[&1, "\n"]))
  end

  def create(conn, params) do
    {:ok, body, conn} = Plug.Conn.read_body(conn)
    Repo.insert!(%Note{text: body})
    index(conn, params)
  end
end
