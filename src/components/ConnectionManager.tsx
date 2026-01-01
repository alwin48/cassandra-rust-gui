import React, { useState } from 'react'
import { invoke } from '@tauri-apps/api/tauri'
import { Plus, X, Database } from 'lucide-react'
import './ConnectionManager.css'

interface Connection {
  id: string
  name: string
  connected: boolean
}

interface ConnectionManagerProps {
  connections: Connection[]
  onConnect: (connectionId: string) => void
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

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault()
    setConnecting(true)

    try {
      const connectionId = `conn-${Date.now()}`
      const contactPoints = formData.contactPoints
        .split(',')
        .map(p => p.trim())
        .filter(p => p.length > 0)

      await invoke('connect_cluster', {
        request: {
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
        },
      })

      onConnect(connectionId)
      setShowDialog(false)
      setFormData({
        name: '',
        contactPoints: '',
        port: 9042,
        username: '',
        password: '',
        keyspace: '',
        saveCredentials: false,
      })
    } catch (error) {
      console.error('Failed to connect:', error)
      alert(`Failed to connect: ${error}`)
    } finally {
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
      <div className="connection-list">
        {connections.map(conn => (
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
        ))}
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

