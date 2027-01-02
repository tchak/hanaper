/** What a part of a chart stands for, which tells its colour. Words always say it too. */
export type ChartTone = 'primary' | 'neutral' | 'success' | 'danger';

export const toneClasses: Record<ChartTone, string> = {
  primary: 'bg-chart-primary',
  neutral: 'bg-chart-neutral',
  success: 'bg-chart-success',
  danger: 'bg-chart-danger',
};

/** The same colours, for what is drawn. */
export const tonePaints: Record<ChartTone, string> = {
  primary: 'var(--color-chart-primary)',
  neutral: 'var(--color-chart-neutral)',
  success: 'var(--color-chart-success)',
  danger: 'var(--color-chart-danger)',
};
