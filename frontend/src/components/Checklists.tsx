import { useState } from 'react'
import { Alert, Button, Checkbox, Dialog, DialogActions, DialogContent, DialogContentText, DialogTitle, FormControlLabel, FormGroup, List, ListItem, MenuItem, Stack, TextField, Typography } from '@mui/material'
import type { Checklist, ChecklistInput, ReminderTask } from '../types'

export type CheckReminderItem = (id: number, attachmentId: number, index: number, checked: boolean) => Promise<boolean>

export function ChecklistLibrary({ checklists, disabled, error, onSave, onDelete }: {
  checklists: Checklist[]
  disabled: boolean
  error: string | null
  onSave: (input: ChecklistInput, id?: number) => Promise<boolean>
  onDelete: (id: number) => Promise<boolean>
}) {
  const [open, setOpen] = useState(false)
  const [editor, setEditor] = useState<Checklist | 'new' | null>(null)
  function close() {
    setEditor(null)
    setOpen(false)
  }

  return <>
    <Button disabled={disabled} onClick={() => setOpen(true)}>Manage checklists</Button>
    <Dialog open={open} onClose={disabled ? undefined : close} fullWidth aria-labelledby="checklist-library-title">
      <DialogTitle id="checklist-library-title">Checklists</DialogTitle>
      <DialogContent>
        {error && <Alert severity="error" sx={{ mb: 2 }}>{error}</Alert>}
        <DialogContentText>Reuse a checklist for different reminders. Each reminder keeps its own items and progress.</DialogContentText>
        {editor !== null ? <ChecklistForm checklist={editor === 'new' ? undefined : editor} disabled={disabled} onSave={onSave} onCancel={() => setEditor(null)} /> : <>
          <List>
            {checklists.map((checklist) => <ListItem key={checklist.id} disableGutters sx={{ display: 'block' }}>
              <Typography sx={{ overflowWrap: 'anywhere' }}>{checklist.name} · {checklist.items.length} items</Typography>
              <Button disabled={disabled} onClick={() => setEditor(checklist)}>Edit</Button>
              <Button color="error" disabled={disabled} onClick={() => void onDelete(checklist.id)}>Delete</Button>
            </ListItem>)}
          </List>
          <Button variant="contained" disabled={disabled} onClick={() => setEditor('new')}>New checklist</Button>
        </>}
      </DialogContent>
      <DialogActions><Button disabled={disabled} onClick={close}>Close</Button></DialogActions>
    </Dialog>
  </>
}

function ChecklistForm({ checklist, disabled, onSave, onCancel }: {
  checklist?: Checklist
  disabled: boolean
  onSave: (input: ChecklistInput, id?: number) => Promise<boolean>
  onCancel: () => void
}) {
  const [name, setName] = useState(checklist?.name ?? '')
  const [text, setText] = useState(checklist?.items.join('\n') ?? '')
  const items = text.split('\n').map((item) => item.trim()).filter(Boolean)

  return <Stack component="form" spacing={2} sx={{ mt: 2 }} onSubmit={async (event) => {
    event.preventDefault()
    if (await onSave({ name: name.trim(), items }, checklist?.id)) onCancel()
  }}>
    <TextField label="Checklist name" autoFocus required value={name} disabled={disabled} onChange={(event) => setName(event.target.value)} />
    <TextField label="Items" helperText="Enter one item per line." required multiline minRows={3} value={text} disabled={disabled} onChange={(event) => setText(event.target.value)} />
    <Stack direction="row" spacing={1}>
      <Button type="submit" variant="contained" disabled={disabled || !name.trim() || !items.length}>Save checklist</Button>
      <Button disabled={disabled} onClick={onCancel}>Cancel</Button>
    </Stack>
  </Stack>
}

export function ReminderChecklistControls({ task, checklists, disabled, error, onAttach, onDetach }: {
  task: ReminderTask
  checklists: Checklist[]
  disabled: boolean
  error: string | null
  onAttach: (id: number, checklistId: number) => Promise<boolean>
  onDetach: (id: number, attachmentId: number) => Promise<boolean>
}) {
  const [open, setOpen] = useState(false)
  const [selected, setSelected] = useState('')
  const attachment = task.checklist
  const label = attachment ? 'Detach checklist' : 'Attach checklist'
  const available = checklists.some((checklist) => String(checklist.id) === selected)

  return <>
    <Button disabled={disabled} onClick={() => { setSelected(''); setOpen(true) }}>{label}</Button>
    <Dialog open={open} onClose={disabled ? undefined : () => setOpen(false)} fullWidth aria-label={label}>
      <DialogTitle>{label}</DialogTitle>
      <DialogContent>
        {error && <Alert severity="error" sx={{ mb: 2 }}>{error}</Alert>}
        {attachment ? <DialogContentText>Remove {attachment.name} and its checked items from this reminder?</DialogContentText>
          : checklists.length ? <TextField select fullWidth label="Checklist" margin="dense" value={available ? selected : ''} disabled={disabled} onChange={(event) => setSelected(event.target.value)}>
            {checklists.map((checklist) => <MenuItem key={checklist.id} value={String(checklist.id)}>{checklist.name}</MenuItem>)}
          </TextField> : <DialogContentText>Create a checklist under Manage checklists first.</DialogContentText>}
      </DialogContent>
      <DialogActions>
        <Button disabled={disabled} onClick={() => setOpen(false)}>Cancel</Button>
        <Button variant="contained" color={attachment ? 'error' : 'primary'} disabled={disabled || (!attachment && !available)} onClick={async () => {
          const saved = attachment ? await onDetach(task.id, attachment.id) : await onAttach(task.id, Number(selected))
          if (saved) setOpen(false)
        }}>{attachment ? 'Detach' : 'Attach'}</Button>
      </DialogActions>
    </Dialog>
  </>
}

export function ReminderChecklistItems({ task, disabled, onCheck }: {
  task: ReminderTask
  disabled: boolean
  onCheck: CheckReminderItem
}) {
  const checklist = task.checklist
  if (!checklist) return null

  return <FormGroup role="group" aria-label={`Checklist for ${task.description}`} sx={{ mt: 1 }}>
    <Typography variant="body2" sx={{ fontWeight: 600, overflowWrap: 'anywhere' }}>
      {checklist.name} · {checklist.checked.length}/{checklist.items.length} checked
    </Typography>
    {checklist.items.map((item, index) => <FormControlLabel key={index}
      label={item} sx={{ mx: 0, overflowWrap: 'anywhere', alignItems: 'flex-start' }}
      slotProps={{ typography: { sx: { pt: 1 } } }}
      control={<Checkbox size="small" checked={checklist.checked.includes(index)} disabled={disabled}
        onChange={(_, checked) => void onCheck(task.id, checklist.id, index, checked)} />}
    />)}
  </FormGroup>
}
