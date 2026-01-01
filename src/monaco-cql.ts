// CQL language definition for Monaco Editor
import * as monaco from 'monaco-editor'

export const cqlLanguage: monaco.languages.IMonarchLanguage = {
  tokenizer: {
    root: [
      [/SELECT|FROM|WHERE|INSERT|INTO|UPDATE|DELETE|CREATE|DROP|ALTER|USE|TRUNCATE|GRANT|REVOKE|BEGIN|APPLY|BATCH/i, 'keyword'],
      [/PRIMARY|KEY|WITH|CLUSTERING|ORDER|BY|ASC|DESC|AND|OR|NOT|IN|LIKE|CONTAINS|CONTAINS KEY/i, 'keyword'],
      [/ALLOW|FILTERING|USING|TTL|TIMESTAMP|IF|EXISTS|NOT EXISTS|IF NOT EXISTS/i, 'keyword'],
      [/SET|ADD|REMOVE|LIST|MAP|SET|TUPLE|UDT|FROZEN/i, 'keyword'],
      [/AS|AS|COUNT|SUM|AVG|MIN|MAX|DISTINCT|LIMIT|ALLOW/i, 'keyword'],
      [/[a-z_][a-z0-9_]*/i, 'identifier'],
      [/"[^"]*"/, 'string'],
      [/'.*'/, 'string'],
      [/\d+/, 'number'],
      [/[=<>!]+/, 'operator'],
      [/[(),;]/, 'delimiter'],
      [/\s+/, 'white'],
    ],
  },
}

// Register CQL language
monaco.languages.register({ id: 'cql' })
monaco.languages.setMonarchTokensProvider('cql', cqlLanguage)

// CQL keywords for autocomplete
export const cqlKeywords = [
  'SELECT', 'FROM', 'WHERE', 'INSERT', 'INTO', 'UPDATE', 'DELETE',
  'CREATE', 'DROP', 'ALTER', 'USE', 'TRUNCATE', 'GRANT', 'REVOKE',
  'BEGIN', 'APPLY', 'BATCH', 'PRIMARY', 'KEY', 'WITH', 'CLUSTERING',
  'ORDER', 'BY', 'ASC', 'DESC', 'AND', 'OR', 'NOT', 'IN', 'LIKE',
  'CONTAINS', 'CONTAINS KEY', 'ALLOW', 'FILTERING', 'USING', 'TTL',
  'TIMESTAMP', 'IF', 'EXISTS', 'SET', 'ADD', 'REMOVE', 'LIMIT',
]

