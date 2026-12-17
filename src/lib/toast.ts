import { ref } from "vue";

export type ToastType = "success" | "error" | "warning" | "info";

export interface ToastOptions {
  message: string;
  type?: ToastType;
  duration?: number;
}

export interface Toast {
  id: number;
  message: string;
  type: ToastType;
  timeout: ReturnType<typeof setTimeout>;
}

const toasts = ref<Toast[]>([]);
let nextId = 0;

export function useToast() {
  const createToast = ({
    message,
    type = "info",
    duration = 3000
  }: ToastOptions) => {
    if (duration < 0) {
      return;
    }

    const id = nextId++;
    const timeout = setTimeout(() => {
      destroyToast(id);
    }, duration);

    toasts.value.push({
      id,
      message,
      type,
      timeout
    });
  };

  const destroyToast = (id: number) => {
    const idx = toasts.value.findIndex(t => t.id === id);

    if (idx !== -1) {
      clearTimeout(toasts.value[idx].timeout);
      toasts.value.splice(idx, 1);
    }
  };

  return {
    toasts,
    createToast,
    destroyToast
  };
}
