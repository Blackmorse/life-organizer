import { useEffect, useState } from 'react'
import { Alert, Box, Button, IconButton, LinearProgress, List, ListItem, ListItemButton, ListItemText, Stack, Typography } from '@mui/material'
import ExpandMoreIcon from '@mui/icons-material/ExpandMore'
import ChevronRightIcon from '@mui/icons-material/ChevronRight'
import EditIcon from '@mui/icons-material/Edit'
import DeleteOutlineIcon from '@mui/icons-material/DeleteOutlined'
import { api, AuthorizationError } from '../api'
import type { InformationFolder, InformationLibrary } from '../types'
import { InformationDialog, type InformationDialogMode } from './InformationDialog'

export function ImportantInfo({ query, onAuthorizationError }: {
  query: string
  onAuthorizationError: (error: AuthorizationError) => void
}) {
  const [library, setLibrary] = useState<InformationLibrary | null>(null)
  const [collapsed, setCollapsed] = useState<Set<number>>(new Set())
  const [dialog, setDialog] = useState<InformationDialogMode | null>(null)
  const [revision, setRevision] = useState(0)
  const [loading, setLoading] = useState(true)
  const [error, setError] = useState('')

  useEffect(() => {
    const controller = new AbortController()
    api.listInformation(controller.signal).then((result) => {
      if (!controller.signal.aborted) setLibrary(result)
    }).catch((cause: unknown) => {
      if (controller.signal.aborted) return
      if (cause instanceof AuthorizationError) onAuthorizationError(cause)
      else setError(cause instanceof Error ? cause.message : 'Could not load important info.')
    }).finally(() => {
      if (!controller.signal.aborted) setLoading(false)
    })
    return () => controller.abort()
  }, [revision, onAuthorizationError])

  const term = query.trim().toLowerCase()
  const matches = (label: string) => label.toLowerCase().includes(term)

  function renderFolder(folder: InformationFolder, parentMatches = false) {
    if (!library) return null
    const folderMatches = parentMatches || matches(folder.name)
    const entries = library.entries.filter((item) => item.folder_id === folder.id && (folderMatches || matches(item.title)))
    const children = library.folders.filter((item) => item.parent_id === folder.id)
      .map((child) => renderFolder(child, folderMatches)).filter((child) => child !== null)
    if (!folderMatches && entries.length === 0 && children.length === 0) return null

    const open = Boolean(term) || !collapsed.has(folder.id)
    const heading = folder.parent_id === null ? 'category' : 'subcategory'
    return (
      <ListItem key={folder.id} disableGutters sx={{ display: 'block' }}>
        <Stack direction="row" sx={{ alignItems: 'center' }}>
          <ListItemButton
            aria-expanded={open}
            disabled={Boolean(term)}
            onClick={() => setCollapsed((previous) => {
              const next = new Set(previous)
              if (next.has(folder.id)) next.delete(folder.id)
              else next.add(folder.id)
              return next
            })}
            sx={{ minWidth: 0, gap: 1 }}
          >
            {open ? <ExpandMoreIcon /> : <ChevronRightIcon />}
            <ListItemText primary={folder.name} sx={{ overflowWrap: 'anywhere' }} />
          </ListItemButton>
          <IconButton aria-label={`Rename ${heading} ${folder.name}`} disabled={loading} onClick={() => setDialog({ kind: 'folder', folder })}><EditIcon /></IconButton>
          <IconButton aria-label={`Delete ${heading} ${folder.name}`} disabled={loading} onClick={() => setDialog({ kind: 'delete-folder', folder })}><DeleteOutlineIcon /></IconButton>
        </Stack>
        {open && <Box sx={{ ml: 1.5, pl: 1, borderLeft: 1, borderColor: 'divider' }}>
          <List dense disablePadding>
            {entries.map((entry) => <ListItem key={entry.id} disablePadding>
              <ListItemButton onClick={() => setDialog({ kind: 'entry', folderId: folder.id, entry })} disabled={loading}>
                <ListItemText primary={entry.title} sx={{ overflowWrap: 'anywhere' }} />
              </ListItemButton>
            </ListItem>)}
            {children}
          </List>
          <Stack direction="row" sx={{ flexWrap: 'wrap' }}>
            <Button size="small" disabled={loading} onClick={() => setDialog({ kind: 'entry', folderId: folder.id })}>Add entry</Button>
            {folder.parent_id === null && <Button size="small" disabled={loading} onClick={() => setDialog({ kind: 'folder', parentId: folder.id })}>Add subcategory</Button>}
          </Stack>
        </Box>}
      </ListItem>
    )
  }

  const categories = library?.folders.filter((item) => item.parent_id === null)
    .map((folder) => renderFolder(folder)).filter((folder) => folder !== null)

  return (
    <Stack spacing={2} sx={{ mt: 2 }}>
      <Stack direction="row" sx={{ justifyContent: 'space-between', flexWrap: 'wrap', gap: 1 }}>
        <Button variant="outlined" disabled={loading || !library} onClick={() => setDialog({ kind: 'folder' })}>Add category</Button>
        <Button disabled={loading} onClick={() => {
          setLoading(true)
          setError('')
          setRevision((previous) => previous + 1)
        }}>Refresh</Button>
      </Stack>
      {loading && <LinearProgress aria-label="Loading important info" />}
      {error && <Alert severity="error">{error}</Alert>}
      {categories && categories.length > 0 && <List disablePadding>{categories}</List>}
      {!loading && !error && categories?.length === 0 && <Typography color="text.secondary">
        {term ? 'No matching categories or entries.' : 'Add a category to start saving important information.'}
      </Typography>}
      {library && dialog && <InformationDialog
        key={dialog.kind}
        mode={dialog}
        library={library}
        onClose={() => setDialog(null)}
        onChange={setLibrary}
        onDeleteEntry={(entry) => setDialog({ kind: 'delete-entry', entry })}
        onAuthorizationError={onAuthorizationError}
      />}
    </Stack>
  )
}
