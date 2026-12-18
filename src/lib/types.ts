export enum CullState {
  Pending = "pending",
  Keep = "keep",
  Delete = "delete"
}

export interface UndoResult {
  index: number;
  status: CullState;
}

export interface ImageInfo {
  basename: string;
  status: CullState;
}

export interface SessionInfo {
  dir: string;
  images: ImageInfo[];
  canUndo: boolean;
}
