import React, { useState, useMemo } from 'react'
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

  const rows = useMemo(() => {
    if (!results || !results.rows) return []
    return results.rows
  }, [results])

  const columns = useMemo(() => {
    if (!results || rows.length === 0) return []
    return Object.keys(rows[0])
  }, [results, rows])

  const Row = ({ index, style }: { index: number; style: React.CSSProperties }) => {
    const row = rows[index]
    return (
      <div style={style} className="result-row">
        {columns.map((col, colIdx) => (
          <div key={colIdx} className="result-cell" style={{ width: `${100 / columns.length}%` }}>
            {formatValue(row[col])}
          </div>
        ))}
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

      <div className="results-content">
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
            {rows.length > 0 ? (
              <List
                height={600}
                itemCount={rows.length}
                itemSize={32}
                width="100%"
              >
                {Row}
              </List>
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

