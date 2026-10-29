export type ServiceStatus = 'ok' | 'unconfigured'

export type DatabaseStatus = 'ok' | 'unreachable' | 'unconfigured'

export interface Health {
  status: ServiceStatus
  version: string
  db: DatabaseStatus
}

export interface ErrorEnvelope {
  error: {
    code: string
    message: string
    request_id?: string
  }
}
