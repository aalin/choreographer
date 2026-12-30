// The signs on buttons. Their size and color come from the button.

const icon = (path: string) => () => <svg viewBox="0 0 24 24" aria-hidden="true"><path d={path} /></svg>;

export const ProjectsIcon = icon("M3 5h18v3H3zM3 10.5h18v3H3zM3 16h18v3H3z");
export const PauseIcon = icon("M6 4h4v16H6zM14 4h4v16h-4z");
export const GoOnIcon = icon("M7 4l13 8-13 8z");
