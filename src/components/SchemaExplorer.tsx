import React, { useState, useEffect } from 'react'
import { invoke } from '@tauri-apps/api/tauri'
import { ChevronRight, ChevronDown, Database, Table, Key } from 'lucide-react'
import './SchemaExplorer.css'

interface Keyspace {
  name: string
  replication: Record<string, string>
  durable_writes: boolean
}

interface Table {
  keyspace: string
  name: string
  partition_keys: Array<{ name: string; position: number }>
  clustering_keys: Array<{ name: string; position: number }>
}

interface SchemaExplorerProps {
  connectionId: string | null
  onKeyspaceSelect: (keyspace: string | null) => void
}

const SchemaExplorer: React.FC<SchemaExplorerProps> = ({
  connectionId,
  onKeyspaceSelect,
}) => {
  const [keyspaces, setKeyspaces] = useState<Keyspace[]>([])
  const [tables, setTables] = useState<Record<string, Table[]>>({})
  const [expandedKeyspaces, setExpandedKeyspaces] = useState<Set<string>>(new Set())
  const [loading, setLoading] = useState(false)

  useEffect(() => {
    if (connectionId) {
      loadKeyspaces()
    } else {
      setKeyspaces([])
      setTables({})
    }
  }, [connectionId])

  const loadKeyspaces = async () => {
    if (!connectionId) return

    setLoading(true)
    try {
      const result = await invoke('get_keyspaces', { connectionId })
      setKeyspaces(result as Keyspace[])
    } catch (error) {
      console.error('Failed to load keyspaces:', error)
    } finally {
      setLoading(false)
    }
  }

  const toggleKeyspace = async (keyspace: string) => {
    const newExpanded = new Set(expandedKeyspaces)
    if (newExpanded.has(keyspace)) {
      newExpanded.delete(keyspace)
    } else {
      newExpanded.add(keyspace)
      await loadTables(keyspace)
    }
    setExpandedKeyspaces(newExpanded)
  }

  const loadTables = async (keyspace: string) => {
    if (!connectionId || tables[keyspace]) return

    try {
      const result = await invoke('get_tables', { connectionId, keyspace })
      setTables(prev => ({ ...prev, [keyspace]: result as Table[] }))
    } catch (error) {
      console.error('Failed to load tables:', error)
    }
  }

  if (!connectionId) {
    return (
      <div className="schema-explorer">
        <div className="schema-explorer-header">
          <h3>Schema Explorer</h3>
        </div>
        <div className="schema-explorer-empty">
          <p>No connection selected</p>
        </div>
      </div>
    )
  }

  return (
    <div className="schema-explorer">
      <div className="schema-explorer-header">
        <h3>Schema Explorer</h3>
        <button onClick={loadKeyspaces} disabled={loading} className="refresh-btn">
          {loading ? 'Loading...' : 'Refresh'}
        </button>
      </div>

      <div className="schema-tree">
        {keyspaces.map(ks => (
          <div key={ks.name} className="schema-item">
            <div
              className="schema-item-header"
              onClick={() => toggleKeyspace(ks.name)}
            >
              {expandedKeyspaces.has(ks.name) ? (
                <ChevronDown size={14} />
              ) : (
                <ChevronRight size={14} />
              )}
              <Database size={14} />
              <span>{ks.name}</span>
            </div>

            {expandedKeyspaces.has(ks.name) && (
              <div className="schema-item-children">
                {tables[ks.name]?.map(table => (
                  <div
                    key={table.name}
                    className="schema-item schema-item-table"
                    onClick={() => onKeyspaceSelect(ks.name)}
                  >
                    <Table size={12} />
                    <span>{table.name}</span>
                    {table.partition_keys.length > 0 && (
                      <span className="table-info" title="Partition keys">
                        <Key size={10} />
                        {table.partition_keys.length}
                      </span>
                    )}
                  </div>
                ))}
              </div>
            )}
          </div>
        ))}
      </div>
    </div>
  )
}

export default SchemaExplorer

