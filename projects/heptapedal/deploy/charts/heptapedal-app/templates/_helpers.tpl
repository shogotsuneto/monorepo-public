{{- define "app.fullname" -}}
{{- default .Chart.Name .Values.fullnameOverride -}}
{{- end -}}

{{- define "app.labels" -}}
app.kubernetes.io/name: {{ .Chart.Name }}
app.kubernetes.io/instance: {{ .Release.Name }}
app.kubernetes.io/managed-by: {{ .Release.Service }}
app.kubernetes.io/part-of: heptapedal
{{- end -}}

{{- define "app.selectorLabels" -}}
app.kubernetes.io/name: {{ .Chart.Name }}
app.kubernetes.io/instance: {{ .Release.Name }}
{{- end -}}

{{- /*
The agent authorization server (issue #84), run from the same image when
`oauth.enabled`. Its own `app.kubernetes.io/name`, so the app's Service
selector (name + instance) never picks up its pods.
*/ -}}
{{- define "agentAuth.labels" -}}
app.kubernetes.io/name: heptapedal-agent-auth
app.kubernetes.io/instance: {{ .Release.Name }}
app.kubernetes.io/managed-by: {{ .Release.Service }}
app.kubernetes.io/part-of: heptapedal
{{- end -}}

{{- define "agentAuth.selectorLabels" -}}
app.kubernetes.io/name: heptapedal-agent-auth
app.kubernetes.io/instance: {{ .Release.Name }}
{{- end -}}

{{- /* The public issuer, required with OAuth on, without a trailing slash. */ -}}
{{- define "oauth.issuer" -}}
{{- required "oauth.issuer is required with oauth.enabled (agent-auth's public origin, e.g. https://agent-auth.heptapedal.com)" .Values.oauth.issuer | trimSuffix "/" -}}
{{- end -}}

{{- define "oauth.resource" -}}
{{- required "oauth.resource is required with oauth.enabled (hepta's public /mcp URL, e.g. https://heptapedal.com/mcp)" .Values.oauth.resource -}}
{{- end -}}

{{- /* hepta's consent page, on the resource's origin. */ -}}
{{- define "oauth.consentUrl" -}}
{{- $u := urlParse (include "oauth.resource" .) -}}
{{- printf "%s://%s/oauth/consent" $u.scheme $u.host -}}
{{- end -}}

{{- /*
The Next frontend (specs/021-heptapedal-web-deploy), when `web.enabled`. Its own
`app.kubernetes.io/name`, so the app's Service selector never picks up its pods.
*/ -}}
{{- define "web.labels" -}}
app.kubernetes.io/name: heptapedal-web
app.kubernetes.io/instance: {{ .Release.Name }}
app.kubernetes.io/managed-by: {{ .Release.Service }}
app.kubernetes.io/part-of: heptapedal
{{- end -}}

{{- define "web.selectorLabels" -}}
app.kubernetes.io/name: heptapedal-web
app.kubernetes.io/instance: {{ .Release.Name }}
{{- end -}}

{{- define "web.fullname" -}}
{{- include "app.fullname" . }}-web
{{- end -}}

{{- /* The frontend's host, required with the frontend on. */ -}}
{{- define "web.host" -}}
{{- required "web.host is required with web.enabled (the frontend's host name, e.g. web.heptapedal.com; locally web.localhost)" .Values.web.host -}}
{{- end -}}

