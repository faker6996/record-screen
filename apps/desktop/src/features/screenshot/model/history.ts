import type { Annotation, Rect } from './types'

export interface DocumentSnapshot {
  selection: Rect | null
  annotations: Annotation[]
}

export interface HistoryState {
  past: DocumentSnapshot[]
  present: DocumentSnapshot
  future: DocumentSnapshot[]
  selectedId: string | null
}

export type HistoryAction =
  | { type: 'SET_SELECTION'; selection: Rect }
  | { type: 'CLEAR_SELECTION' }
  | { type: 'ADD_ANNOTATION'; annotation: Annotation }
  | { type: 'MOVE_ANNOTATION'; id: string; annotation: Annotation }
  | { type: 'DELETE_ANNOTATION'; id: string }
  | { type: 'SELECT_ANNOTATION'; id: string | null }
  | { type: 'UNDO' }
  | { type: 'REDO' }

export const initialHistoryState: HistoryState = {
  past: [],
  present: {
    selection: null,
    annotations: [],
  },
  future: [],
  selectedId: null,
}

/** Undo and redo cover annotations only. Adjusting the crop never enters the history. */
export function historyReducer(
  state: HistoryState,
  action: HistoryAction,
): HistoryState {
  switch (action.type) {
    case 'SET_SELECTION': {
      return {
        ...state,
        present: {
          ...state.present,
          selection: action.selection,
        },
      }
    }

    case 'CLEAR_SELECTION': {
      if (!state.present.selection) {
        return state
      }
      return {
        ...state,
        present: { ...state.present, selection: null },
        selectedId: null,
      }
    }

    case 'ADD_ANNOTATION': {
      return {
        past: [...state.past, state.present],
        present: {
          ...state.present,
          annotations: [...state.present.annotations, action.annotation],
        },
        future: [],
        selectedId: null,
      }
    }

    case 'MOVE_ANNOTATION': {
      const exists = state.present.annotations.some((item) => item.id === action.id)
      if (!exists) {
        return state
      }
      return {
        past: [...state.past, state.present],
        present: {
          ...state.present,
          annotations: state.present.annotations.map((item) =>
            item.id === action.id ? action.annotation : item,
          ),
        },
        future: [],
        selectedId: action.id,
      }
    }

    case 'DELETE_ANNOTATION': {
      const exists = state.present.annotations.some((item) => item.id === action.id)
      if (!exists) {
        return state
      }
      return {
        past: [...state.past, state.present],
        present: {
          ...state.present,
          annotations: state.present.annotations.filter((item) => item.id !== action.id),
        },
        future: [],
        selectedId: state.selectedId === action.id ? null : state.selectedId,
      }
    }

    case 'SELECT_ANNOTATION': {
      if (state.selectedId === action.id) {
        return state
      }
      return {
        ...state,
        selectedId: action.id,
      }
    }

    case 'UNDO': {
      if (state.past.length === 0 || !state.present.selection) {
        return state
      }
      const previous = state.past[state.past.length - 1]
      const nextPast = state.past.slice(0, -1)
      const keepSelected =
        state.selectedId !== null &&
        previous.annotations.some((item) => item.id === state.selectedId)
      return {
        past: nextPast,
        present: { ...previous, selection: state.present.selection },
        future: [state.present, ...state.future],
        selectedId: keepSelected ? state.selectedId : null,
      }
    }

    case 'REDO': {
      if (state.future.length === 0 || !state.present.selection) {
        return state
      }
      const next = state.future[0]
      const nextFuture = state.future.slice(1)
      const keepSelected =
        state.selectedId !== null &&
        next.annotations.some((item) => item.id === state.selectedId)
      return {
        past: [...state.past, state.present],
        present: { ...next, selection: state.present.selection },
        future: nextFuture,
        selectedId: keepSelected ? state.selectedId : null,
      }
    }
  }
}
