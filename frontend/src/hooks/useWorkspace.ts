import { useCallback, useEffect, useRef, useState } from 'react'
import { api, AuthorizationError } from '../api'
import { normalizeReminders } from '../reminders'
import type { Category, Checklist, ChecklistInput, DailyTask, Subtask, Task, TaskInput, ScheduledTask, ScheduledTaskInput, ScheduledOccurrence, ReminderChecklist, ReminderTask, ReminderTaskInput } from '../types'

export function useWorkspace() {
  const [categories, setCategories] = useState<Category[]>([])
  const [tasks, setTasks] = useState<Task[]>([])
  const [dailyTasks, setDailyTasks] = useState<DailyTask[]>([])
  const [tomorrowTasks, setTomorrowTasks] = useState<DailyTask[]>([])
  const [scheduledTasks, setScheduledTasks] = useState<ScheduledTask[]>([])
  const [scheduledDaily, setScheduledDaily] = useState<ScheduledOccurrence[]>([])
  const [reminders, setReminders] = useState<ReminderTask[]>([])
  const [checklists, setChecklists] = useState<Checklist[]>([])
  const [loading, setLoading] = useState(true)
  const [saving, setSaving] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const [authorizationRequired, setAuthorizationRequired] = useState(false)
  const [revision, setRevision] = useState(0)
  const mutationInFlight = useRef(false)
  const mutationVersion = useRef(0)

  const requireAuthorization = useCallback((cause: AuthorizationError) => {
    setError(cause.message)
    setAuthorizationRequired(true)
  }, [])

  useEffect(() => {
    const controller = new AbortController()
    Promise.all([api.listCategories(controller.signal), api.listTasks(controller.signal), api.listDailyTasks(controller.signal), api.listScheduledTasks(controller.signal), api.listScheduledDaily(controller.signal), api.listReminders(controller.signal), api.listTomorrowTasks(controller.signal), api.listChecklists(controller.signal)])
      .then(([nextCategories, nextTasks, nextDailyTasks, nextScheduled, nextScheduledDaily, nextReminders, nextTomorrow, nextChecklists]) => {
        if (controller.signal.aborted) return
        setCategories(nextCategories)
        setTasks(nextTasks)
        setDailyTasks(nextDailyTasks.filter((item) => item.expires_at > Date.now()))
        setTomorrowTasks(nextTomorrow.filter((item) => item.expires_at > Date.now()))
        setScheduledTasks(normalizeScheduledTasks(nextScheduled))
        setScheduledDaily(nextScheduledDaily.filter((item) => item.expires_at > Date.now()))
        setReminders(normalizeReminders(nextReminders))
        setChecklists(nextChecklists)
        setAuthorizationRequired(false)
      })
      .catch((cause: unknown) => {
        if (!controller.signal.aborted) {
          setError(errorMessage(cause))
          setAuthorizationRequired(cause instanceof AuthorizationError)
        }
      })
      .finally(() => {
        if (!controller.signal.aborted) setLoading(false)
      })
    return () => controller.abort()
  }, [revision])

  useEffect(() => {
    function expire() {
      setDailyTasks((items) => items.filter((item) => item.expires_at > Date.now()))
      setTomorrowTasks((items) => items.filter((item) => item.expires_at > Date.now()))
      setScheduledDaily((items) => items.filter((item) => item.expires_at > Date.now()))
      setScheduledTasks(normalizeScheduledTasks)
      setReminders(normalizeReminders)
    }
    const nextExpiry = Math.min(...dailyTasks.map((item) => item.expires_at), ...tomorrowTasks.map((item) => item.expires_at), ...scheduledDaily.map((item) => item.expires_at), ...scheduledTasks.flatMap((item) => item.available_today_until !== null ? [item.available_today_until] : []), ...reminders.flatMap((item) => [item.expires_at, item.available_today_until].filter((time): time is number => time !== null)))
    const timer = Number.isFinite(nextExpiry) ? window.setTimeout(expire, Math.max(0, nextExpiry - Date.now())) : undefined
    window.addEventListener('focus', expire)
    document.addEventListener('visibilitychange', expire)
    return () => {
      window.clearTimeout(timer)
      window.removeEventListener('focus', expire)
      document.removeEventListener('visibilitychange', expire)
    }
  }, [dailyTasks, tomorrowTasks, scheduledDaily, scheduledTasks, reminders])

  useEffect(() => {
    if (loading || authorizationRequired) return
    const controller = new AbortController()
    let pending = false
    async function syncScheduled() {
      if (pending || mutationInFlight.current || document.visibilityState === 'hidden') return
      pending = true
      const version = mutationVersion.current
      try {
        const [items, nextReminders, nextScheduled] = await Promise.all([api.listScheduledDaily(controller.signal), api.listReminders(controller.signal), api.listScheduledTasks(controller.signal)])
        if (!controller.signal.aborted && !mutationInFlight.current && version === mutationVersion.current) {
          setScheduledDaily(items.filter((item) => item.expires_at > Date.now()))
          setReminders(normalizeReminders(nextReminders))
          setScheduledTasks(normalizeScheduledTasks(nextScheduled))
        }
      } catch (cause) {
        if (!controller.signal.aborted) {
          setError(errorMessage(cause))
          setAuthorizationRequired(cause instanceof AuthorizationError)
        }
      } finally { pending = false }
    }
    const interval = window.setInterval(() => void syncScheduled(), 30_000)
    window.addEventListener('focus', syncScheduled)
    document.addEventListener('visibilitychange', syncScheduled)
    return () => {
      controller.abort()
      window.clearInterval(interval)
      window.removeEventListener('focus', syncScheduled)
      document.removeEventListener('visibilitychange', syncScheduled)
    }
  }, [loading, authorizationRequired])

  async function mutate(operation: () => Promise<void>): Promise<boolean> {
    if (mutationInFlight.current || loading || authorizationRequired) return false
    mutationInFlight.current = true
    mutationVersion.current++
    setSaving(true)
    setError(null)
    try {
      await operation()
      return true
    } catch (cause) {
      setError(errorMessage(cause))
      setAuthorizationRequired(cause instanceof AuthorizationError)
      return false
    } finally {
      mutationInFlight.current = false
      setSaving(false)
    }
  }

  async function applyCompletion(task: Task) {
    const previous = tasks.find((item) => item.id === task.id)
    setTasks((items) => items.map((item) => item.id === task.id ? task : item))
    const pickCompleted = (item: Task, stepId: string) => stepId
      ? item.subtasks.some((step) => step.id === stepId && (item.completed || step.completed))
      : item.completed
    const dailyProgressChanged = previous && dailyTasks.some((pick) =>
      pick.task_id === task.id && pick.expires_at > Date.now()
      && (!pick.subtask_id || task.subtasks.some((step) => step.id === pick.subtask_id))
      && pickCompleted(previous, pick.subtask_id) !== pickCompleted(task, pick.subtask_id))
    if (!dailyProgressChanged) return
    try {
      await api.finalizeDailyTasks()
    } catch (cause) {
      // Completion is already saved. Report delivery separately; never undo it.
      setError(`Progress saved, but the Telegram summary could not be sent. ${errorMessage(cause)} Use Finalize tasks to resend the current list.`)
      setAuthorizationRequired(cause instanceof AuthorizationError)
    }
  }

  async function scheduledProgress(operation: () => Promise<ScheduledOccurrence[]>) {
    const next = await operation()
    setScheduledDaily(next)
    setScheduledTasks((items) => items.map((task) => {
      const occurrence = next.find((item) => item.scheduled_task_id === task.id)
      return occurrence ? { ...task, available_today_until: occurrence.completed ? null : occurrence.expires_at } : task
    }))
    const changed = next.some((item) => {
      const previous = scheduledDaily.find((pick) => pick.id === item.id)
      return previous && (previous.completed !== item.completed || JSON.stringify(previous.subtasks) !== JSON.stringify(item.subtasks))
    })
    if (!changed) return
    try { await api.finalizeDailyTasks() } catch (cause) {
      setError(`Progress saved, but the Telegram summary could not be sent. ${errorMessage(cause)} Use Finalize tasks to resend the current list.`)
      setAuthorizationRequired(cause instanceof AuthorizationError)
    }
  }

  function updateReminderChecklist(id: number, checklist: ReminderChecklist | null) {
    setReminders((items) => items.map((item) => item.id === id ? { ...item, checklist } : item))
  }

  return {
    categories, tasks, dailyTasks, tomorrowTasks, scheduledTasks, scheduledDaily, reminders, checklists, loading, saving, error, authorizationRequired, requireAuthorization,
    saveChecklist: (input: ChecklistInput, id?: number) => mutate(async () => {
      const checklist = await api.saveChecklist(input, id)
      setChecklists((items) => id === undefined ? [...items, checklist] : items.map((item) => item.id === id ? checklist : item))
    }),
    deleteChecklist: (id: number) => mutate(async () => {
      await api.deleteChecklist(id)
      setChecklists((items) => items.filter((item) => item.id !== id))
    }),
    attachChecklist: (id: number, checklistId: number) => mutate(async () => {
      updateReminderChecklist(id, await api.attachChecklist(id, checklistId))
    }),
    detachChecklist: (id: number, attachmentId: number) => mutate(async () => {
      await api.detachChecklist(id, attachmentId)
      updateReminderChecklist(id, null)
    }),
    checkReminderItem: (id: number, attachmentId: number, index: number, checked: boolean) => mutate(async () => {
      updateReminderChecklist(id, await api.checkReminderItem(id, attachmentId, index, checked))
    }),
    moveDailyTask: (id: string, date: string) => mutate(async () => {
      const destination = await api.moveDailyTask(id, date)
      const [kind, taskId, stepId] = id.split(':')
      if (kind === 'reminder') setReminders((items) => items.map((item) => item.id === Number(taskId) ? { ...item, expires_at: null, available_today_until: null } : item))
      else setDailyTasks((items) => items.filter((item) => item.task_id !== Number(taskId) || (kind === 'subtask' && item.subtask_id !== stepId)))
      try {
        const [future, nextReminders] = await Promise.all([api.listTomorrowTasks(), api.listReminders()])
        setTomorrowTasks(future.filter((item) => item.expires_at > Date.now()))
        setReminders(normalizeReminders(nextReminders))
      } catch (cause) {
        setError(`Move saved for ${destination.date} (${destination.timezone}), but workspace could not be refreshed. ${errorMessage(cause)} Use Refresh to reload.`)
        setAuthorizationRequired(cause instanceof AuthorizationError)
      }
    }),
    saveReminder: (input: ReminderTaskInput, id?: number) => mutate(async () => {
      const [task] = normalizeReminders([await api.saveReminder(input, id)])
      setReminders((items) => id === undefined ? [...items, task] : items.map((item) => item.id === id ? task : item))
    }),
    deleteReminder: (id: number) => mutate(async () => {
      await api.deleteReminder(id)
      setReminders((items) => items.filter((item) => item.id !== id))
    }),
    completeReminder: (id: number, completed: boolean) => mutate(async () => {
      const [task] = normalizeReminders([await api.completeReminder(id, completed)])
      const previous = reminders.find((item) => item.id === id)
      setReminders((items) => items.map((item) => item.id === id ? task : item))
      if (task.expires_at !== null && task.expires_at > Date.now() && previous?.completed !== completed) {
        try { await api.finalizeDailyTasks() } catch (cause) {
          setError(`Progress saved, but the Telegram summary could not be sent. ${errorMessage(cause)} Use Finalize tasks to resend the current list.`)
          setAuthorizationRequired(cause instanceof AuthorizationError)
        }
      }
    }),
    dismissReminder: (id: number) => mutate(async () => {
      await api.dismissReminder(id)
      setReminders((items) => items.map((item) => item.id === id ? { ...item, expires_at: null } : item))
    }),
    selectReminderToday: (id: number) => mutate(async () => {
      const [task] = normalizeReminders([await api.selectReminderToday(id)])
      setReminders((items) => items.map((item) => item.id === id ? task : item))
    }),
    selectScheduledToday: (id: number) => mutate(async () => {
      setScheduledDaily((await api.selectScheduledToday(id)).filter((item) => item.expires_at > Date.now()))
    }),
    saveScheduledTask: (input: ScheduledTaskInput, id?: number) => mutate(async () => {
      const [task] = normalizeScheduledTasks([await api.saveScheduledTask(input, id)])
      setScheduledTasks((items) => id === undefined ? [...items, task] : items.map((item) => item.id === id ? task : item))
      try { setScheduledDaily(await api.listScheduledDaily()) } catch (cause) {
        setError(`Schedule saved, but today’s occurrences could not be refreshed. ${errorMessage(cause)} Use Refresh to reload.`)
        setAuthorizationRequired(cause instanceof AuthorizationError)
      }
    }),
    deleteScheduledTask: (id: number) => mutate(async () => {
      await api.deleteScheduledTask(id)
      setScheduledTasks((items) => items.filter((item) => item.id !== id))
      setScheduledDaily((items) => items.filter((item) => item.scheduled_task_id !== id))
    }),
    completeScheduledDaily: (id: number, completed: boolean) => mutate(() => scheduledProgress(() => api.completeScheduledDaily(id, completed))),
    replaceScheduledDailySubtasks: (id: number, steps: Subtask[]) => mutate(() => scheduledProgress(() => api.replaceScheduledDailySubtasks(id, steps))),
    dismissScheduledDaily: (id: number) => mutate(async () => { setScheduledDaily(await api.dismissScheduledDaily(id)) }),
    finalizeDailyTasks: () => mutate(async () => { await api.finalizeDailyTasks() }),
    selectDailyTask: (id: number, index?: number) => mutate(async () => {
      const picks = await api.selectDailyTask(id, index)
      const nextTasks = await api.listTasks()
      setTasks(nextTasks)
      setDailyTasks(picks.filter((item) => item.expires_at > Date.now()))
    }),
    removeDailyTask: (id: number, stepId: string) => mutate(async () => {
      setDailyTasks(await api.removeDailyTask(id, stepId))
    }),
    selectTomorrowTask: (id: number, index?: number, date?: string) => mutate(async () => {
      const picks = await api.selectTomorrowTask(id, index, date)
      try {
        const nextTasks = await api.listTasks()
        setTasks(nextTasks)
        setTomorrowTasks(picks.filter((item) => item.expires_at > Date.now()))
      } catch (cause) {
        setError(`Plan saved for ${date ?? 'tomorrow'}, but workspace could not be refreshed. ${errorMessage(cause)} Use Refresh to reload.`)
        setAuthorizationRequired(cause instanceof AuthorizationError)
      }
    }),
    removeTomorrowTask: (id: number, stepId: string) => mutate(async () => {
      setTomorrowTasks(await api.removeTomorrowTask(id, stepId))
    }),
    refresh: () => {
      if (mutationInFlight.current || loading) return
      setLoading(true)
      setError(null)
      setRevision((value) => value + 1)
    },
    createCategory: (description: string) => mutate(async () => {
      const category = await api.createCategory(description)
      setCategories((items) => [...items, category])
    }),
    updateCategory: (id: number, description: string) => mutate(async () => {
      const category = await api.updateCategory(id, description)
      setCategories((items) => items.map((item) => item.id === id ? category : item))
    }),
    deleteCategory: (id: number) => mutate(async () => {
      await api.deleteCategory(id)
      setCategories((items) => items.filter((item) => item.id !== id))
    }),
    createTask: (input: TaskInput) => mutate(async () => {
      const task = await api.createTask(input)
      setTasks((items) => [...items, task])
    }),
    updateTask: (id: number, input: TaskInput) => mutate(async () => {
      const task = await api.updateTask(id, input)
      setTasks((items) => items.map((item) => item.id === id ? task : item))
    }),
    deleteTask: (id: number) => mutate(async () => {
      await api.deleteTask(id)
      setTasks((items) => items.filter((item) => item.id !== id))
    }),
    replaceSubtasks: (id: number, subtasks: Subtask[]) => mutate(async () => {
      const task = await api.replaceSubtasks(id, subtasks)
      await applyCompletion(task)
    }),
    setCompleted: (id: number, completed: boolean) => mutate(async () => {
      const task = await api.setCompleted(id, completed)
      await applyCompletion(task)
    }),
  }
}

function errorMessage(cause: unknown) {
  return cause instanceof Error ? cause.message : 'Something went wrong. Please retry.'
}

function normalizeScheduledTasks(items: ScheduledTask[]) {
  return items.map((item) => item.available_today_until !== null && item.available_today_until > Date.now() ? item : { ...item, available_today_until: null })
}
