import React, { useState } from 'react'
import { invoke } from '@tauri-apps/api/tauri'
import ConnectionManager from './components/ConnectionManager'
import SchemaExplorer from './components/SchemaExplorer'
import QueryEditor from './components/QueryEditor'
import ResultsViewer from './components/ResultsViewer'
import SplitPane from 'react-split-pane'
import './App.css'

interface Connection {
  id: string
  name: string
  connected: boolean
}

function App() {
  const [connections, setConnections] = useState<Connection[]>([])
  const [activeConnection, setActiveConnection] = useState<string | null>(null)
  const [selectedKeyspace, setSelectedKeyspace] = useState<string | null>(null)
  const [queryResults, setQueryResults] = useState<any>(null)

  const handleConnect = async (connectionId: string) => {
    setActiveConnection(connectionId)
    setConnections(prev => 
      prev.map(c => c.id === connectionId ? { ...c, connected: true } : c)
    )
  }

  const handleDisconnect = async (connectionId: string) => {
    try {
      await invoke('disconnect_cluster', { connectionId })
      setActiveConnection(null)
      setConnections(prev => 
        prev.map(c => c.id === connectionId ? { ...c, connected: false } : c)
      )
    } catch (error) {
      console.error('Failed to disconnect:', error)
    }
  }

  const handleQueryResult = (results: any) => {
    setQueryResults(results)
  }

  return (
    <div className="app">
      <div className="app-header">
        <h1>Cassandra Workbench</h1>
        <ConnectionManager
          connections={connections}
          onConnect={handleConnect}
          onDisconnect={handleDisconnect}
          activeConnection={activeConnection}
        />
      </div>
      
      <div className="app-content">
        <SplitPane split="vertical" minSize={250} defaultSize={300}>
          <div className="sidebar">
            <SchemaExplorer
              connectionId={activeConnection}
              onKeyspaceSelect={setSelectedKeyspace}
            />
          </div>
          
          <SplitPane split="horizontal" minSize={200} defaultSize="50%">
            <div className="query-panel">
              <QueryEditor
                connectionId={activeConnection}
                keyspace={selectedKeyspace}
                onResult={handleQueryResult}
              />
            </div>
            
            <div className="results-panel">
              <ResultsViewer results={queryResults} />
            </div>
          </SplitPane>
        </SplitPane>
      </div>
    </div>
  )
}

export default App

