import Config

config :shop, ecto_repos: [Shop.Repo]

config :shop, ShopWeb.Endpoint,
  adapter: Bandit.PhoenixAdapter,
  # No secret, because this app only runs in a test.
  secret_key_base: String.duplicate("a", 64)

config :phoenix, :json_library, JSON

import_config "#{config_env()}.exs"
