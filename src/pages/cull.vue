<script setup lang="ts">
import {
  computed,
  onMounted,
  onUnmounted,
  ref,
  useTemplateRef,
  watch
} from "vue";
import { useRouter } from "vue-router";

import { Icon } from "@iconify/vue";
import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { debug, error, warn } from "@tauri-apps/plugin-log";
import { onKeyStroke } from "@vueuse/core";

import { useToast } from "@/lib/toast";
import type { ImageInfo, SessionInfo, UndoResult } from "@/lib/types";
import { CullState } from "@/lib/types";

const router = useRouter();
const { createToast } = useToast();

const sessionLoading = ref(true);
const images = ref<ImageInfo[]>([]);
const imageCount = computed(() => images.value.length);

const helpModal = useTemplateRef("helpModal");

const imageIdx = ref(0);
watch(imageIdx, () => {
  imageLoading.value = true;
  imageFailed.value = false;
});

const appWindow = getCurrentWindow();

function setWindowTitle(title: string) {
  appWindow.setTitle(title).catch((err: unknown) => {
    warn(`Failed to set window title: ${String(err)}`);
  });
}

const currentImage = computed<ImageInfo | undefined>(
  () => images.value[imageIdx.value]
);

// Fires when the index changes and when the session first loads.
watch(currentImage, img => {
  setWindowTitle(img ? `KullFlow - ${img.basename}` : "KullFlow");
});

onUnmounted(() => {
  setWindowTitle("KullFlow");
});

const imageLoading = ref(true);
const imageFailed = ref(false);
const imageUrl = computed(() =>
  convertFileSrc(String(imageIdx.value), "image")
);

const allowVote = ref(true);

const votes = ref<CullState[]>([]);

onMounted(async () => {
  try {
    const session = await invoke<SessionInfo | null>("get_session");
    if (session === null) {
      await router.replace("/");
      return;
    }

    images.value = session.images;
    votes.value = session.images.map(img => img.status);

    // Resume where the user left off.
    const firstPending = votes.value.indexOf(CullState.Pending);
    imageIdx.value = firstPending === -1 ? 0 : firstPending;
  } catch (err) {
    error(`Failed to load session: ${String(err)}`);
    createToast({
      message: "Failed to load the session.",
      type: "error"
    });

    await router.replace("/");
  } finally {
    sessionLoading.value = false;
  }
});

const keepCount = computed(
  () => votes.value.filter(v => v === CullState.Keep).length
);
const deleteCount = computed(
  () => votes.value.filter(v => v === CullState.Delete).length
);
const currentVote = computed(() => votes.value[imageIdx.value]);

function onImageError() {
  imageLoading.value = false;
  imageFailed.value = true;
  error(`Failed to load image at index ${imageIdx.value}`);
}

async function setStatus(index: number, status: CullState) {
  await invoke("set_image_status", { index, status });
  votes.value[index] = status;

  debug(`Set image ${index} to "${status}"`);
}

async function voteImage(status: CullState) {
  if (!allowVote.value) {
    return;
  }
  allowVote.value = false;

  try {
    // Only save the vote if it changed.
    if (votes.value[imageIdx.value] !== status) {
      await setStatus(imageIdx.value, status);
    }

    if (imageIdx.value < imageCount.value - 1) {
      imageIdx.value++;
    }
  } catch (err) {
    error(
      `Failed to set image ${imageIdx.value} to "${status}": ${String(err)}`
    );
    createToast({ message: "Failed to vote for image.", type: "error" });
  } finally {
    allowVote.value = true;
  }
}

onKeyStroke(["ArrowUp", "ArrowDown"], e => {
  e.preventDefault();

  if (helpModal.value?.open || e.repeat) {
    return;
  }

  const status = e.key === "ArrowUp" ? CullState.Keep : CullState.Delete;
  // No await needed, as voteImage() handles its own errors.
  void voteImage(status);
});

onKeyStroke(["ArrowLeft", "ArrowRight"], e => {
  e.preventDefault();

  if (helpModal.value?.open) {
    return;
  }

  if (e.key === "ArrowLeft") {
    showPrev();
  } else {
    showNext();
  }
});

// Block navigation when a vote is being cast.
function showPrev() {
  if (allowVote.value && imageIdx.value > 0) {
    imageIdx.value--;
  }
}

function showNext() {
  if (allowVote.value && imageIdx.value < imageCount.value - 1) {
    imageIdx.value++;
  }
}

async function undo() {
  if (!allowVote.value) return;
  allowVote.value = false;

  try {
    const res = await invoke<UndoResult | null>("undo");
    if (res === null) {
      return;
    }

    imageIdx.value = res.index;
    votes.value[res.index] = res.status;
    debug(`Undid image ${res.index} back to "${res.status}"`);
  } catch (err) {
    error(`Failed to undo: ${String(err)}`);
    createToast({ message: "Failed to undo the last vote.", type: "error" });
  } finally {
    allowVote.value = true;
  }
}

// Undo on Ctrl+Z or Backspace.
onKeyStroke(
  e => {
    const isCtrlZ =
      (e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "z" && !e.shiftKey;
    const isBackspace = e.key === "Backspace";

    return isCtrlZ || isBackspace;
  },
  e => {
    e.preventDefault();

    if (helpModal.value?.open || e.repeat) {
      return;
    }

    // No await needed, as undo() handles its own errors.
    void undo();
  }
);
</script>

<template>
  <!-- Backbround -->
  <img
    src="@/assets/bg-1.avif"
    alt=""
    class="fixed top-0 left-0 -z-1 h-screen w-screen object-cover brightness-50"
  />

  <!-- The webview decodes the original image; CSS fits it within the viewport. -->
  <div class="grid h-screen w-screen place-items-center">
    <p v-if="sessionLoading">
      <span
        class="loading loading-spinner loading-md"
        aria-hidden="true"
      ></span>
      <span class="text-lg">Fetching images...</span>
    </p>
    <template v-else-if="imageCount > 0">
      <img
        v-show="!imageLoading && !imageFailed"
        :src="imageUrl"
        alt="Current image for culling"
        class="max-h-screen max-w-full object-contain"
        :class="{
          'outline-4 -outline-offset-4': currentVote !== CullState.Pending,
          'outline-success!': currentVote === CullState.Keep,
          'outline-error!': currentVote === CullState.Delete
        }"
        @load="imageLoading = false"
        @error="onImageError"
      />
      <span
        v-if="imageLoading"
        class="loading loading-spinner loading-lg"
      ></span>
      <p v-else-if="imageFailed" role="alert">
        Unable to display this image. It may be missing, damaged, or
        unsupported.
      </p>
    </template>
    <p v-else>No images found in this directory.</p>
  </div>

  <output
    v-if="imageCount > 0"
    class="bg-base-100/70 border-base-content/10 fixed top-4 left-4 flex items-center gap-3 rounded-full border px-4 py-2 text-sm font-medium tabular-nums shadow-lg backdrop-blur-md"
  >
    <span>
      {{ imageIdx + 1 }}
      <span class="text-base-content/60">/ {{ imageCount }}</span>
    </span>

    <span class="bg-base-content/20 h-4 w-px" aria-hidden="true"></span>

    <span class="flex items-center gap-1">
      <icon
        icon="mdi:arrow-up-bold"
        class="text-success text-xl"
        aria-hidden="true"
      />
      {{ keepCount }}<span class="sr-only"> kept</span>
    </span>
    <span class="flex items-center gap-1">
      <icon
        icon="mdi:arrow-down-bold"
        class="text-error text-xl"
        aria-hidden="true"
      />
      {{ deleteCount }}<span class="sr-only"> marked for deletion</span>
    </span>
  </output>

  <!-- Actions dock -->
  <div v-if="imageCount > 0" class="fixed bottom-8 left-8">
    <div
      class="bg-base-100/20 d-pad-grid grid rounded-full p-4 backdrop-blur-md"
    >
      <button
        class="btn btn-circle btn-success btn-lg d-pad-up ring-success ring-offset-base-100 ring-0 focus-visible:ring-2 focus-visible:ring-offset-2"
        :class="{
          'ring-2 ring-offset-2': currentVote === CullState.Keep,
          'opacity-60': currentVote === CullState.Delete
        }"
        :aria-pressed="currentVote === CullState.Keep"
        aria-label="Keep"
        @click="voteImage(CullState.Keep)"
      >
        <icon icon="mdi:arrow-up-bold" class="text-2xl" />
      </button>

      <button
        class="btn btn-circle btn-lg d-pad-left bg-base-content/15 hover:bg-base-content/25 border-base-content/20 ring-base-content ring-offset-base-100 border ring-0 focus-visible:ring-2 focus-visible:ring-offset-2"
        :disabled="imageIdx === 0"
        aria-label="Show previous image"
        @click="showPrev"
      >
        <icon icon="mdi:arrow-left-bold" class="text-2xl" />
      </button>

      <button
        class="btn btn-circle btn-lg d-pad-right bg-base-content/15 hover:bg-base-content/25 border-base-content/20 ring-base-content ring-offset-base-100 border ring-0 focus-visible:ring-2 focus-visible:ring-offset-2"
        :disabled="imageIdx >= imageCount - 1"
        aria-label="Show next image"
        @click="showNext"
      >
        <icon icon="mdi:arrow-right-bold" class="text-2xl" />
      </button>

      <button
        class="btn btn-circle btn-error btn-lg d-pad-down ring-error ring-offset-base-100 ring-0 focus-visible:ring-2 focus-visible:ring-offset-2"
        :class="{
          'ring-2 ring-offset-2': currentVote === CullState.Delete,
          'opacity-60': currentVote === CullState.Keep
        }"
        :aria-pressed="currentVote === CullState.Delete"
        aria-label="Delete"
        @click="voteImage(CullState.Delete)"
      >
        <icon icon="mdi:arrow-down-bold" class="text-2xl" />
      </button>
    </div>
  </div>

  <!-- Tools button -->
  <div class="fab">
    <!-- This MUST be a div, not a button, according to DaisyUI docs. -->
    <div
      tabindex="0"
      role="button"
      class="btn btn-lg btn-circle btn-primary hover:shadow-primary/50 shadow-xl shadow-transparent transition-shadow duration-200"
    >
      <icon icon="mdi:tools" />
    </div>

    <!-- FAB inner buttons -->

    <!-- Undo button -->
    <button
      class="btn btn-lg btn-circle bg-base-100 tooltip tooltip-left"
      data-tip="Undo last vote"
      @click="undo"
    >
      <icon icon="mdi:undo" />
    </button>

    <!-- Navigate Home -->
    <router-link
      to="/"
      class="btn btn-lg btn-circle bg-base-100 tooltip tooltip-left"
      data-tip="Go Back"
    >
      <icon icon="mdi:home" />
    </router-link>

    <!-- Help modal -->
    <button
      class="btn btn-lg btn-circle bg-base-100 tooltip tooltip-left"
      data-tip="Help"
      @click="helpModal?.showModal()"
    >
      <icon icon="mdi:help-circle-outline" />
    </button>
  </div>

  <!-- Help modal dialog -->
  <dialog ref="helpModal" class="modal">
    <div class="modal-box">
      <h3 class="mb-4 flex items-center gap-2 text-2xl font-black">
        <icon icon="mdi:help-circle" class="inline" />
        <span>Help</span>
      </h3>
      <div class="flex flex-col gap-4">
        <h4 class="text-lg font-bold">Keyboard shortcuts</h4>
        <ul>
          <li>
            <kbd class="kbd"><icon icon="mdi:arrow-up-bold" /></kbd>
            &ndash; keep current image
          </li>
          <li>
            <kbd class="kbd"><icon icon="mdi:arrow-down-bold" /></kbd>
            &ndash; delete current image
          </li>
          <li>
            <kbd class="kbd"><icon icon="mdi:arrow-left-bold" /></kbd>
            &ndash; go to previous image
          </li>
          <li>
            <kbd class="kbd"><icon icon="mdi:arrow-right-bold" /></kbd>
            &ndash; go to next image
          </li>
          <li>
            <kbd class="kbd">Ctrl + Z</kbd>
            /
            <kbd class="kbd"><icon icon="mdi:backspace" /></kbd>
            &ndash; undo last vote
          </li>
        </ul>
        <p>Alternatively, you can use the buttons in the navigation dock.</p>
        <p class="text-base-content/60 text-sm">
          Click outside this dialog or press <kbd class="kbd">Esc</kbd> to
          close.
        </p>
      </div>
    </div>
    <form method="dialog" class="modal-backdrop">
      <button>close</button>
    </form>
  </dialog>
</template>
