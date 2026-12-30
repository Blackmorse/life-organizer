import { useEffect, useRef, useState } from 'react'
import { Alert, Box, Button, Dialog, DialogActions, DialogContent, DialogTitle, LinearProgress, MenuItem, Stack, TextField, Typography } from '@mui/material'
import { api, AuthorizationError } from '../api'
import type { InformationEntry, InformationFolder, InformationLibrary } from '../types'

export type InformationDialogMode =
  | { kind: 'folder'; folder?: InformationFolder; parentId?: number }
  | { kind: 'entry'; entry?: InformationEntry; folderId: number }
  | { kind: 'delete-folder'; folder: InformationFolder }
  | { kind: 'delete-entry'; entry: InformationEntry }

function upsert<T extends { id: number }>(items: T[], saved: T) {
  return items.some((item) => item.id === saved.id)
    ? items.map((item) => item.id === saved.id ? saved : item)
    : [...items, saved]
}

export function InformationDialog({ mode, library, onClose, onChange, onDeleteEntry, onAuthorizationError }: {
  mode: InformationDialogMode
  library: InformationLibrary
  onClose: () => void
  onChange: (library: InformationLibrary) => void
  onDeleteEntry: (entry: InformationEntry) => void
  onAuthorizationError: (error: AuthorizationError) => void
}) {
  const entry = mode.kind === 'entry' ? mode.entry : undefined
  const [name, setName] = useState(mode.kind === 'folder' ? mode.folder?.name ?? '' : entry?.title ?? '')
  const [folderId, setFolderId] = useState(mode.kind === 'entry' ? mode.folderId : 0)
  const [value, setValue] = useState('')
  const [editing, setEditing] = useState(!entry)
  const [reading, setReading] = useState(Boolean(entry))
  const [readFailed, setReadFailed] = useState(false)
  const [revision, setRevision] = useState(0)
  const [saving, setSaving] = useState(false)
  const inFlight = useRef(false)
  const [error, setError] = useState('')

  useEffect(() => {
    if (!entry) return
    const controller = new AbortController()
    api.readInformationValue(entry.id, controller.signal).then((result) => {
      if (!controller.signal.aborted) setValue(result.value)
    }).catch((cause: unknown) => {
      if (controller.signal.aborted) return
      if (cause instanceof AuthorizationError) onAuthorizationError(cause)
      else {
        setReadFailed(true)
        setError(cause instanceof Error ? cause.message : 'Could not open this entry.')
      }
    }).finally(() => {
      if (!controller.signal.aborted) setReading(false)
    })
    return () => controller.abort()
  }, [entry, revision, onAuthorizationError])

  async function submit() {
    if (inFlight.current || reading) return
    inFlight.current = true
    setSaving(true)
    setError('')
    try {
      switch (mode.kind) {
        case 'folder': {
          const saved = mode.folder
            ? await api.renameInformationFolder(mode.folder.id, name)
            : await api.createInformationFolder(name, mode.parentId ?? null)
          onChange({ ...library, folders: upsert(library.folders, saved) })
          break
        }
        case 'entry': {
          const saved = await api.saveInformationEntry({ folder_id: folderId, title: name, value }, entry?.id)
          onChange({ ...library, entries: upsert(library.entries, saved) })
          break
        }
        case 'delete-folder':
          await api.deleteInformationFolder(mode.folder.id)
          onChange({ ...library, folders: library.folders.filter((item) => item.id !== mode.folder.id) })
          break
        case 'delete-entry':
          await api.deleteInformationEntry(mode.entry.id)
          onChange({ ...library, entries: library.entries.filter((item) => item.id !== mode.entry.id) })
          break
      }
      onClose()
    } catch (cause) {
      if (cause instanceof AuthorizationError) onAuthorizationError(cause)
      else setError(cause instanceof Error ? cause.message : 'Could not save this change.')
    } finally {
      inFlight.current = false
      setSaving(false)
    }
  }

  const viewing = Boolean(entry) && !editing
  const deleting = mode.kind === 'delete-folder' || mode.kind === 'delete-entry'
  const folderType = mode.kind === 'folder' && (mode.folder?.parent_id ?? mode.parentId) ? 'subcategory' : 'category'
  const title = deleting ? `Delete ${mode.kind === 'delete-folder' ? mode.folder.name : mode.entry.title}?`
    : mode.kind === 'folder' ? `${mode.folder ? 'Rename' : 'Add'} ${folderType}`
    : entry?.title ?? 'Add entry'

  return (
    <Dialog open fullWidth maxWidth="sm" aria-labelledby="information-dialog-title" onClose={() => { if (!saving) onClose() }}>
      <Box component="form" autoComplete="off" onSubmit={(event) => {
        event.preventDefault()
        if (!viewing) void submit()
      }}>
        <DialogTitle id="information-dialog-title" sx={{ overflowWrap: 'anywhere' }}>{title}</DialogTitle>
        <DialogContent>
          <Stack spacing={2} sx={{ pt: 1 }}>
            {error && <Alert severity="error">{error}</Alert>}
            {deleting ? <Typography>{mode.kind === 'delete-folder'
              ? 'Only empty folders can be deleted.' : 'This permanently removes the saved entry.'}</Typography>
              : viewing ? <>
                {reading && <LinearProgress aria-label="Opening entry" />}
                {!reading && !readFailed && <Typography sx={{ whiteSpace: 'pre-wrap', overflowWrap: 'anywhere', userSelect: 'text' }}>{value}</Typography>}
              </> : <>
                <TextField label={mode.kind === 'folder' ? 'Name' : 'Title'} value={name} autoFocus required disabled={saving}
                  onChange={(event) => setName(event.target.value)} slotProps={{ htmlInput: { maxLength: 200 } }} />
                {mode.kind === 'entry' && <>
                  <TextField label="Folder" select value={folderId} disabled={saving} onChange={(event) => setFolderId(Number(event.target.value))}>
                    {library.folders.map((folder) => <MenuItem key={folder.id} value={folder.id} sx={{ whiteSpace: 'normal', overflowWrap: 'anywhere' }}>
                      {folder.parent_id === null ? folder.name : `${library.folders.find((item) => item.id === folder.parent_id)?.name} / ${folder.name}`}
                    </MenuItem>)}
                  </TextField>
                  <TextField label="Value" multiline minRows={3} maxRows={10} value={value} required disabled={saving}
                    helperText="Put sensitive details in Value. Titles and folder names are visible when browsing."
                    autoComplete="off" slotProps={{ htmlInput: { spellCheck: false, autoCapitalize: 'off', autoCorrect: 'off' } }}
                    onChange={(event) => setValue(event.target.value)} />
                </>}
              </>}
          </Stack>
        </DialogContent>
        <DialogActions sx={{ flexWrap: 'wrap' }}>
          <Button disabled={saving} onClick={onClose}>{viewing ? 'Close' : 'Cancel'}</Button>
          {viewing && entry && <>
            {readFailed && <Button onClick={() => {
              setReadFailed(false)
              setReading(true)
              setError('')
              setRevision((previous) => previous + 1)
            }}>Retry</Button>}
            {!reading && !readFailed && <Button onClick={() => setEditing(true)}>Edit entry</Button>}
            <Button color="error" onClick={() => onDeleteEntry(entry)}>Delete entry</Button>
          </>}
          {!viewing && <Button type="submit" variant="contained" color={deleting ? 'error' : 'primary'}
            disabled={saving || (!deleting && (!name.trim() || (mode.kind === 'entry' && !value.trim())))}>
            {deleting ? 'Delete' : 'Save'}
          </Button>}
        </DialogActions>
      </Box>
    </Dialog>
  )
}
