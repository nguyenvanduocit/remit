# 0149. The local owner imports Claude setup tokens in one batch

Status: accepted. Extends ADR-0129.

The owner has a seats export with several Claude subscriptions. Importing each
subscription through a separate Inbox item makes it hard to bring the pool up
as a unit. Direct SQLite edits would bypass credential sealing and account
loading.

Use `POST /auth/claude-seats/import` on the local Remit HTTP listener. Send the
export JSON and authenticate with `Authorization: Bearer <owner-key>`. The
route accepts direct loopback connections addressing localhost and rejects
browser-origin requests. An agent tool never receives the export. A local
administrative program should read the file and credential directly, keeping both
out of invocation arguments, logs and chat.

The export's `seats` array identifies each subscription by `seatId`. The
importer uses `claudeAiOauth.accessToken` from enabled, unexpired `setup-token`
seats. Other seats, including refresh-token logins, are skipped. The response
reports only `imported`, `existing` and `skipped`. A stable connection name is
derived from each seat ID. A retry preserves any credential already stored in
that connection. Explicit credential rotation remains an Inbox operation.

The owner gate and the source credential writer protect the import. The
transaction uses the existing sealed credential representation. Once it commits,
Remit brings the connections into the normal provider probe and scheduling flow.

## Revisit when

If import must work remotely, add a purpose-bound owner authorization designed
for that transport and review its lifetime, revocation and audit requirements.
