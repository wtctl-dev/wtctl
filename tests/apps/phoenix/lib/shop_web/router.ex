defmodule ShopWeb.Router do
  use Phoenix.Router, helpers: false

  get "/notes", ShopWeb.NoteController, :index
  post "/notes", ShopWeb.NoteController, :create
end
