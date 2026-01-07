import React, { useState, useEffect } from 'react'
import { invoke } from '@tauri-apps/api/tauri'
import ConnectionManager from './components/ConnectionManager'
import SchemaExplorer from './components/SchemaExplorer'
import QueryEditor from './components/QueryEditor'
import ResultsViewer from './components/ResultsViewer'
import SplitPane from 'react-split-pane'
import { isBrowser } from './utils/tauri'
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
  const [showBrowserWarning, setShowBrowserWarning] = useState(false)

  useEffect(() => {
    if (isBrowser()) {
      setShowBrowserWarning(true)
    }
  }, [])

  // Debug: Log connection changes
  useEffect(() => {
    console.log('Connections state changed:', connections)
    console.log('Active connection:', activeConnection)
  }, [connections, activeConnection])

  const handleConnect = async (connectionId: string, connectionName: string) => {
    console.log('handleConnect called with:', { connectionId, connectionName })
    
    // Use functional updates to ensure state is updated correctly
    setConnections(prev => {
      console.log('setConnections - current connections:', prev)
      const existing = prev.find(c => c.id === connectionId)
      if (existing) {
        console.log('Connection exists, updating:', connectionId)
        return prev.map(c => c.id === connectionId ? { ...c, connected: true } : c)
      } else {
        console.log('Adding new connection:', { id: connectionId, name: connectionName })
        const updated = [...prev, { id: connectionId, name: connectionName, connected: true }]
        console.log('setConnections - new connections array:', updated)
        return updated
      }
    })
    
    // Set active connection after updating the list
    setActiveConnection(connectionId)
    console.log('handleConnect completed - activeConnection set to:', connectionId)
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
      {showBrowserWarning && (
        <div style={{
          backgroundColor: '#ff6b6b',
          color: 'white',
          padding: '12px',
          textAlign: 'center',
          fontSize: '14px',
          fontWeight: 'bold',
          zIndex: 10000
        }}>
          ⚠️ This application must run in the Tauri desktop window, not in a browser.
          Please close this browser tab and use the desktop application window that should have opened.
          If the window didn't open, run: <code style={{backgroundColor: 'rgba(0,0,0,0.2)', padding: '2px 6px', borderRadius: '3px'}}>npm run tauri dev</code>
        </div>
      )}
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
        <SplitPane 
          split="vertical" 
          minSize={250} 
          defaultSize={300}
          pane1Style={{ display: 'flex', flexDirection: 'column' }}
          pane2Style={{ display: 'flex', flexDirection: 'column' }}
        >
          <div className="sidebar">
            <SchemaExplorer
              connectionId={activeConnection}
              onKeyspaceSelect={setSelectedKeyspace}
            />
          </div>
          
          <SplitPane 
            split="horizontal" 
            minSize={200} 
            defaultSize="50%"
            pane1Style={{ display: 'flex', flexDirection: 'column', overflow: 'hidden' }}
            pane2Style={{ display: 'flex', flexDirection: 'column', overflow: 'hidden' }}
          >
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

