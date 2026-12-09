# Security policy

## Reporting a vulnerability

Report it privately through GitHub's security advisories: on this repository, open **Security › Report a
vulnerability** (<https://github.com/oxyc/den-mcp/security/advisories/new>). Please do not open a public issue,
pull request or discussion for it.

Say which tool or route is affected, what an attacker gains, and how to reproduce it against a local server (see
the README's "Development"); do not test against anyone else's deployment. Den is maintained by one person, so
allow a few days for a first reply. Fixes land on `main` and ship in the next release; only the latest release is
supported.

## Threat model

den-mcp is reached through den-edge, which is the OAuth authorization server and asks a household member (or, for
search alone, a live guest) to consent. den-mcp checks each access token with den-edge's public key and holds no
library key: with `MCP_WRITE_KEY` it can only seal a request that a TV or Den Web later opens, checks and applies,
and it reads lists only as a device last published them, sealed to the connection. The README's "Authorization"
section lists what each scope allows.

## Scope

- **Tokens**: a token that verifies without den-edge's key, with another algorithm or type, after it expired, or
  for another audience.
- **Scopes**: a tool from `den:library.read` or `den:library.write` listed or answered for a token without that
  scope and its `dr` or `dw` claim, or a guest reaching them.
- **Grants and sealing**: one session's grant or read key opening another's data, a request den-edge or anyone
  else can read or forge, or a play reaching a TV the connection was not allowed to play on.
- **Logs**: a tool argument, key or token reaching a log line.
- **Spend**: making the open-facet provider path spend past the bounds its configuration sets.
- **Release images**: a published image that is not the one its tag's CI built and signed.

## Out of scope

- What a model does with answers it was correctly given.
- Prompt injection through public catalog data, unless it makes den-mcp do something its scopes forbid.
- Volumetric denial of service.
