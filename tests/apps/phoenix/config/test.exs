import Config

config :shop, Shop.Repo, pool: Ecto.Adapters.SQL.Sandbox
config :shop, ShopWeb.Endpoint, server: false
config :logger, level: :warning
