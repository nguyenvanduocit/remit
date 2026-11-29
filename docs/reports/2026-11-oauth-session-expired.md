# A login whose OAuth session expired (issue d7ec2042ed50ef1c, 2026-11-26 to 2026-11-29)

Server error: `agent health check failed: Failed to authenticate: OAuth session expired and could not be refreshed`,
logged by `chains::health` (`crates/chains/src/health.rs`, `probe_account`).

## What happened

- Account `a_f6ff8ece0fa8`, a login the owner signed in with Add account (`claude auth login` in
  `~/.remit/claude-accounts/a_f6ff8ece0fa8`, Keychain item `Claude Code-credentials-5089afa5`, created 2026-11-25 06:53:31Z).
- 2026-11-26 01:11:59Z: its last probe failure before this was a usage limit (`~/.remit/remit.log:139055`, "5-hour
  limit · resets 8:20am"). It reset at 01:20Z; no line for this account follows until 03:32, so its next probe answered.
- 01:45Z and 01:57Z: the Data volume was full (`No space left on device`, `remit.log:141435` and after).
- 03:31:05Z: the Keychain item was last written (its `mdat`, read with `security find-generic-password` without `-w`;
  the value was never read). Nothing in Remit's log at that moment.
- 03:31:55Z the server stopped for a deploy and started again at 03:32:05Z (`remit.log:150170-150241`).
- 03:32:07Z: first failure, `remit.log:150248`. It has failed every probe since, every 15 min: 248 lines by
  2026-11-29 12:47Z. The account was out of the pool all that time; nothing asked the owner to sign it in again.

## Why the login ended

Claude Code 2.1.332 says this text only for `OAuthRefreshDeadError` ("OAuth refresh token is no longer valid"), read
from its binary: it is thrown once Anthropic answered `invalid_grant` to the stored refresh token, and Claude Code then
clears the stored login (`refreshToken: ""`, `accessToken: ""`, `expiresAt: 0`) and logs
`tengu_oauth_refresh_token_marked_dead_invalid_grant`. A probe's transcript shows the turn ending with
`"error":"authentication_failed"` and that text
(`~/.remit/claude/projects/...remit-probe-dd8ecc826392/f22fecf3-...jsonl`). The write at 03:31:05Z fits that clear.

So Anthropic refused the refresh token. Why it was refused is not proven:

- **Most likely (MEDIUM):** a renewal while the disk was full. Each refresh rotates the refresh token; Claude Code that
  cannot save the new pair logs "Failed to save OAuth tokens" and keeps it only in memory, and the stored old token is
  already invalid. The disk was full at 01:45 and 01:57Z, inside the window. Claude Code writes no log Remit keeps, so
  no line shows the failed save.
- **Possible (LOW):** Anthropic revoked the session (the owner signed out of that account elsewhere, or a server-side
  reset). Nothing on this machine can show it.

## Hypotheses ruled out

- **Remit's live account move (ADR-0074) rotates the token.** Remit hands a session only the access token
  (`crates/claudecode/src/token.rs:1-3`, `crates/claudecode/src/conn.rs` `set_oauth_token`); the refresh token stays in
  the store only Claude Code renews. Nothing of Remit's sends a refresh token anywhere.
- **Two Claude Code processes on one config dir race on the refresh.** Claude Code renews under its refresh lock, and its
  dead-token clear only clears a store that still holds the refused token, so a process that lost the race does not
  undo the winner's save (read from the binary). Not ruled out with a test.
- **A year-long token expired by design (ADR-0129).** The account is a login, not a `claude setup-token` connection.
- **Remit misclassifies the failure.** `authentication_failed` is `FailureCategory::Access` (`crates/agent/src/failure.rs:23`):
  the breaker opened, cards moved to other accounts, and the Accounts page showed it Out with the reason.
- **No agent touched the login.** No transcript of 25-26 Nov runs `security`, `auth logout` or `auth login` on it.

## What was wrong in Remit, fixed here

1. **Nobody asked the owner to sign in again.** Only a sign-in can mend a refused refresh token, and only the owner can
   sign in (ADR-0087), yet nothing reached his inbox: the account sat Out for three days. Now Claude Code's
   `authentication_failed` is its own failure category, `SignedOut` (`crates/agent/src/failure.rs`,
   `crates/wire/src/runtime.rs`); `oauth_org_not_allowed`, `verification_required` and `cloud_credential_error` stay
   `Access`, since signing in again mends none of them. A probe that finds a login account `SignedOut` opens one item,
   "Sign <address> in again", with the reason and a Sign in option (`ask_sign_in_again`,
   `crates/chains/src/account_signin.rs`). It runs no sign-in by itself, so the probes that follow every 15 minutes add
   nothing. Sign in starts the sign-in in that item (`start_sign_in_again`, routed from `crates/orch/src/answer.rs`).
   A sign-in that ends unfinished (its 15-minute lifetime) leaves the same item open with Sign in back. Signing that
   address in replaces the dead account. The item closes when the account answers a probe or is removed
   (`close_sign_in_again`). The machine's own login and plugin accounts are not asked.
   Test: `orch::app signin_tests::a_login_whose_oauth_session_expired_has_one_item_to_sign_it_in_again`.
2. **A renewal that failed was dropped without a word.** `keep_fresh` (`crates/agent/src/claude.rs`), which keeps a moved
   session's token fresh, threw the error away and retried. It now says it once, as a note on the session, with the
   error and how long the session's token still holds, until a renewal succeeds.
3. **A server that stopped mid sign-in left its item stuck.** A sign-in runs in the process only (`Shared::signing`),
   its item in the store, so after a restart the item kept a dead link, refused the code and was never asked again,
   and the Accounts page kept Add account disabled. `repair_sign_ins` (`crates/chains/src/account_signin.rs`), run
   at start and by every probe that asks again, gives an item to sign in again its Sign in back and withdraws an Add
   account item, deciding which from the stored accounts in its own transaction (a store unread at start leaves only
   the default in use, and must not cost an account its login). Whether a sign-in runs is the server's to say: the
   page derives nothing from the link.

## Outside Remit

- Who can fix it: the owner (sign the account in again) and Anthropic (whether a session was revoked). Claude Code
  losing a rotated token when the disk is full is Claude Code's (Anthropic) to fix.
- The owner's step: open the "Sign ... in again" item (or Accounts → Add account) and sign in to that Claude account.
- The trigger: the Data volume keeps filling (6.6 GiB free on 2026-11-29, full on 20, 23, 25, 26 and 27 Nov). Chain
  worktrees and cargo targets on that volume fill it; see the disk-floor work (ADR-0140).

## Revisit when

- A card's turn that fails `SignedOut` takes the account out, but only the probe after its cooldown opens the item, up to
  15 minutes later. If that wait matters, ask from the turn's failure too.
- `signed_out` is an added value of the runtime contract (`RUNTIME_CONTRACT` unchanged, as for any additive change): a
  core older than this change cannot read it from a newer runtime. Both ship in the one binary today; a runtime that
  ships on its own needs the contract number bumped.
