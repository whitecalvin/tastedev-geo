# ADR 0594: Threshold alerts in the admin console

## Context

The monitor screen and the per-layer statistics (ADR 0593) only help when someone is looking at
them. Operators asked to be told when a server starts failing, slows down, fills its tile cache or
stops answering. The admin console already holds every server connection, together with the secrets
needed to read them. Evaluating alerts there means the TASTEGEO server needs no outbound HTTP or
persistent rule store, and alerts also work for GeoServer connections, where `diskquota` and
reachability are available.

We were told earlier not to contact connections the operator has not chosen. A background loop
that read every connection would break that rule.

## Decision

- **Rules.** Each rule names one connection, a kind and a threshold. There are four kinds:

  | Kind | Fires when | Threshold range |
  | --- | --- | --- |
  | `server_errors` | 5xx share between two reads is at or above the threshold | 0.1–100 % |
  | `slow_response` | average response time between two reads is at or above the threshold | 1–600 000 ms |
  | `cache_disk` | tile cache occupancy (from `/metrics`) relative to the `diskquota` limit is at or above the threshold | 1–100 % |
  | `unreachable` | no HTTP answer at all for at least the threshold | 1–1 440 minutes |

  Error rate and response time are only judged when at least 20 requests happened between reads. A
  counter that went down (the server restarted) skips that interval. A rule that cannot produce a
  value neither fires nor resolves.
- **Settings file.** Rules and one webhook URL are saved in `alerts.json`, written atomically and
  with mode 0600. The file sits next to the credentials file, or at `TASTEGEO_ADMIN_ALERTS_FILE`;
  without either it is kept in memory only. At most 50 rules are allowed. The webhook must be
  `http(s)` and must not contain user info.
- **Evaluation.** `instrumentation.ts` starts `startAlertMonitor` once per admin process. Setting
  `TASTEGEO_ADMIN_ALERTS=off` disables it. Every 60 seconds the loop reads only the connections
  that have an enabled rule, and only with GET requests: `/metrics`, plus `/gwc/rest/diskquota.json`
  when a disk rule exists. Runs never overlap. Firing alerts and the last 100 events (fired,
  resolved and webhook tests) are kept in memory.
- **Webhook.** When an alert changes state, the console POSTs JSON to the webhook. The JSON carries
  a human `text` (shown as-is by Slack and Teams) and the fields `source`, `state`, `rule`,
  `server`, `value` and `at`. Requests time out after 5 seconds and redirects are not followed.
  Delivery errors are recorded in the event.
- **Access.**
  - `GET /api/alerts` is open to every signed-in role. It returns the webhook URL only to admins.
  - `PUT /api/alerts` and `POST /api/alerts/test` are admin-only and audited.
  - Audit redaction now also hides keys containing `webhook`, because webhook URLs often carry
    tokens.
- **Screens.** A new **Alerts** screen in the app menu shows the active alerts, the rule editor and
  the history. The dashboard shows a banner while any alert is firing.

## Consequences

Operators get notified without watching the screens, and only the connections they chose to watch
are polled. Alert state lives in one admin process: after a restart, firing alerts are found again
on the next reads, but the history is empty. Several admin replicas would each send their own
webhooks. Webhook text is written in the console's source language (Korean).
