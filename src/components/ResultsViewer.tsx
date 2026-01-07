import React, { useState, useMemo, useEffect, useRef } from 'react'
import { FixedSizeList as List } from 'react-window'
import { Download, ChevronLeft, ChevronRight } from 'lucide-react'
import './ResultsViewer.css'

interface ResultsViewerProps {
  results: any
}

const ResultsViewer: React.FC<ResultsViewerProps> = ({ results }) => {
  const [viewMode, setViewMode] = useState<'table' | 'json'>('table')
  const [currentPage, setCurrentPage] = useState(0)
  const [pagingState, setPagingState] = useState<string | null>(null)
  const [listHeight, setListHeight] = useState(600)
  const containerRef = useRef<HTMLDivElement>(null)

  // Update list height when container size changes
  useEffect(() => {
    const updateHeight = () => {
      if (containerRef.current) {
        const toolbarHeight = 50 // Approximate toolbar height
        const headerHeight = 32 // Header row height
        const newHeight = containerRef.current.clientHeight - toolbarHeight - headerHeight
        setListHeight(Math.max(200, newHeight))
      }
    }

    updateHeight()
    window.addEventListener('resize', updateHeight)
    const interval = setInterval(updateHeight, 100) // Check periodically

    return () => {
      window.removeEventListener('resize', updateHeight)
      clearInterval(interval)
    }
  }, [])

  const rows = useMemo(() => {
    if (!results || !results.rows) {
      console.log('No results or rows:', { results })
      return []
    }
    console.log('Rows found:', results.rows.length, 'First row:', results.rows[0])
    return results.rows
  }, [results])

  const columns = useMemo(() => {
    if (!results || rows.length === 0) {
      console.log('No columns - rows length:', rows.length)
      return []
    }
    const cols = Object.keys(rows[0])
    console.log('Columns found:', cols)
    return cols
  }, [results, rows])

  const Row = ({ index, style }: { index: number; style: React.CSSProperties }) => {
    const row = rows[index]
    if (!row) {
      console.error('Row at index', index, 'is undefined')
      return <div style={style}>Error: Row not found</div>
    }
    return (
      <div style={style} className="result-row">
        {columns.map((col, colIdx) => {
          const value = row[col]
          return (
            <div key={colIdx} className="result-cell" style={{ width: `${100 / columns.length}%` }}>
              {formatValue(value)}
            </div>
          )
        })}
      </div>
    )
  }

  const formatValue = (value: any): string => {
    if (value === null || value === undefined) {
      return '<null>'
    }
    if (typeof value === 'object') {
      return JSON.stringify(value)
    }
    return String(value)
  }

  const handleExport = () => {
    if (!results) return

    if (viewMode === 'json') {
      const jsonStr = JSON.stringify(results, null, 2)
      const blob = new Blob([jsonStr], { type: 'application/json' })
      const url = URL.createObjectURL(blob)
      const a = document.createElement('a')
      a.href = url
      a.download = `query-results-${Date.now()}.json`
      a.click()
      URL.revokeObjectURL(url)
    } else {
      // Export as CSV
      const csvRows = [
        columns.join(','),
        ...rows.map(row => 
          columns.map(col => {
            const val = row[col]
            if (val === null || val === undefined) return ''
            const str = String(val)
            return str.includes(',') ? `"${str.replace(/"/g, '""')}"` : str
          }).join(',')
        ),
      ]
      const csvStr = csvRows.join('\n')
      const blob = new Blob([csvStr], { type: 'text/csv' })
      const url = URL.createObjectURL(blob)
      const a = document.createElement('a')
      a.href = url
      a.download = `query-results-${Date.now()}.csv`
      a.click()
      URL.revokeObjectURL(url)
    }
  }

  // Debug logging
  useEffect(() => {
    if (results) {
      console.log('ResultsViewer - results:', results)
      console.log('ResultsViewer - rows:', rows)
      console.log('ResultsViewer - columns:', columns)
      console.log('ResultsViewer - listHeight:', listHeight)
    }
  }, [results, rows, columns, listHeight])

  if (!results) {
    return (
      <div className="results-viewer">
        <div className="results-empty">
          <p>No query results. Execute a query to see results here.</p>
        </div>
      </div>
    )
  }

  return (
    <div className="results-viewer">
      <div className="results-toolbar">
        <div className="toolbar-left">
          <button
            className={`view-mode-btn ${viewMode === 'table' ? 'active' : ''}`}
            onClick={() => setViewMode('table')}
          >
            Table
          </button>
          <button
            className={`view-mode-btn ${viewMode === 'json' ? 'active' : ''}`}
            onClick={() => setViewMode('json')}
          >
            JSON
          </button>
        </div>
        <div className="toolbar-right">
          <span className="results-count">
            {rows.length} row{rows.length !== 1 ? 's' : ''}
          </span>
          {results.has_more && (
            <button className="page-btn" onClick={() => {/* TODO: Load next page */}}>
              <ChevronRight size={14} />
              Next Page
            </button>
          )}
          <button className="export-btn" onClick={handleExport}>
            <Download size={14} />
            Export
          </button>
        </div>
      </div>

      <div className="results-content" ref={containerRef}>
        {viewMode === 'table' ? (
          <>
            {columns.length > 0 && (
              <div className="results-header">
                {columns.map((col, idx) => (
                  <div key={idx} className="result-header-cell" style={{ width: `${100 / columns.length}%` }}>
                    {col}
                  </div>
                ))}
              </div>
            )}
            {rows.length > 0 && columns.length > 0 ? (
              <div style={{ flex: 1, overflow: 'hidden', minHeight: 0 }}>
                <List
                  height={listHeight}
                  itemCount={rows.length}
                  itemSize={32}
                  width="100%"
                  style={{ overflowX: 'auto' }}
                >
                  {Row}
                </List>
              </div>
            ) : rows.length > 0 && columns.length === 0 ? (
              <div className="results-empty">
                <p>Rows returned but no columns detected. Showing JSON view.</p>
                <pre className="results-json">
                  {JSON.stringify(results, null, 2)}
                </pre>
              </div>
            ) : (
              <div className="results-empty">No rows returned</div>
            )}
          </>
        ) : (
          <pre className="results-json">
            {JSON.stringify(results, null, 2)}
          </pre>
        )}
      </div>
    </div>
  )
}

export default ResultsViewer

