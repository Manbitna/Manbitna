# Feature 062: Grafana Cloud dashboards, email contact point, routing policy, and alert rules.

locals {
  dashboard_files = fileset("${path.module}/dashboards", "*.json")
  dashboards = {
    for f in local.dashboard_files :
    trimsuffix(f, ".json") => replace(
      replace(
        file("${path.module}/dashboards/${f}"),
        "__PROM_UID__",
        var.prometheus_datasource_uid
      ),
      "__LOKI_UID__",
      var.loki_datasource_uid
    )
  }
}

resource "grafana_folder" "manbitna" {
  title = var.folder_title
  uid   = "manbitna-business"
}

resource "grafana_dashboard" "this" {
  for_each = local.dashboards

  folder      = grafana_folder.manbitna.uid
  config_json = each.value
  overwrite   = true
}

resource "grafana_contact_point" "owner_email" {
  name = "manbitna-owner-email"

  email {
    addresses               = [var.alert_email]
    single_email            = true
    disable_resolve_message = false
  }
}

resource "grafana_notification_policy" "this" {
  contact_point   = grafana_contact_point.owner_email.name
  group_by        = ["alertname", "school"]
  group_wait      = "2m"
  group_interval  = "15m"
  repeat_interval = "12h"

  policy {
    matcher {
      label = "alert_team"
      match = "="
      value = "manbitna"
    }
    contact_point = grafana_contact_point.owner_email.name
  }
}

resource "grafana_rule_group" "business_monitoring" {
  name             = "manbitna-business-alerts"
  folder_uid       = grafana_folder.manbitna.uid
  interval_seconds = 600

  # Every query is instant: a threshold needs one value per series, not a time series. The metrics are exported
  # once an hour and an instant query looks back 5 minutes, so those queries read the last value of 90 minutes.

  # 1. Free-tier runway >= 70% (Workers, Hyperdrive, Queues, Emails, Browser Run)
  rule {
    name      = "Free-tier runway above 70 percent"
    condition = "B"
    for       = "10m"

    data {
      ref_id = "A"
      relative_time_range {
        from = 3600
        to   = 0
      }
      datasource_uid = var.prometheus_datasource_uid
      model = jsonencode({
        expr    = <<-EOT
          max(
            (last_over_time(manbitna_usage_daily_latest{dimension="worker_requests"}[90m]) / 100000) or
            (last_over_time(manbitna_usage_daily_latest{dimension="hyperdrive_queries"}[90m]) / 100000) or
            (last_over_time(manbitna_usage_daily_latest{dimension="queue_ops"}[90m]) / 10000) or
            (last_over_time(manbitna_usage_daily_latest{dimension="emails_sent"}[90m]) / ${var.email_daily_limit}) or
            (last_over_time(manbitna_usage_daily_latest{dimension="browser_ms"}[90m]) / 600000)
          )
        EOT
        instant = true
        refId   = "A"
      })
    }

    data {
      ref_id = "B"
      relative_time_range {
        from = 600
        to   = 0
      }
      datasource_uid = "__expr__"
      model = jsonencode({
        type       = "threshold"
        expression = "A"
        conditions = [{ evaluator = { params = [0.7], type = "gt" } }]
        refId      = "B"
      })
    }

    no_data_state  = "OK"
    exec_err_state = "Alerting"
    labels         = { alert_team = "manbitna", severity = "warning" }
    annotations = {
      summary     = "Manbitna free-tier usage reached 70% or higher"
      description = "Check Reliability & Capacity dashboard in Grafana Cloud."
    }
  }

  # 2. Quota turn-aways (emails skipped or PDFs refused)
  rule {
    name      = "Quota refusal detected (email skipped or PDF refused)"
    condition = "B"
    for       = "0s"

    data {
      ref_id = "A"
      relative_time_range {
        from = 3600
        to   = 0
      }
      datasource_uid = var.prometheus_datasource_uid
      model = jsonencode({
        expr    = "sum(last_over_time(manbitna_usage_daily_latest{dimension=~\"emails_skipped|pdf_refused\"}[90m]))"
        instant = true
        refId   = "A"
      })
    }

    data {
      ref_id = "B"
      relative_time_range {
        from = 600
        to   = 0
      }
      datasource_uid = "__expr__"
      model = jsonencode({
        type       = "threshold"
        expression = "A"
        conditions = [{ evaluator = { params = [0], type = "gt" } }]
        refId      = "B"
      })
    }

    no_data_state  = "OK"
    exec_err_state = "Alerting"
    labels         = { alert_team = "manbitna", severity = "critical" }
    annotations = {
      summary     = "Manbitna skipped emails or refused PDF renders due to quota"
      description = "A school user was turned away or a notification email was dropped."
    }
  }

  # 3. Stuck attendance outbox rows
  rule {
    name      = "Attendance outbox stuck rows"
    condition = "B"
    for       = "20m"

    data {
      ref_id = "A"
      relative_time_range {
        from = 3600
        to   = 0
      }
      datasource_uid = var.prometheus_datasource_uid
      model = jsonencode({
        expr    = "last_over_time(manbitna_outbox_stuck[90m])"
        instant = true
        refId   = "A"
      })
    }

    data {
      ref_id = "B"
      relative_time_range {
        from = 600
        to   = 0
      }
      datasource_uid = "__expr__"
      model = jsonencode({
        type       = "threshold"
        expression = "A"
        conditions = [{ evaluator = { params = [0], type = "gt" } }]
        refId      = "B"
      })
    }

    no_data_state  = "OK"
    exec_err_state = "Alerting"
    labels         = { alert_team = "manbitna", severity = "critical" }
    annotations = {
      summary     = "Attendance outbox has stuck rows after 6 retries"
      description = "Inspect failed delivery jobs in Grafana Loki (ev=job)."
    }
  }

  # 4. Urgent guardian presence request overdue without escalation
  rule {
    name      = "Urgent presence request overdue"
    condition = "B"
    for       = "0s"

    data {
      ref_id = "A"
      relative_time_range {
        from = 3600
        to   = 0
      }
      datasource_uid = var.prometheus_datasource_uid
      model = jsonencode({
        expr    = "last_over_time(manbitna_presence_urgent_overdue[90m])"
        instant = true
        refId   = "A"
      })
    }

    data {
      ref_id = "B"
      relative_time_range {
        from = 600
        to   = 0
      }
      datasource_uid = "__expr__"
      model = jsonencode({
        type       = "threshold"
        expression = "A"
        conditions = [{ evaluator = { params = [0], type = "gt" } }]
        refId      = "B"
      })
    }

    no_data_state  = "OK"
    exec_err_state = "Alerting"
    labels         = { alert_team = "manbitna", severity = "critical" }
    annotations = {
      summary     = "Urgent guardian presence request overdue past escalation deadline"
      description = "Verify presence.escalate_backstop cron job health in Loki."
    }
  }

  # 5. Active school midday register heartbeat
  rule {
    name      = "Scheduled school day with zero submitted registers"
    condition = "B"
    for       = "3h"

    data {
      ref_id = "A"
      relative_time_range {
        from = 3600
        to   = 0
      }
      datasource_uid = var.prometheus_datasource_uid
      model = jsonencode({
        expr    = "(last_over_time(manbitna_sessions_today_scheduled[90m]) > 0) unless on(school) (last_over_time(manbitna_registers_today_submitted[90m]) > 0)"
        instant = true
        refId   = "A"
      })
    }

    data {
      ref_id = "B"
      relative_time_range {
        from = 600
        to   = 0
      }
      datasource_uid = "__expr__"
      model = jsonencode({
        type       = "threshold"
        expression = "A"
        conditions = [{ evaluator = { params = [0], type = "gt" } }]
        refId      = "B"
      })
    }

    no_data_state  = "OK"
    exec_err_state = "Alerting"
    labels         = { alert_team = "manbitna", severity = "warning" }
    annotations = {
      summary     = "Active school has scheduled sessions today but zero submitted registers"
      description = "Check School-Day Operations dashboard for possible register or sync blockers."
    }
  }

  # 6. Missing metrics snapshot export (> 2 hours)
  rule {
    name      = "Business metrics snapshot export missing"
    condition = "B"
    for       = "10m"

    data {
      ref_id = "A"
      relative_time_range {
        from = 7200
        to   = 0
      }
      datasource_uid = var.prometheus_datasource_uid
      model = jsonencode({
        expr    = "absent_over_time(manbitna_schools_by_status[2h])"
        instant = true
        refId   = "A"
      })
    }

    data {
      ref_id = "B"
      relative_time_range {
        from = 600
        to   = 0
      }
      datasource_uid = "__expr__"
      model = jsonencode({
        type       = "threshold"
        expression = "A"
        conditions = [{ evaluator = { params = [0], type = "gt" } }]
        refId      = "B"
      })
    }

    no_data_state  = "Alerting"
    exec_err_state = "Alerting"
    labels         = { alert_team = "manbitna", severity = "warning" }
    annotations = {
      summary     = "No Manbitna business metrics received in the last 2 hours"
      description = "Check business_metrics.hourly job logs in Loki and OTLP credentials."
    }
  }

  # 7. Production 5xx spike from Loki request summaries
  rule {
    name      = "Production 5xx error spike"
    condition = "B"
    for       = "10m"

    data {
      ref_id = "A"
      relative_time_range {
        from = 900
        to   = 0
      }
      datasource_uid = var.loki_datasource_uid
      model = jsonencode({
        expr      = "sum(count_over_time({service_name=~\"manbitna-production|manbitna\"} | json | ev=\"request\" | status >= 500 [15m]))"
        queryType = "instant"
        refId     = "A"
      })
    }

    data {
      ref_id = "B"
      relative_time_range {
        from = 600
        to   = 0
      }
      datasource_uid = "__expr__"
      model = jsonencode({
        type       = "threshold"
        expression = "A"
        conditions = [{ evaluator = { params = [10], type = "gt" } }]
        refId      = "B"
      })
    }

    no_data_state  = "OK"
    exec_err_state = "OK"
    labels         = { alert_team = "manbitna", severity = "critical" }
    annotations = {
      summary     = "Production recorded more than 10 HTTP 5xx responses in 15 minutes"
      description = "Open Reliability & Capacity dashboard and inspect ev=request status>=500 in Loki."
    }
  }
}

resource "grafana_rule_group" "push_monitoring" {
  name             = "manbitna-push-alerts"
  folder_uid       = grafana_folder.manbitna.uid
  interval_seconds = 300

  # 1. Push provider auth/config refusal spike
  rule {
    name      = "Push provider auth or config failure"
    condition = "B"
    for       = "0s"

    data {
      ref_id = "A"
      relative_time_range {
        from = 300
        to   = 0
      }
      datasource_uid = var.loki_datasource_uid
      model = jsonencode({
        expr      = "sum(count_over_time({service_name=~\"manbitna-production|manbitna\"} | json | ev=\"send\" | channel=~\"fcm|apns|web_push\" | class=\"provider_refused\" [5m]))"
        queryType = "instant"
        refId     = "A"
      })
    }

    data {
      ref_id = "B"
      relative_time_range {
        from = 300
        to   = 0
      }
      datasource_uid = "__expr__"
      model = jsonencode({
        type       = "threshold"
        expression = "A"
        conditions = [{ evaluator = { params = [5], type = "gt" } }]
        refId      = "B"
      })
    }

    no_data_state  = "OK"
    exec_err_state = "OK"
    labels         = { alert_team = "manbitna", severity = "critical" }
    annotations = {
      summary     = "More than 5 push sends failed with provider_refused in 5 minutes"
      description = "Check APNs .p8 key, FCM service account, or VAPID credentials on the Push Notifications dashboard."
    }
  }

  # 2. Urgent presence request push lag above 2 minutes
  rule {
    name      = "Urgent presence push delivery lag above 2 minutes"
    condition = "B"
    for       = "0s"

    data {
      ref_id = "A"
      relative_time_range {
        from = 300
        to   = 0
      }
      datasource_uid = var.loki_datasource_uid
      model = jsonencode({
        expr      = "max_over_time({service_name=~\"manbitna-production|manbitna\"} | json | ev=\"send\" | category=\"urgent_presence_requests\" | unwrap lag_ms [5m])"
        queryType = "instant"
        refId     = "A"
      })
    }

    data {
      ref_id = "B"
      relative_time_range {
        from = 300
        to   = 0
      }
      datasource_uid = "__expr__"
      model = jsonencode({
        type       = "threshold"
        expression = "A"
        conditions = [{ evaluator = { params = [120000], type = "gt" } }]
        refId      = "B"
      })
    }

    no_data_state  = "OK"
    exec_err_state = "OK"
    labels         = { alert_team = "manbitna", severity = "critical" }
    annotations = {
      summary     = "An urgent presence request push waited more than 2 minutes from due_at to send"
      description = "Inspect queue consumer health and outbox_sweep logs on the Push Notifications dashboard."
    }
  }

  # 3. Broken push deeplinks after deploy
  rule {
    name      = "Broken push deeplinks detected"
    condition = "B"
    for       = "0s"

    data {
      ref_id = "A"
      relative_time_range {
        from = 900
        to   = 0
      }
      datasource_uid = var.loki_datasource_uid
      model = jsonencode({
        expr      = "sum(count_over_time({service_name=~\"manbitna-production|manbitna\"} | json | ev=\"push_open\" | resolve_outcome!=\"ok\" [15m]))"
        queryType = "instant"
        refId     = "A"
      })
    }

    data {
      ref_id = "B"
      relative_time_range {
        from = 300
        to   = 0
      }
      datasource_uid = "__expr__"
      model = jsonencode({
        type       = "threshold"
        expression = "A"
        conditions = [{ evaluator = { params = [3], type = "gt" } }]
        refId      = "B"
      })
    }

    no_data_state  = "OK"
    exec_err_state = "OK"
    labels         = { alert_team = "manbitna", severity = "warning" }
    annotations = {
      summary     = "More than 3 push taps failed to resolve in 15 minutes"
      description = "Inspect ev=push_open resolve_outcome!=ok in Loki for broken locators or routing regressions."
    }
  }

  # 4. Push dispatches stuck in queue (>5m overdue)
  rule {
    name      = "Push dispatches stuck in queue"
    condition = "B"
    for       = "15m"

    data {
      ref_id = "A"
      relative_time_range {
        from = 3600
        to   = 0
      }
      datasource_uid = var.prometheus_datasource_uid
      model = jsonencode({
        expr    = "sum(last_over_time(manbitna_push_stuck[90m]))"
        instant = true
        refId   = "A"
      })
    }

    data {
      ref_id = "B"
      relative_time_range {
        from = 300
        to   = 0
      }
      datasource_uid = "__expr__"
      model = jsonencode({
        type       = "threshold"
        expression = "A"
        conditions = [{ evaluator = { params = [0], type = "gt" } }]
        refId      = "B"
      })
    }

    no_data_state  = "OK"
    exec_err_state = "Alerting"
    labels         = { alert_team = "manbitna", severity = "critical" }
    annotations = {
      summary     = "Push dispatches remained pending or leased more than 5 minutes past due_at"
      description = "Check EVENTS_QUEUE consumer and outbox_sweep logs."
    }
  }

  # 5. Push expired token spike
  rule {
    name      = "Push expired token spike"
    condition = "B"
    for       = "0s"

    data {
      ref_id = "A"
      relative_time_range {
        from = 3600
        to   = 0
      }
      datasource_uid = var.loki_datasource_uid
      model = jsonencode({
        expr      = "sum(count_over_time({service_name=~\"manbitna-production|manbitna\"} | json | ev=\"send\" | channel=~\"fcm|apns|web_push\" | class=\"destination_expired\" [1h]))"
        queryType = "instant"
        refId     = "A"
      })
    }

    data {
      ref_id = "B"
      relative_time_range {
        from = 300
        to   = 0
      }
      datasource_uid = "__expr__"
      model = jsonencode({
        type       = "threshold"
        expression = "A"
        conditions = [{ evaluator = { params = [20], type = "gt" } }]
        refId      = "B"
      })
    }

    no_data_state  = "OK"
    exec_err_state = "OK"
    labels         = { alert_team = "manbitna", severity = "warning" }
    annotations = {
      summary     = "More than 20 push tokens reported destination_expired in 1 hour"
      description = "Verify APNs sandbox vs production environment or Android FCM token registration."
    }
  }
}
