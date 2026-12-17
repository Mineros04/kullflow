export enum CullState {
  Pending = "pending",
  Keep = "keep",
  Delete = "delete"
}

export interface UndoResult {
  index: number;
  status: CullState;
}
