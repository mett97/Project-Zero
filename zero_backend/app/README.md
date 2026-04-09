# Zero Chat Shopify app shell

Questo repository usa il backend Rust come unico processo web dell'app Shopify.

- `shopify.web.toml` punta agli script in `scripts/`
- le pagine embedded admin sono servite da `apps/backend-api-rust`
- le extension Shopify sono in `extensions/`

La directory `app/` resta solo come punto di riferimento per chi si aspetta la
struttura tipica dei progetti creati con Shopify CLI.
