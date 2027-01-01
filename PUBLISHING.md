# Publishing

The site is <https://sunrise.lumarestic.com>. Cloudflare serves the files in `dist/`, and there is no server code.

Both ways need a clean `main` that matches GitHub. Both run every check first, try the new version at a private address, and only then make it live.

From this computer. It asks for the Cloudflare token and never saves it:

```bash
scripts/publish-local.sh
```

Through GitHub, with the token stored there:

```bash
scripts/publish-github.sh
```

**To undo a publish,** open Cloudflare → Workers & Pages → sunrise → Deployments, and roll back.

## Set up once

These steps are for the original site. To publish a copy of your own, use your own Cloudflare account, domain and repository. First change `homepage` in `Cargo.toml` to your address and `name` in `wrangler.jsonc` to your own. Then use your names in place of `sunrise` and `ejgottl/sunrise` below.

Never paste a token into a chat or a file.

1. **Tokens.** Make one for GitHub and one for this computer, so either can be revoked alone. Limit each to the one account, with only **Workers Scripts: Edit**.
2. **First publish.** Run `scripts/publish-local.sh --first`, because Cloudflare doesn't know the site yet.
3. **Domain.** Workers & Pages → sunrise → Settings → Domains & Routes → Add → Custom Domain → `sunrise.lumarestic.com`. Cloudflare makes the DNS record and the certificate.
4. **GitHub.** Store both values. Each command asks for its value without showing it:

   ```bash
   gh secret set CLOUDFLARE_API_TOKEN --repo ejgottl/sunrise
   ```

   ```bash
   gh secret set CLOUDFLARE_ACCOUNT_ID --repo ejgottl/sunrise
   ```

The address comes from `homepage` in `Cargo.toml`.
