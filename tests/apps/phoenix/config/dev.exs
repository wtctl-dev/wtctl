import Config

config :shop, ShopWeb.Endpoint,
  http: [ip: {127, 0, 0, 1}],
  code_reloader: true,
  debug_errors: true
