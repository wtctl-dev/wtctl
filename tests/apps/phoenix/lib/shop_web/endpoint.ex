defmodule ShopWeb.Endpoint do
  use Phoenix.Endpoint, otp_app: :shop

  if code_reloading? do
    plug Phoenix.CodeReloader
    plug Phoenix.Ecto.CheckRepoStatus, otp_app: :shop
  end

  plug ShopWeb.Router
end
