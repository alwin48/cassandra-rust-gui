import React, { useState, useRef, useEffect } from 'react'
import { invoke } from '@tauri-apps/api/tauri'
import Editor, { Monaco } from '@monaco-editor/react'
import { Play, Square, AlertTriangle } from 'lucide-react'
import '../monaco-cql'
import './QueryEditor.css'

interface QueryEditorProps {
  connectionId: string | null
  keyspace: string | null
  onResult: (result: any) => void
}

interface AutocompleteItem {
  label: string
  kind: 'table' | 'column' | 'keyspace' | 'keyword'
  detail?: string
  insertText: string
}

const QueryEditor: React.FC<QueryEditorProps> = ({
  connectionId,
  keyspace,
  onResult,
}) => {
  const [query, setQuery] = useState('')
  const [executing, setExecuting] = useState(false)
  const [currentQueryId, setCurrentQueryId] = useState<string | null>(null)
  const [warnings, setWarnings] = useState<any[]>([])
  const [error, setError] = useState<string | null>(null)
  const [autocompleteItems, setAutocompleteItems] = useState<AutocompleteItem[]>([])
  const editorRef = useRef<any>(null)
  const monacoRef = useRef<Monaco | null>(null)

  // Load autocomplete items from metadata cache
  useEffect(() => {
    if (!connectionId) {
      setAutocompleteItems([])
      return
    }

    const loadAutocomplete = async () => {
      try {
        const keyspaces = await invoke('get_keyspaces', { connectionId })
        const items: AutocompleteItem[] = []

        // Add keyspaces
        if (Array.isArray(keyspaces)) {
          for (const ks of keyspaces as any[]) {
            items.push({
              label: ks.name,
              kind: 'keyspace',
              detail: 'Keyspace',
              insertText: ks.name,
            })

            // Load tables for each keyspace
            try {
              const tables = await invoke('get_tables', {
                connectionId,
                keyspace: ks.name,
              })

              if (Array.isArray(tables)) {
                for (const table of tables as any[]) {
                  items.push({
                    label: `${ks.name}.${table.name}`,
                    kind: 'table',
                    detail: 'Table',
                    insertText: `${ks.name}.${table.name}`,
                  })

                  // Load columns for each table
                  try {
                    const schema = await invoke('get_table_schema', {
                      connectionId,
                      keyspace: ks.name,
                      table: table.name,
                    })

                    if (schema && (schema as any).columns) {
                      for (const col of (schema as any).columns) {
                        items.push({
                          label: col.name,
                          kind: 'column',
                          detail: `${col.data_type} - ${col.kind}`,
                          insertText: col.name,
                        })
                      }
                    }
                  } catch (e) {
                    // Ignore column loading errors
                  }
                }
              }
            } catch (e) {
              // Ignore table loading errors
            }
          }
        }

        setAutocompleteItems(items)
      } catch (err) {
        console.error('Failed to load autocomplete items:', err)
      }
    }

    loadAutocomplete()
  }, [connectionId, keyspace])

  // Setup Monaco autocomplete
  useEffect(() => {
    if (!monacoRef.current || autocompleteItems.length === 0) return

    const monaco = monacoRef.current

    // Register completion item provider for CQL
    monaco.languages.registerCompletionItemProvider('cql', {
      provideCompletionItems: (model, position) => {
        const word = model.getWordUntilPosition(position)
        const range = {
          startLineNumber: position.lineNumber,
          endLineNumber: position.lineNumber,
          startColumn: word.startColumn,
          endColumn: word.endColumn,
        }

        // Filter items based on current word
        const filteredItems = autocompleteItems.filter(item =>
          item.label.toLowerCase().includes(word.word.toLowerCase())
        )

        const suggestions = filteredItems.map(item => ({
          label: item.label,
          kind: monaco.languages.CompletionItemKind[
            item.kind === 'table' ? 'Class' :
            item.kind === 'column' ? 'Field' :
            item.kind === 'keyspace' ? 'Module' :
            'Keyword'
          ],
          detail: item.detail,
          insertText: item.insertText,
          range,
        }))

        return { suggestions }
      },
    })
  }, [autocompleteItems])

  const handleExecute = async () => {
    if (!connectionId || !query.trim()) {
      return
    }

    setExecuting(true)
    setError(null)
    setWarnings([])

    const queryId = crypto.randomUUID()
    setCurrentQueryId(queryId)

    try {
      const result = await invoke('execute_query', {
        request: {
          connection_id: connectionId,
          query: query.trim(),
          page_size: 100,
          paging_state: null,
          auto_apply_limit: true,
          query_id: queryId,
        },
      })

      const resultObj = result as any
      
      if (resultObj.warnings && resultObj.warnings.length > 0) {
        setWarnings(resultObj.warnings)
      }

      onResult(resultObj)
      setCurrentQueryId(null)
    } catch (err: any) {
      setError(err.toString())
      onResult(null)
      setCurrentQueryId(null)
    } finally {
      setExecuting(false)
    }
  }

  const handleCancel = async () => {
    if (!connectionId || !currentQueryId) {
      return
    }

    try {
      await invoke('cancel_query', {
        connectionId,
        queryId: currentQueryId,
      })
      setExecuting(false)
      setCurrentQueryId(null)
    } catch (err) {
      console.error('Failed to cancel query:', err)
    }
  }

  const handleEditorDidMount = (editor: any, monaco: Monaco) => {
    editorRef.current = editor
    monacoRef.current = monaco
  }

  return (
    <div className="query-editor">
      <div className="query-editor-toolbar">
        <div className="toolbar-left">
          <button
            className="execute-btn"
            onClick={handleExecute}
            disabled={!connectionId || executing || !query.trim()}
          >
            {executing ? (
              <>
                <Square size={14} />
                Cancel
              </>
            ) : (
              <>
                <Play size={14} />
                Execute
              </>
            )}
          </button>
          {executing && (
            <button className="cancel-btn" onClick={handleCancel}>
              Cancel
            </button>
          )}
        </div>
        {keyspace && (
          <div className="toolbar-right">
            <span className="keyspace-badge">Keyspace: {keyspace}</span>
          </div>
        )}
      </div>

      {warnings.length > 0 && (
        <div className="query-warnings">
          {warnings.map((warning, idx) => (
            <div key={idx} className={`warning-item warning-${warning.level.toLowerCase()}`}>
              <AlertTriangle size={14} />
              <span>{warning.message}</span>
            </div>
          ))}
        </div>
      )}

      {error && (
        <div className="query-error">
          <AlertTriangle size={14} />
          <span>{error}</span>
        </div>
      )}

      <div className="query-editor-content">
        <Editor
          height="100%"
          defaultLanguage="cql"
          value={query}
          onChange={(value) => setQuery(value || '')}
          onMount={handleEditorDidMount}
          theme="vs-dark"
          options={{
            minimap: { enabled: false },
            fontSize: 13,
            lineNumbers: 'on',
            scrollBeyondLastLine: false,
            automaticLayout: true,
            wordWrap: 'on',
            tabSize: 2,
            suggestOnTriggerCharacters: true,
            quickSuggestions: true,
            acceptSuggestionOnCommitCharacter: true,
            acceptSuggestionOnEnter: 'on',
          }}
        />
      </div>
    </div>
  )
}

export default QueryEditor
