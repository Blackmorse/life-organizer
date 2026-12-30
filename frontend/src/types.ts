import type { TaskUrgency } from './urgency'

export interface InformationFolder {
  id: number
  parent_id: number | null
  name: string
}

export interface InformationEntry {
  id: number
  folder_id: number
  title: string
}

export interface InformationLibrary {
  folders: InformationFolder[]
  entries: InformationEntry[]
}

export type InformationEntryInput = Omit<InformationEntry, 'id'> & { value: string }

export interface Category {
  id: number
  user_id: number
  description: string
}

export interface Subtask {
  id?: string
  description: string
  detailed_description?: string
  completed: boolean
}

export interface Task {
  id: number
  category_id: number
  description: string
  detailed_description?: string
  urgency: TaskUrgency
  subtasks: Subtask[]
  completed: boolean
}

export type TaskInput = Omit<Task, 'id' | 'subtasks' | 'completed'>

export interface DailyTask {
  task_id: number
  subtask_id: string
  expires_at: number
}

export interface ScheduledTaskInput {
  description: string
  detailed_description?: string
  weekdays: number[]
  timezone: string
  subtasks: Subtask[]
}

export interface ScheduledTask extends ScheduledTaskInput {
  id: number
  available_today_until: number | null
}

export interface ScheduledOccurrence {
  id: number
  scheduled_task_id: number
  description: string
  detailed_description?: string
  subtasks: Subtask[]
  completed: boolean
  expires_at: number
}

export interface ReminderTaskInput {
  description: string
  detailed_description?: string
  due_at: number
  all_day?: boolean
  timezone: string
}
export interface ReminderTask extends ReminderTaskInput {
  id: number
  completed: boolean
  expires_at: number | null
  available_today_until: number | null
  checklist?: ReminderChecklist | null
}

export interface ChecklistInput {
  name: string
  items: string[]
}

export interface Checklist extends ChecklistInput {
  id: number
}

export interface ReminderChecklist extends Checklist {
  checked: number[]
}
