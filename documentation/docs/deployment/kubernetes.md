# Kubernetes Deployment

Deploy LLMTrace on Kubernetes for scalable, production-grade deployments.

## Quick Start

### Helm

```bash
# Add repository
helm repo add llmtrace https://charts.llmtrace.io
helm repo update

# Install
helm install llmtrace llmtrace/llmtrace \
  --namespace llmtrace \
  --create-namespace
```

### Kubectl

```bash
kubectl apply -f https://raw.githubusercontent.com/llmtrace/llmtrace/main/deploy/kubernetes/all-in-one.yaml
```

## Helm Chart

### Values

```yaml
# values.yaml
replicaCount: 3

image:
  repository: ghcr.io/llmtrace/llmtrace
  tag: latest
  pullPolicy: IfNotPresent

service:
  type: ClusterIP
  httpPort: 8080
  apiPort: 9001

ingress:
  enabled: true
  className: nginx
  hosts:
    - host: llmtrace.example.com
      paths:
        - path: /
          pathType: Prefix
  tls:
    - secretName: llmtrace-tls
      hosts:
        - llmtrace.example.com

storage:
  type: clickhouse
  clickhouse:
    host: clickhouse
    port: 9000
    database: llmtrace
    username: llmtrace
    passwordSecretRef:
      name: llmtrace-secrets
      key: clickhouse-password

auth:
  enabled: true
  secretRef:
    name: llmtrace-secrets
    key: auth-secret

resources:
  requests:
    cpu: 500m
    memory: 512Mi
  limits:
    cpu: 2000m
    memory: 2Gi

autoscaling:
  enabled: true
  minReplicas: 2
  maxReplicas: 10
  targetCPUUtilizationPercentage: 70

persistence:
  enabled: true
  storageClass: standard
  size: 10Gi
```

### Install

```bash
helm install llmtrace llmtrace/llmtrace \
  --namespace llmtrace \
  --create-namespace \
  -f values.yaml
```

## Manual Manifests

### Namespace

```yaml
# namespace.yaml
apiVersion: v1
kind: Namespace
metadata:
  name: llmtrace
  labels:
    name: llmtrace
```

### ConfigMap

```yaml
# configmap.yaml
apiVersion: v1
kind: ConfigMap
metadata:
  name: llmtrace-config
  namespace: llmtrace
data:
  config.toml: |
    [server]
    host = "0.0.0.0"
    port = 9001
    ui_port = 8080

    [storage]
    type = "clickhouse"
    url = "clickhouse://clickhouse:9000/llmtrace"

    [auth]
    enabled = true

    [rate_limit]
    enabled = true
    requests_per_second = 100
```

### Secrets

```yaml
# secrets.yaml
apiVersion: v1
kind: Secret
metadata:
  name: llmtrace-secrets
  namespace: llmtrace
type: Opaque
stringData:
  auth-secret: "your-jwt-secret"
  clickhouse-password: "clickhouse-password"
```

### Deployment

```yaml
# deployment.yaml
apiVersion: apps/v1
kind: Deployment
metadata:
  name: llmtrace
  namespace: llmtrace
spec:
  replicas: 3
  selector:
    matchLabels:
      app: llmtrace
  template:
    metadata:
      labels:
        app: llmtrace
    spec:
      containers:
        - name: llmtrace
          image: ghcr.io/llmtrace/llmtrace:latest
          args: ["cloud", "--config", "/etc/llmtrace/config.toml"]
          ports:
            - containerPort: 8080
              name: http
            - containerPort: 9001
              name: api
          env:
            - name: LLMTRACE_AUTH_SECRET
              valueFrom:
                secretKeyRef:
                  name: llmtrace-secrets
                  key: auth-secret
            - name: LLMTRACE_CLICKHOUSE_PASSWORD
              valueFrom:
                secretKeyRef:
                  name: llmtrace-secrets
                  key: clickhouse-password
          volumeMounts:
            - name: config
              mountPath: /etc/llmtrace
          resources:
            requests:
              cpu: 500m
              memory: 512Mi
            limits:
              cpu: 2000m
              memory: 2Gi
          livenessProbe:
            httpGet:
              path: /health
              port: http
            initialDelaySeconds: 10
            periodSeconds: 30
          readinessProbe:
            httpGet:
              path: /ready
              port: http
            initialDelaySeconds: 5
            periodSeconds: 10
      volumes:
        - name: config
          configMap:
            name: llmtrace-config
```

### Service

```yaml
# service.yaml
apiVersion: v1
kind: Service
metadata:
  name: llmtrace
  namespace: llmtrace
spec:
  selector:
    app: llmtrace
  ports:
    - name: http
      port: 8080
      targetPort: http
    - name: api
      port: 9001
      targetPort: api
  type: ClusterIP
```

### Ingress

```yaml
# ingress.yaml
apiVersion: networking.k8s.io/v1
kind: Ingress
metadata:
  name: llmtrace
  namespace: llmtrace
  annotations:
    kubernetes.io/ingress.class: nginx
    cert-manager.io/cluster-issuer: letsencrypt-prod
spec:
  tls:
    - hosts:
        - llmtrace.example.com
      secretName: llmtrace-tls
  rules:
    - host: llmtrace.example.com
      http:
        paths:
          - path: /
            pathType: Prefix
            backend:
              service:
                name: llmtrace
                port:
                  name: http
```

### HorizontalPodAutoscaler

```yaml
# hpa.yaml
apiVersion: autoscaling/v2
kind: HorizontalPodAutoscaler
metadata:
  name: llmtrace
  namespace: llmtrace
spec:
  scaleTargetRef:
    apiVersion: apps/v1
    kind: Deployment
    name: llmtrace
  minReplicas: 2
  maxReplicas: 10
  metrics:
    - type: Resource
      resource:
        name: cpu
        target:
          type: Utilization
          averageUtilization: 70
    - type: Resource
      resource:
        name: memory
        target:
          type: Utilization
          averageUtilization: 80
```

### PodDisruptionBudget

```yaml
# pdb.yaml
apiVersion: policy/v1
kind: PodDisruptionBudget
metadata:
  name: llmtrace
  namespace: llmtrace
spec:
  minAvailable: 1
  selector:
    matchLabels:
      app: llmtrace
```

## ClickHouse Operator

### Install Operator

```bash
kubectl apply -f https://raw.githubusercontent.com/Altinity/clickhouse-operator/master/deploy/operator/clickhouse-operator-install-bundle.yaml
```

### ClickHouse Cluster

```yaml
# clickhouse.yaml
apiVersion: clickhouse.altinity.com/v1
kind: ClickHouseInstallation
metadata:
  name: llmtrace-clickhouse
  namespace: llmtrace
spec:
  configuration:
    clusters:
      - name: llmtrace
        layout:
          shardsCount: 2
          replicasCount: 2
    users:
      llmtrace/password_sha256_hex: "..."
      llmtrace/networks/ip: "::/0"
  defaults:
    templates:
      podTemplate: clickhouse-pod
      volumeClaimTemplate: storage
  templates:
    podTemplates:
      - name: clickhouse-pod
        spec:
          containers:
            - name: clickhouse
              resources:
                requests:
                  cpu: "1"
                  memory: 2Gi
                limits:
                  cpu: "4"
                  memory: 8Gi
    volumeClaimTemplates:
      - name: storage
        spec:
          accessModes:
            - ReadWriteOnce
          resources:
            requests:
              storage: 100Gi
          storageClassName: standard
```

## Network Policies

```yaml
# network-policy.yaml
apiVersion: networking.k8s.io/v1
kind: NetworkPolicy
metadata:
  name: llmtrace
  namespace: llmtrace
spec:
  podSelector:
    matchLabels:
      app: llmtrace
  policyTypes:
    - Ingress
    - Egress
  ingress:
    - from:
        - namespaceSelector:
            matchLabels:
              name: ingress-nginx
      ports:
        - port: 8080
    - from:
        - namespaceSelector:
            matchLabels:
              name: application
      ports:
        - port: 9001
  egress:
    - to:
        - podSelector:
            matchLabels:
              app: clickhouse
      ports:
        - port: 9000
```

## ServiceMonitor (Prometheus)

```yaml
# servicemonitor.yaml
apiVersion: monitoring.coreos.com/v1
kind: ServiceMonitor
metadata:
  name: llmtrace
  namespace: llmtrace
  labels:
    release: prometheus
spec:
  selector:
    matchLabels:
      app: llmtrace
  endpoints:
    - port: http
      path: /metrics
      interval: 30s
```

## Backup with Velero

```yaml
# backup.yaml
apiVersion: velero.io/v1
kind: Schedule
metadata:
  name: llmtrace-backup
  namespace: velero
spec:
  schedule: "0 2 * * *"
  template:
    includedNamespaces:
      - llmtrace
    storageLocation: default
    ttl: 720h
```

## Multi-Cluster

### Primary Cluster

```yaml
# primary.yaml
apiVersion: apps/v1
kind: Deployment
metadata:
  name: llmtrace
spec:
  template:
    spec:
      containers:
        - name: llmtrace
          env:
            - name: LLMTRACE_CLUSTER_ROLE
              value: primary
            - name: LLMTRACE_CLUSTER_PEERS
              value: "llmtrace-secondary.cluster-b.svc.cluster.local:9002"
```

### Secondary Cluster

```yaml
# secondary.yaml
apiVersion: apps/v1
kind: Deployment
metadata:
  name: llmtrace
spec:
  template:
    spec:
      containers:
        - name: llmtrace
          env:
            - name: LLMTRACE_CLUSTER_ROLE
              value: secondary
            - name: LLMTRACE_CLUSTER_PRIMARY
              value: "llmtrace-primary.cluster-a.svc.cluster.local:9002"
```

## Troubleshooting

### View Logs

```bash
kubectl logs -f deployment/llmtrace -n llmtrace
```

### Shell Access

```bash
kubectl exec -it deployment/llmtrace -n llmtrace -- /bin/sh
```

### Check Events

```bash
kubectl get events -n llmtrace --sort-by='.lastTimestamp'
```

### Debug Pod

```bash
kubectl run debug --rm -it --image=busybox -n llmtrace -- /bin/sh
```

## Production Checklist

- [ ] Use specific image tags
- [ ] Configure resource limits
- [ ] Enable autoscaling
- [ ] Set up PodDisruptionBudget
- [ ] Configure network policies
- [ ] Enable TLS with cert-manager
- [ ] Set up monitoring with Prometheus
- [ ] Configure backups with Velero
- [ ] Use external secrets management
- [ ] Test disaster recovery

## Next Steps

- [Docker](docker.md) - Docker deployment
- [Self-Hosted](self-hosted.md) - General deployment
- [Cloud Mode](cloud.md) - Cloud mode features
