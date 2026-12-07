// How the resizable columns start and where the owner can drag them (see ui/resizable). A list at the side (of rows, of the
// files of a skill or of a change) keeps its width in pixels as the window changes. The main column takes the remaining
// room between the list and the agent's reading pane.
export const listSidebar = { sizeUnit: 'px', defaultSize: 320, minSize: 280, maxSize: 480 } as const;
export const cardDrawer = { sizeUnit: 'px', defaultSize: 440, minSize: 400, maxSize: 480 } as const;
export const fileList = { sizeUnit: 'px', defaultSize: 300, minSize: 160, maxSize: 600 } as const;
// Where the file list does not leave the file room beside it (the pane under 600px), it goes above it instead, a share of the height.
export const fileListAbove = { sizeUnit: '%', defaultSize: 30, minSize: 15, maxSize: 60 } as const;
export const STACK_FILES_BELOW = 600;
export const MAIN_MIN_PERCENT = 35;
// Measure the page after the Assistant takes its share. The Board stays one click away when the list folds so the chain
// and the agent each have room to be read.
export const COMPACT_BELOW = 1440;
export const compactDrawer = { sizeUnit: '%', defaultSize: 50, minSize: 45, maxSize: 65 } as const;
// The Assistant's column, at the right of every view while it is open, from under the top bar to the window's foot. Sized in
// pixels like a list at the side: a wider window gives the view the room, not the conversation. The owner drags its left edge.
export const assistantColumn = { sizeUnit: 'px', defaultSize: 420, minSize: 320, maxSize: 720 } as const;

// Narrow panes keep their full width and split the available height.
export const paneStackBelow = 900;
export const stackedList = { sizeUnit: '%', defaultSize: 30, minSize: 15, maxSize: 60 } as const;
export const stackedAssistant = { sizeUnit: '%', defaultSize: 50, minSize: 30, maxSize: 65 } as const;
