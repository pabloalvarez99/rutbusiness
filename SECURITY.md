# Security

RutBusiness is a prototype. Only the `main` branch receives fixes.

Report vulnerabilities through [GitHub private reporting](https://github.com/pabloalvarez99/rutbusiness/security/advisories/new). Do not open a public issue for them. Include the affected path, the steps to reproduce and the impact you observed. Do not send real customer data, certificates or keys.

## Deployment notes

- The API refuses to start with an empty or published session secret. Set `PHARMA__JWT__SECRET` to a random value of at least 32 bytes.
- The first account is created without authentication while the database has no users. Create it before exposing the server. The provided Caddy configuration closes that route to the internet.
- Public catalog, order intake, webhooks and remote backups are off by default.
