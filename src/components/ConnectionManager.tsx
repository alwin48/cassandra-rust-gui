import React, { useState } from 'react'
import { invoke } from '@tauri-apps/api/tauri'
import { Plus, X, Database } from 'lucide-react'
import { isTauri } from '../utils/tauri'
import './ConnectionManager.css'

interface Connection {
  id: string
  name: string
  connected: boolean
}

interface ConnectionManagerProps {
  connections: Connection[]
  onConnect: (connectionId: string, connectionName: string) => void
  onDisconnect: (connectionId: string) => void
  activeConnection: string | null
}

const ConnectionManager: React.FC<ConnectionManagerProps> = ({
  connections,
  onConnect,
  onDisconnect,
  activeConnection,
}) => {
  const [showDialog, setShowDialog] = useState(false)
  const [formData, setFormData] = useState({
    name: '',
    contactPoints: '',
    port: 9042,
    username: '',
    password: '',
    keyspace: '',
    saveCredentials: false,
  })
  const [connecting, setConnecting] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const [successMessage, setSuccessMessage] = useState<string | null>(null)

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault()
    
    if (!isTauri()) {
      alert('This application must run in the Tauri desktop window. Please use the desktop application window instead of a browser.')
      return
    }

    setConnecting(true)
    setError(null)
    setSuccessMessage(null)

    try {
      const connectionId = `conn-${Date.now()}`
      const contactPoints = formData.contactPoints
        .split(',')
        .map(p => p.trim())
        .filter(p => p.length > 0)

      console.log('Attempting to connect with:', {
        connectionId,
        name: formData.name,
        contactPoints,
        port: formData.port,
        username: formData.username || null,
        password: formData.password ? '***' : null,
        keyspace: formData.keyspace || null,
      })

      const request = {
        id: connectionId,
        name: formData.name,
        contact_points: contactPoints,
        port: formData.port,
        username: formData.username || null,
        password: formData.password || null,
        keyspace: formData.keyspace || null,
        datacenter: null,
        tls: false,
        save_credentials: formData.saveCredentials,
      }

      console.log('Calling invoke with request:', { ...request, password: request.password ? '***' : null })

      // Call invoke - backend has 30s timeout, frontend has 35s safety timeout
      let result
      try {
        result = await Promise.race([
          invoke('connect_cluster', { request }),
          new Promise<never>((_, reject) => 
            setTimeout(() => reject(new Error('Connection timeout: The connection attempt took too long (30 seconds). Please check if Cassandra is running and the connection details are correct.')), 35000)
          )
        ])
        console.log('Connection successful - result:', result)
      } catch (invokeError: any) {
        console.error('Invoke failed:', invokeError)
        throw invokeError
      }

      // Store connection name before resetting form
      const connectionName = formData.name
      console.log('Calling onConnect with:', { connectionId, connectionName })
      
      // Update connections list FIRST (before closing dialog)
      try {
        onConnect(connectionId, connectionName)
        console.log('onConnect called successfully')
      } catch (connectError: any) {
        console.error('onConnect failed:', connectError)
        throw new Error(`Failed to update connection list: ${connectError.message || connectError}`)
      }
      
      // Wait a moment for state to update, then close dialog and reset form
      await new Promise(resolve => setTimeout(resolve, 200))
      
      // Reset form
      setFormData({
        name: '',
        contactPoints: '',
        port: 9042,
        username: '',
        password: '',
        keyspace: '',
        saveCredentials: false,
      })
      
      // Show success message
      setSuccessMessage(`Successfully connected to ${connectionName}`)
      
      // Close dialog
      setShowDialog(false)
      console.log('Dialog closed and form reset')
      
      // Clear success message after 3 seconds
      setTimeout(() => setSuccessMessage(null), 3000)
    } catch (error: any) {
      console.error('=== CONNECTION ERROR ===')
      console.error('Failed to connect - full error:', error)
      console.error('Error type:', typeof error)
      console.error('Error constructor:', error?.constructor?.name)
      console.error('Error keys:', Object.keys(error || {}))
      console.error('Error message:', error?.message)
      console.error('Error string:', error?.toString())
      console.error('Error JSON:', JSON.stringify(error, Object.getOwnPropertyNames(error), 2))
      console.error('========================')
      
      let errorMessage = 'Unknown error occurred'
      
      // Handle different error formats - Tauri errors can be complex
      if (error?.message) {
        errorMessage = String(error.message)
      } else if (typeof error === 'string') {
        errorMessage = error
      } else if (error?.toString && typeof error.toString === 'function') {
        const errorStr = error.toString()
        if (errorStr !== '[object Object]') {
          errorMessage = errorStr
        } else {
          // Try to extract from Tauri error structure
          try {
            const errorObj = error as any
            if (errorObj.error) {
              errorMessage = String(errorObj.error)
            } else if (errorObj.msg) {
              errorMessage = String(errorObj.msg)
            } else {
              errorMessage = JSON.stringify(error, null, 2)
            }
          } catch {
            errorMessage = 'Connection failed - see console for details'
          }
        }
      } else if (error) {
        try {
          errorMessage = JSON.stringify(error, null, 2)
        } catch {
          errorMessage = String(error)
        }
      }
      
      // Show error in UI instead of alert
      setError(errorMessage)
      
      // Also show alert as backup
      alert(`Failed to connect:\n\n${errorMessage}`)
      
      // Keep dialog open so user can retry
      // Don't reset form data
      
      // Clear error after 10 seconds
      setTimeout(() => setError(null), 10000)
    } finally {
      console.log('Finally block - setting connecting to false')
      setConnecting(false)
    }
  }

  const handleDisconnect = async (connectionId: string) => {
    try {
      await invoke('disconnect_cluster', { connectionId })
      onDisconnect(connectionId)
    } catch (error) {
      console.error('Failed to disconnect:', error)
    }
  }

  return (
    <div className="connection-manager">
      {successMessage && (
        <div style={{
          backgroundColor: '#e8f5e9',
          color: '#2e7d32',
          padding: '8px 12px',
          marginBottom: '8px',
          borderRadius: '4px',
          fontSize: '14px'
        }}>
          ✓ {successMessage}
        </div>
      )}
      {error && !showDialog && (
        <div style={{
          backgroundColor: '#ffebee',
          color: '#c62828',
          padding: '8px 12px',
          marginBottom: '8px',
          borderRadius: '4px',
          fontSize: '14px'
        }}>
          ✗ {error}
        </div>
      )}
      <div className="connection-list">
        {connections.length === 0 ? (
          <div style={{ padding: '12px', color: '#666', fontSize: '14px', textAlign: 'center' }}>
            No connections yet. Click "Add Connection" to connect to a Cassandra cluster.
          </div>
        ) : (
          connections.map(conn => (
            <div
              key={conn.id}
              className={`connection-item ${activeConnection === conn.id ? 'active' : ''}`}
            >
              <Database size={16} />
              <span>{conn.name}</span>
              {conn.connected && (
                <button
                  className="disconnect-btn"
                  onClick={() => handleDisconnect(conn.id)}
                  title="Disconnect"
                >
                  <X size={14} />
                </button>
              )}
            </div>
          ))
        )}
      </div>

      <button
        className="add-connection-btn"
        onClick={() => setShowDialog(true)}
      >
        <Plus size={16} />
        Add Connection
      </button>

      {showDialog && (
        <div className="dialog-overlay" onClick={() => setShowDialog(false)}>
          <div className="dialog" onClick={e => e.stopPropagation()}>
            <h2>New Connection</h2>
            {error && (
              <div style={{
                backgroundColor: '#ffebee',
                color: '#c62828',
                padding: '12px',
                marginBottom: '16px',
                borderRadius: '4px',
                border: '1px solid #ef5350'
              }}>
                <strong>Error:</strong> {error}
              </div>
            )}
            {successMessage && (
              <div style={{
                backgroundColor: '#e8f5e9',
                color: '#2e7d32',
                padding: '12px',
                marginBottom: '16px',
                borderRadius: '4px',
                border: '1px solid #66bb6a'
              }}>
                <strong>Success:</strong> {successMessage}
              </div>
            )}
            <form onSubmit={handleSubmit}>
              <div className="form-group">
                <label>Name</label>
                <input
                  type="text"
                  value={formData.name}
                  onChange={e => setFormData({ ...formData, name: e.target.value })}
                  required
                />
              </div>

              <div className="form-group">
                <label>Contact Points (comma-separated)</label>
                <input
                  type="text"
                  value={formData.contactPoints}
                  onChange={e => setFormData({ ...formData, contactPoints: e.target.value })}
                  placeholder="127.0.0.1,127.0.0.2"
                  required
                />
              </div>

              <div className="form-group">
                <label>Port</label>
                <input
                  type="number"
                  value={formData.port}
                  onChange={e => setFormData({ ...formData, port: parseInt(e.target.value) })}
                  required
                />
              </div>

              <div className="form-group">
                <label>Username (optional)</label>
                <input
                  type="text"
                  value={formData.username}
                  onChange={e => setFormData({ ...formData, username: e.target.value })}
                />
              </div>

              <div className="form-group">
                <label>Password (optional)</label>
                <input
                  type="password"
                  value={formData.password}
                  onChange={e => setFormData({ ...formData, password: e.target.value })}
                />
              </div>

              <div className="form-group">
                <label>Keyspace (optional)</label>
                <input
                  type="text"
                  value={formData.keyspace}
                  onChange={e => setFormData({ ...formData, keyspace: e.target.value })}
                />
              </div>

              <div className="form-group">
                <label>
                  <input
                    type="checkbox"
                    checked={formData.saveCredentials}
                    onChange={e => setFormData({ ...formData, saveCredentials: e.target.checked })}
                  />
                  Save credentials in OS keyring
                </label>
              </div>

              <div className="form-actions">
                <button type="button" onClick={() => setShowDialog(false)}>
                  Cancel
                </button>
                <button type="submit" disabled={connecting}>
                  {connecting ? 'Connecting...' : 'Connect'}
                </button>
              </div>
            </form>
          </div>
        </div>
      )}
    </div>
  )
}

export default ConnectionManager

