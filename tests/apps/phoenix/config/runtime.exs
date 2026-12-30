import Config

config :shop, Shop.Repo, url: System.fetch_env!("DATABASE_URL")
config :shop, ShopWeb.Endpoint, http: [port: String.to_integer(System.fetch_env!("PORT"))]
